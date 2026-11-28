//! Private, bounded soundboard storage and one decode/injection worker.
//!
//! Encoded bytes live in `<data_dir>/soundboard/<id>`; only a short id, name, level and mute
//! flag reach `AppPreferences`. The source path is used for the import and never persisted.
//! Decoding and frame pacing happen on a dedicated thread, never on an audio callback or the UI.
use crate::audio::decode_stream;
use discord_voice::{MAX_SOUNDBOARD_SOUNDS, SoundboardFrame};
use eframe::egui;
use std::{
	fs,
	io::Cursor,
	path::{Path, PathBuf},
	sync::{
		Arc, Mutex,
		atomic::{AtomicU64, Ordering},
		mpsc::{self, Receiver, SyncSender, TryRecvError},
	},
};

/// Encoded file ceiling; the same bound applies to the temporary copy during an import.
pub const MAX_FILE_BYTES: usize = 2 * 1024 * 1024;
/// 30 s of mono 48 kHz float PCM. One active sound cannot exceed this decode buffer.
pub const MAX_SAMPLES: usize = 48_000 * 30;
const SAMPLES_PER_FRAME: usize = 960;
const INJECT_QUEUE: usize = 8;
const REQUEST_QUEUE: usize = 8;
const REPLY_QUEUE: usize = 2;
const INVALID: &str = "Unsupported or damaged sound; use a short WAV, MP3 or Ogg file";
const TOO_LARGE: &str = "Sound exceeds the 2 MiB file or 30 second limit";
const STORAGE: &str = "Could not store the sound on this device";
const ADDED: &str = "voice-soundboard-added";
const PLAYING: &str = "voice-soundboard-playing";
const JOIN_FIRST: &str = "voice-soundboard-join-first";
const FULL: &str = "voice-soundboard-full";

enum Request {
	Import {
		path: PathBuf,
		id: String,
		epoch: u64,
	},
	Play {
		id: String,
		epoch: u64,
	},
	Remove {
		id: String,
	},
}

enum Reply {
	Imported { id: String, name: String },
	Failed(&'static str),
}

/// Stable numeric id used by the transport's bounded per-sound gain slots.
pub fn sound_id(id: &str) -> u64 {
	let mut hash = 0xcbf29ce4_8422_3235u64;
	for byte in id.bytes() {
		hash ^= u64::from(byte);
		hash = hash.wrapping_mul(0x100_0000_01b3);
	}
	hash.max(1)
}

fn allowed_source(path: &Path) -> bool {
	path.extension()
		.and_then(|extension| extension.to_str())
		.is_some_and(|extension| {
			extension.eq_ignore_ascii_case("wav")
				|| extension.eq_ignore_ascii_case("mp3")
				|| extension.eq_ignore_ascii_case("ogg")
		})
}

/// Skip ID3v2 tags before probing, with the same bounded tag arithmetic as the player.
fn strip_id3(bytes: &mut Vec<u8>) -> Result<(), &'static str> {
	let mut offset = 0;
	for _ in 0..16 {
		if bytes.get(offset..offset + 3) != Some(b"ID3") {
			break;
		}
		let header = bytes.get(offset..offset + 10).ok_or(INVALID)?;
		if header[6..10].iter().any(|byte| byte & 0x80 != 0) {
			return Err(INVALID);
		}
		let len = header[6..10]
			.iter()
			.fold(0usize, |size, byte| (size << 7) | *byte as usize);
		let footer = usize::from(header[3] == 4 && header[5] & 0x10 != 0) * 10;
		offset = offset
			.checked_add(10 + len + footer)
			.filter(|end| *end <= bytes.len())
			.ok_or(INVALID)?;
	}
	if bytes.get(offset).copied() != Some(0xff)
		|| bytes.get(offset + 1).is_none_or(|byte| byte & 0xe0 != 0xe0)
	{
		return Err(INVALID);
	}
	bytes.copy_within(offset.., 0);
	bytes.truncate(bytes.len() - offset);
	Ok(())
}

fn has_media_header(bytes: &[u8]) -> bool {
	bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE")
		|| bytes.starts_with(b"OggS")
		|| bytes.first() == Some(&0xff) && bytes.get(1).is_some_and(|byte| byte & 0xe0 == 0xe0)
}

/// Convert interleaved decoded samples to bounded mono 48 kHz, with linear rate conversion.
fn mono_48k(raw: &[f32], channels: usize, rate: u32) -> Result<Vec<f32>, &'static str> {
	if !(8_000..=96_000).contains(&rate) || !(1..=2).contains(&channels) {
		return Err(INVALID);
	}
	let frames = raw.len() / channels;
	let out_len = if rate == 48_000 {
		frames
	} else {
		frames.saturating_mul(48_000).div_ceil(rate as usize)
	};
	if frames == 0 || out_len > MAX_SAMPLES {
		return Err(TOO_LARGE);
	}
	let sample = |frame: usize| {
		let base = frame * channels;
		let value = if channels == 1 {
			raw[base]
		} else {
			(raw[base] + raw[base + 1]) * 0.5
		};
		if value.is_finite() {
			value.clamp(-1.0, 1.0)
		} else {
			0.0
		}
	};
	let mut out = Vec::with_capacity(out_len);
	for i in 0..out_len {
		if rate == 48_000 {
			out.push(sample(i.min(frames - 1)));
			continue;
		}
		let position = (i as f64 * f64::from(rate) / 48_000.0).min((frames - 1) as f64);
		let first = position.floor() as usize;
		let second = (first + 1).min(frames - 1);
		let blend = (position - first as f64) as f32;
		out.push(sample(first) * (1.0 - blend) + sample(second) * blend);
	}
	Ok(out)
}

/// Decode a whole short file to mono48k, aborting as soon as the epoch changes.
fn decode(
	bytes: &mut Vec<u8>,
	generation: &Arc<AtomicU64>,
	epoch: u64,
) -> Result<Vec<f32>, &'static str> {
	if bytes.is_empty() || bytes.len() > MAX_FILE_BYTES {
		return Err(TOO_LARGE);
	}
	if !has_media_header(bytes) {
		if bytes.starts_with(b"ID3") {
			strip_id3(bytes)?;
		} else {
			return Err(INVALID);
		}
	}
	let mut raw = Vec::new();
	let mut rate = 48_000u32;
	let mut channels = 1usize;
	decode_stream(
		Box::new(Cursor::new(std::mem::take(bytes))),
		&|| generation.load(Ordering::Acquire) == epoch,
		&mut |samples, decoded_channels, decoded_rate, _| {
			rate = decoded_rate;
			channels = decoded_channels;
			if raw.len().saturating_add(samples.len()) > MAX_SAMPLES * 2 {
				return Err(TOO_LARGE);
			}
			raw.extend(samples.iter().map(|sample| {
				if sample.is_finite() {
					sample.clamp(-1.0, 1.0)
				} else {
					0.0
				}
			}));
			Ok(())
		},
	)?;
	mono_48k(&raw, channels, rate)
}

fn private_dir() -> Result<PathBuf, &'static str> {
	let root = local_store::data_dir().map_err(|_| STORAGE)?;
	let dir = root.join("soundboard");
	fs::create_dir_all(&dir).map_err(|_| STORAGE)?;
	#[cfg(unix)]
	{
		use std::os::unix::fs::PermissionsExt;
		let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
	}
	Ok(dir)
}

fn valid_private_id(id: &str) -> bool {
	!id.is_empty()
		&& id.len() <= 64
		&& id
			.bytes()
			.all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

fn private_path(id: &str) -> Result<PathBuf, &'static str> {
	if !valid_private_id(id) {
		return Err(INVALID);
	}
	Ok(private_dir()?.join(id))
}

/// Write through a private temporary file, then replace the destination atomically.
fn store(id: &str, bytes: &[u8]) -> Result<(), &'static str> {
	let path = private_path(id)?;
	let temporary = path.with_extension("tmp");
	fs::write(&temporary, bytes).map_err(|_| STORAGE)?;
	#[cfg(unix)]
	{
		use std::os::unix::fs::PermissionsExt;
		let _ = fs::set_permissions(&temporary, fs::Permissions::from_mode(0o600));
	}
	if path.exists() {
		// Windows cannot rename over an existing destination.
		let _ = fs::remove_file(&path);
	}
	fs::rename(&temporary, &path).map_err(|_| STORAGE)
}

fn sound_name(path: &Path) -> String {
	let mut name: String = path
		.file_stem()
		.and_then(|stem| stem.to_str())
		.unwrap_or("Sound")
		.chars()
		.filter(|character| !character.is_control())
		.take(80)
		.collect();
	if name.trim().is_empty() {
		name.push_str("Sound");
	}
	name
}

fn import(
	path: &Path,
	id: &str,
	generation: &Arc<AtomicU64>,
	epoch: u64,
) -> Result<String, &'static str> {
	if !allowed_source(path) {
		return Err(INVALID);
	}
	if fs::metadata(path).map_err(|_| STORAGE)?.len() > MAX_FILE_BYTES as u64 {
		return Err(TOO_LARGE);
	}
	let bytes = fs::read(path).map_err(|_| STORAGE)?;
	// Validate the replacement in full before touching the private file it replaces.
	let mut copy = bytes.clone();
	let _ = decode(&mut copy, generation, epoch)?;
	drop(copy);
	store(id, &bytes)?;
	Ok(sound_name(path))
}

fn play(
	id: &str,
	generation: &Arc<AtomicU64>,
	epoch: u64,
	injection: &Arc<Mutex<Option<SyncSender<SoundboardFrame>>>>,
) {
	let Some(sender) = injection.lock().ok().and_then(|slot| slot.clone()) else {
		return;
	};
	let Ok(path) = private_path(id) else {
		return;
	};
	let Ok(mut bytes) = fs::read(path) else {
		return;
	};
	let Ok(samples) = decode(&mut bytes, generation, epoch) else {
		return;
	};
	let sound = sound_id(id);
	for chunk in samples.chunks(SAMPLES_PER_FRAME) {
		if generation.load(Ordering::Acquire) != epoch {
			return;
		}
		let mut frame = [0.0f32; SAMPLES_PER_FRAME];
		frame[..chunk.len()].copy_from_slice(chunk);
		// The bounded queue paces decoding: a full queue blocks until the voice tick drains it.
		// An epoch change can slip one frame through; the transport discards it by epoch.
		if sender
			.send(SoundboardFrame {
				id: sound,
				epoch,
				samples: frame,
			})
			.is_err()
		{
			return;
		}
	}
}

fn worker(
	requests: Receiver<Request>,
	replies: mpsc::SyncSender<Reply>,
	injection: Arc<Mutex<Option<SyncSender<SoundboardFrame>>>>,
	generation: Arc<AtomicU64>,
	ctx: egui::Context,
) {
	while let Ok(request) = requests.recv() {
		match request {
			Request::Import { path, id, epoch } => {
				let result = import(&path, &id, &generation, epoch);
				let _ = replies.try_send(match result {
					Ok(name) => Reply::Imported { id, name },
					Err(error) => Reply::Failed(error),
				});
				ctx.request_repaint();
			}
			Request::Play { id, epoch } => {
				play(&id, &generation, epoch, &injection);
			}
			Request::Remove { id } => {
				if let Ok(path) = private_path(&id) {
					let _ = fs::remove_file(path);
				}
			}
		}
	}
}

/// Host-owned soundboard. One bounded request queue, one reply slot, one injection queue.
pub struct Soundboard {
	requests: Option<SyncSender<Request>>,
	replies: Option<Receiver<Reply>>,
	injection: Arc<Mutex<Option<SyncSender<SoundboardFrame>>>>,
	generation: Arc<AtomicU64>,
}
impl Default for Soundboard {
	fn default() -> Self {
		Self {
			requests: None,
			replies: None,
			injection: Arc::new(Mutex::new(None)),
			generation: Arc::new(AtomicU64::new(0)),
		}
	}
}
impl Soundboard {
	pub fn epoch(&self) -> u64 {
		self.generation.load(Ordering::Acquire)
	}
	fn bump(&mut self) {
		self.generation.fetch_add(1, Ordering::AcqRel);
	}
	fn ensure_worker(&mut self, ctx: &egui::Context) {
		if self.requests.is_some() {
			return;
		}
		let (request_tx, request_rx) = mpsc::sync_channel(REQUEST_QUEUE);
		let (reply_tx, reply_rx) = mpsc::sync_channel(REPLY_QUEUE);
		let injection = Arc::clone(&self.injection);
		let generation = Arc::clone(&self.generation);
		let ctx = ctx.clone();
		if std::thread::Builder::new()
			.name("soundboard-decode".into())
			.spawn(move || worker(request_rx, reply_tx, injection, generation, ctx))
			.is_err()
		{
			return;
		}
		self.requests = Some(request_tx);
		self.replies = Some(reply_rx);
	}
	/// Hand the bounded frame queue to a starting call; older frames are already stale.
	pub fn attach(&mut self, sender: SyncSender<SoundboardFrame>) {
		self.bump();
		if let Ok(mut slot) = self.injection.lock() {
			*slot = Some(sender);
		}
	}
	/// A call ended: drop the sender so the worker stops pacing frames into a dead receiver.
	pub fn detach(&mut self) {
		self.bump();
		if let Ok(mut slot) = self.injection.lock() {
			*slot = None;
		}
	}
	fn next_id(path: &str, ui: &ui::MessagingUi) -> String {
		for attempt in 0..16u32 {
			let id = format!("s{:016x}", sound_id(&format!("{path}:{attempt}")));
			if !ui.soundboard.sounds.iter().any(|sound| sound.id == id) {
				return id;
			}
		}
		format!("s{:016x}", sound_id(path))
	}
	/// Apply this frame's UI requests and accept bounded worker replies.
	pub fn poll(&mut self, ctx: &egui::Context, ui: &mut ui::MessagingUi) {
		let requests = ui.take_soundboard_requests();
		if requests.stop {
			self.bump();
			ui.soundboard.status = "";
		}
		if let Some(path) = requests.add {
			if ui.soundboard.sounds.len() >= MAX_SOUNDBOARD_SOUNDS {
				ui.soundboard.status = FULL;
			} else {
				let id = Self::next_id(&path, ui);
				self.ensure_worker(ctx);
				let epoch = self.epoch();
				let accepted = self.requests.as_ref().is_some_and(|requests| {
					requests
						.try_send(Request::Import {
							path: PathBuf::from(path),
							id,
							epoch,
						})
						.is_ok()
				});
				ui.soundboard.status = if accepted { "" } else { STORAGE };
			}
		}
		if let Some(id) = requests.remove {
			self.bump();
			ui.soundboard.remove(&id);
			self.ensure_worker(ctx);
			let _ = self
				.requests
				.as_ref()
				.and_then(|requests| requests.try_send(Request::Remove { id }).ok());
		}
		if let Some(id) = requests.play {
			let attached = self.injection.lock().is_ok_and(|slot| slot.is_some());
			if !attached {
				ui.soundboard.status = JOIN_FIRST;
			} else {
				// Playback keeps the current epoch: queued frames stay valid until an explicit
				// stop, removal or call change. A second play waits behind the first in the worker.
				self.ensure_worker(ctx);
				let epoch = self.epoch();
				let accepted = self
					.requests
					.as_ref()
					.is_some_and(|requests| requests.try_send(Request::Play { id, epoch }).is_ok());
				ui.soundboard.status = if accepted { PLAYING } else { STORAGE };
			}
		}
		let Some(replies) = &self.replies else {
			return;
		};
		for _ in 0..REPLY_QUEUE {
			match replies.try_recv() {
				Ok(Reply::Imported { id, name }) => {
					ui.soundboard.accept(id, name);
					ui.soundboard.status = ADDED;
					ctx.request_repaint();
				}
				Ok(Reply::Failed(error)) => {
					ui.soundboard.status = error;
					ctx.request_repaint();
				}
				Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
			}
		}
	}
}
