//! Explicitly selected, memory-only screen capture and H.264 encoding.
pub use client_core::screen::{Settings, Source, SourceId};
#[cfg(target_os = "linux")]
#[path = "screen/audio_linux.rs"]
mod audio_linux;
#[cfg(all(test, not(target_os = "windows")))]
#[path = "screen/audio_windows.rs"]
mod audio_windows;
#[cfg(not(target_os = "linux"))]
#[path = "screen/capture.rs"]
mod capture;
#[cfg(all(test, not(target_os = "windows")))]
#[path = "screen/capture_windows_dxgi.rs"]
mod capture_windows_dxgi;
#[cfg(any(test, not(target_os = "linux")))]
#[path = "screen/convert.rs"]
mod convert;
#[cfg(target_os = "linux")]
#[path = "screen/gstreamer.rs"]
mod gstreamer;
#[cfg(target_os = "linux")]
#[path = "screen/linux.rs"]
mod linux;
#[cfg(target_os = "linux")]
#[path = "screen/portal_linux.rs"]
mod portal_linux;
#[cfg(target_os = "windows")]
#[path = "screen/thumbnail_windows.rs"]
mod thumbnail_windows;

use openh264::{
	OpenH264API,
	encoder::{
		BitRate, Complexity, Encoder, EncoderConfig, FrameRate, FrameType, IntraFramePeriod,
		RateControlMode, UsageType,
	},
	formats::{BgraSliceU8, YUVBuffer, YUVSource},
};
use std::borrow::Cow;
use std::sync::{
	Arc, Mutex,
	atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
	mpsc,
};

#[cfg(not(target_os = "linux"))]
use std::time::{Duration, Instant};

pub const MAX_RAW_BYTES: usize = 3840 * 2160 * 4;
pub const MAX_ENCODED_BYTES: usize = 2 * 1024 * 1024;

/// The local preview only fills a small call tile; a native-size RGBA copy would make every
/// captured frame allocate, convert and upload several megabytes for no visible benefit.
const PREVIEW_MAX_WIDTH: u32 = 480;
const PREVIEW_MAX_HEIGHT: u32 = 270;
#[cfg(not(target_os = "linux"))]
const PREVIEW_WAKE_INTERVAL: Duration = Duration::from_millis(66);

pub struct RawFrame {
	pub width: u32,
	pub height: u32,
	pub stride: usize,
	pub data: Vec<u8>,
}

pub struct EncodedFrame {
	pub data: Vec<u8>,
	pub timestamp: u32,
	pub keyframe: bool,
	/// Settings of this picture when capture supports changing quality in place.
	pub settings: Option<Settings>,
}

/// Longest system-audio chunk accepted from the OS: 100 ms of 48 kHz stereo.
pub const MAX_AUDIO_SAMPLES: usize = 4800 * 2;

#[derive(Debug)]
pub struct AudioChunk {
	pub samples: Vec<f32>,
	/// Capture generation; old buffers must not cross an encryption transition.
	pub epoch: u64,
}

/// Tells whether a PulseAudio client name carries this process's ID.
///
/// CPAL names its PulseAudio client `cpal-pulseaudio-<pid>`. PipeWire's PulseAudio server keeps
/// that name while reporting the daemon as the stream's process, so such a proxied stream cannot
/// be recognised by its process ID or binary alone.
///
/// Visible to the crate because `examples/linux_screen.rs` includes `screen/audio_linux.rs` at the
/// crate root, where `super` is not this module.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn own_cpal_client(name: Option<&str>, pid: u32) -> bool {
	name.and_then(|name| name.strip_prefix("cpal-pulseaudio-"))
		.is_some_and(|rest| {
			rest.split(|c: char| !c.is_ascii_digit())
				.next()
				.and_then(|digits| digits.parse::<u32>().ok())
				== Some(pid)
		})
}

pub struct Video {
	pub settings: Settings,
	/// Maximum encoder target, in bits per second, shared by the encoder and transport.
	pub(crate) max_bitrate: u32,
	pub frames: tokio::sync::mpsc::Receiver<EncodedFrame>,
	pub ready: Arc<AtomicBool>,
	pub keyframe: Arc<AtomicBool>,
	/// Transport feedback target in bits per second, bounded by the selected quality.
	pub bitrate: Arc<AtomicU32>,
	/// Interleaved 48 kHz stereo system audio, present only when the share requested it.
	pub audio: Option<tokio::sync::mpsc::Receiver<AudioChunk>>,
	pub audio_epoch: Arc<AtomicU64>,
}

/// Whether this platform can capture system audio with the screen.
pub fn audio_supported() -> bool {
	supported()
}

pub fn supported() -> bool {
	cfg!(any(
		target_os = "macos",
		target_os = "windows",
		target_os = "linux"
	))
}

pub fn sources() -> Result<Vec<Source>, &'static str> {
	#[cfg(target_os = "linux")]
	{
		let mut sources = vec![Source {
			id: SourceId::Portal,
			name: "Choose in the system picker".into(),
			process: None,
			width: 0,
			height: 0,
			refresh_hz: 0,
		}];
		if linux::x11_session() {
			sources.extend(linux::x11_sources(linux::x11_monitors()));
		}
		Ok(sources)
	}
	#[cfg(not(target_os = "linux"))]
	capture::sources()
}

/// One-shot, downscaled preview of a picker source. On Windows this opens a short-lived
/// Graphics Capture session (the same backend as a real share), takes one frame, and stops it;
/// it retains no handle afterwards. `Err` means the source cannot be captured now (no consent,
/// protected or minimized window, gone display) and the picker shows its ordinary icon instead.
#[cfg(target_os = "windows")]
pub fn thumbnail(source: &Source) -> Result<image::RgbaImage, &'static str> {
	thumbnail_windows::capture(source)
}

#[cfg(not(target_os = "windows"))]
pub fn thumbnail(_source: &Source) -> Result<image::RgbaImage, &'static str> {
	Err("Picker thumbnails are unavailable on this platform")
}

pub struct Worker {
	stop: Arc<AtomicBool>,
	ready: Arc<AtomicBool>,
	preview: Arc<Mutex<Option<image::RgbaImage>>>,
	done: Option<mpsc::Receiver<Result<(), Cow<'static, str>>>>,
	#[cfg(target_os = "linux")]
	status: Arc<Mutex<&'static str>>,
	preview_visible: Arc<AtomicBool>,
	captured: Arc<AtomicBool>,
	#[cfg(target_os = "windows")]
	updates: mpsc::SyncSender<Change>,
}

pub type ChangeResult = Result<(), Cow<'static, str>>;

/// Commit capture or quality settings only after the replacement encoder is available.
#[cfg(any(target_os = "windows", test))]
fn install_live_encoder<T>(
	current: &mut Option<T>,
	replacement: Result<T, &'static str>,
	apply: impl FnOnce(),
) -> ChangeResult {
	let replacement = replacement?;
	apply();
	*current = Some(replacement);
	Ok(())
}

#[cfg(target_os = "windows")]
struct Change {
	settings: Settings,
	reply: mpsc::SyncSender<ChangeResult>,
}

#[cfg(target_os = "windows")]
struct PreparedSource {
	session: capture::Session,
	first_frame: RawFrame,
}

#[cfg(target_os = "windows")]
struct SourceChange {
	request: Change,
	cancel: Arc<AtomicBool>,
	deadline: Instant,
	task: Option<std::thread::JoinHandle<Result<PreparedSource, Cow<'static, str>>>>,
}

#[cfg(target_os = "windows")]
impl SourceChange {
	fn start(
		request: Change,
		audio: Option<tokio::sync::mpsc::Sender<AudioChunk>>,
		ready: Arc<AtomicBool>,
		audio_epoch: Arc<AtomicU64>,
	) -> Option<Self> {
		let cancel = Arc::new(AtomicBool::new(false));
		let worker_cancel = cancel.clone();
		let settings = request.settings;
		let deadline = Instant::now() + Duration::from_secs(15);
		let task = std::thread::Builder::new()
			.name("screen-source".into())
			.spawn(move || {
				let session = capture::Session::start(
					settings,
					audio,
					ready,
					audio_epoch,
					worker_cancel.clone(),
					false,
				)?;
				while !worker_cancel.load(Ordering::Acquire) && Instant::now() < deadline {
					if let Some(error) = session.failure() {
						return Err(error);
					}
					match session.frame(Duration::from_millis(100)) {
						Ok(first_frame) => {
							validate_frame(&first_frame)?;
							return Ok(PreparedSource {
								session,
								first_frame,
							});
						}
						Err(mpsc::RecvTimeoutError::Timeout) => {}
						Err(mpsc::RecvTimeoutError::Disconnected) => break,
					}
				}
				Err("No frames arrived from the selected source".into())
			});
		match task {
			Ok(task) => Some(Self {
				request,
				cancel,
				deadline,
				task: Some(task),
			}),
			Err(_) => {
				let _ = request
					.reply
					.try_send(Err("Could not start the selected source".into()));
				None
			}
		}
	}
}

#[cfg(target_os = "windows")]
impl Drop for SourceChange {
	fn drop(&mut self) {
		self.cancel.store(true, Ordering::Release);
		if let Some(task) = self.task.take() {
			let _ = task.join();
		}
	}
}

#[cfg(any(test, feature = "test-support"))]
impl Worker {
	/// Deterministic worker handle for lifecycle tests; no capture thread starts.
	#[doc(hidden)]
	pub fn synthetic(done: mpsc::Receiver<Result<(), Cow<'static, str>>>) -> Self {
		Self {
			stop: Arc::new(AtomicBool::new(false)),
			ready: Arc::new(AtomicBool::new(false)),
			preview: Arc::new(Mutex::new(None)),
			done: Some(done),
			#[cfg(target_os = "linux")]
			status: Arc::new(Mutex::new("")),
			preview_visible: Arc::new(AtomicBool::new(true)),
			captured: Arc::new(AtomicBool::new(false)),
			#[cfg(target_os = "windows")]
			updates: mpsc::sync_channel(1).0,
		}
	}
}

impl Worker {
	pub fn start(
		settings: Settings,
		wake: impl Fn() + Send + 'static,
	) -> Result<(Self, Video), &'static str> {
		if !settings.valid() || !supported() {
			return Err("Screen sharing is unavailable for these settings or this platform");
		}
		let stop = Arc::new(AtomicBool::new(false));
		let ready = Arc::new(AtomicBool::new(false));
		let audio_epoch = Arc::new(AtomicU64::new(0));
		let worker_audio_epoch = audio_epoch.clone();
		let keyframe = Arc::new(AtomicBool::new(true));
		let max_bitrate = maximum_bitrate(settings);
		let bitrate = Arc::new(AtomicU32::new(max_bitrate));
		let worker_bitrate = bitrate.clone();
		let preview = Arc::new(Mutex::new(None));
		let worker_preview = preview.clone();
		#[cfg(target_os = "linux")]
		let status = Arc::new(Mutex::new("Choose a screen or window in the system picker"));
		#[cfg(target_os = "linux")]
		let worker_status = status.clone();
		let preview_visible = Arc::new(AtomicBool::new(true));
		let worker_preview_visible = preview_visible.clone();
		let captured = Arc::new(AtomicBool::new(false));
		let worker_captured = captured.clone();
		// A few frames of slack absorbs send jitter without forcing keyframes on every hiccup.
		let (send, frames) = tokio::sync::mpsc::channel(3);
		let (complete, done) = mpsc::sync_channel(1);
		let (audio_send, audio) = if settings.audio && audio_supported() {
			let (send, receive) = tokio::sync::mpsc::channel(4);
			(Some(send), Some(receive))
		} else {
			(None, None)
		};
		let (worker_stop, worker_ready, worker_keyframe) =
			(stop.clone(), ready.clone(), keyframe.clone());
		#[cfg(target_os = "windows")]
		let (updates, worker_updates) = mpsc::sync_channel(1);
		let teardown = crate::teardown::Thread::start();
		std::thread::Builder::new()
			.name("screen-encoder".into())
			.spawn(move || {
				// Declared first so it is released last, after the pipeline and encoder.
				let _teardown = teardown;
				// SereinK: sharing must never outrank painting; yield to the UI thread on a
				// machine that has too few cores to run both at full speed.
				lower_priority();
				// The MFT event poll and capture pacing sleep 1 ms at a time.
				let _resolution = crate::timer::Resolution::acquire();
				let finished_ready = worker_ready.clone();
				#[cfg(target_os = "linux")]
				let result = linux::run(
					settings,
					worker_stop,
					worker_ready,
					worker_keyframe,
					worker_bitrate,
					send,
					audio_send,
					worker_audio_epoch,
					worker_preview,
					worker_status,
					worker_preview_visible,
					worker_captured,
					&wake,
				)
				.map_err(Cow::Borrowed);
				#[cfg(not(target_os = "linux"))]
				let result = encode_loop(
					settings,
					#[cfg(target_os = "windows")]
					worker_updates,
					worker_stop,
					worker_ready,
					worker_keyframe,
					worker_bitrate,
					send,
					audio_send,
					worker_audio_epoch,
					worker_preview,
					worker_preview_visible,
					worker_captured,
					&wake,
				);
				finished_ready.store(false, Ordering::Release);
				// The desktop only shows the latest status, which a later stop overwrites.
				// Name the cause once so a share that ends by itself is never a mystery.
				if std::env::var_os("SEREIN_VOICE_DIAGNOSTICS").is_some_and(|value| value == "1") {
					match &result {
						Ok(()) => eprintln!("[Serein voice Screen] capture_stopped=ok"),
						Err(reason) => eprintln!("[Serein voice Screen] capture_stopped={reason}"),
					}
				}
				let _ = complete.try_send(result);
				wake();
			})
			.map_err(|_| "Could not start screen capture worker")?;
		Ok((
			Self {
				stop,
				ready: ready.clone(),
				preview,
				done: Some(done),
				#[cfg(target_os = "linux")]
				status,
				preview_visible,
				captured,
				#[cfg(target_os = "windows")]
				updates,
			},
			Video {
				settings,
				max_bitrate,
				frames,
				ready,
				keyframe,
				bitrate,
				audio,
				audio_epoch,
			},
		))
	}

	pub fn reconfigure(
		&self,
		settings: Settings,
	) -> Result<mpsc::Receiver<ChangeResult>, &'static str> {
		#[cfg(target_os = "windows")]
		{
			if !settings.valid()
				|| !matches!(settings.source, SourceId::Display(_) | SourceId::Window(_))
			{
				return Err("Invalid screen share settings");
			}
			let (reply, result) = mpsc::sync_channel(1);
			self.updates
				.try_send(Change { settings, reply })
				.map_err(|_| "Could not update the current screen share")?;
			Ok(result)
		}
		#[cfg(not(target_os = "windows"))]
		{
			let _ = settings;
			Err("Changing a live share is unavailable on this platform")
		}
	}

	pub fn set_preview_visible(&self, visible: bool) {
		self.preview_visible.store(visible, Ordering::Release);
	}

	/// True after capture has produced one frame. Linux can be waiting on the system picker before that.
	pub fn captured(&self) -> bool {
		self.captured.load(Ordering::Acquire)
	}

	pub fn capture_status(&self) -> Option<&'static str> {
		#[cfg(target_os = "linux")]
		return self.status.try_lock().ok().map(|status| *status);
		#[cfg(not(target_os = "linux"))]
		None
	}

	/// How the share ended, once it has. The reason is owned because it can carry a Windows
	/// error code that is only known at run time.
	pub fn result(&self) -> Option<Result<(), Cow<'static, str>>> {
		self.done.as_ref()?.try_recv().ok()
	}

	/// One local RGBA image at the captured size, replaced at the chosen frame rate while visible.
	pub fn take_preview(&self) -> Option<image::RgbaImage> {
		self.preview.try_lock().ok()?.take()
	}

	/// Stops the worker and hands over the channel that reports how it ended.
	pub fn shutdown(mut self) -> mpsc::Receiver<Result<(), Cow<'static, str>>> {
		self.done.take().expect("screen worker completion")
	}
}

pub(crate) fn maximum_bitrate(settings: Settings) -> u32 {
	#[cfg(target_os = "windows")]
	return capped_bitrate(
		settings.bit_rate(),
		std::env::var("SEREIN_SCREEN_MAX_BITRATE_KBPS")
			.ok()
			.as_deref(),
	);
	#[cfg(not(target_os = "windows"))]
	settings.bit_rate()
}

impl Drop for Worker {
	fn drop(&mut self) {
		self.ready.store(false, Ordering::Release);
		self.stop.store(true, Ordering::Release);
	}
}

#[cfg(any(test, target_os = "windows"))]
fn capped_bitrate(preset: u32, kbps: Option<&str>) -> u32 {
	kbps.and_then(|value| value.parse::<u32>().ok())
		.filter(|&value| (250..=16_000).contains(&value))
		.map_or(preset, |value| preset.min(value * 1000))
}

/// Captures, encodes and sends frames until the share stops or capture fails. A failure's
/// reason is owned so it can carry the Windows error code of a failed audio capture.
#[cfg(not(target_os = "linux"))]
#[allow(clippy::too_many_arguments)] // Media outputs of one explicitly started capture.
fn encode_loop(
	settings: Settings,
	#[cfg(target_os = "windows")] updates: mpsc::Receiver<Change>,
	stop: Arc<AtomicBool>,
	ready: Arc<AtomicBool>,
	keyframe: Arc<AtomicBool>,
	bitrate: Arc<AtomicU32>,
	send: tokio::sync::mpsc::Sender<EncodedFrame>,
	audio: Option<tokio::sync::mpsc::Sender<AudioChunk>>,
	audio_epoch: Arc<AtomicU64>,
	preview: Arc<Mutex<Option<image::RgbaImage>>>,
	preview_visible: Arc<AtomicBool>,
	captured: Arc<AtomicBool>,
	wake: &impl Fn(),
) -> Result<(), Cow<'static, str>> {
	if stop.load(Ordering::Acquire) || send.is_closed() {
		return Ok(());
	}
	let origin = Instant::now();
	#[cfg(not(target_os = "windows"))]
	let (raw_send, raw) = mpsc::sync_channel(1);
	#[cfg(not(target_os = "windows"))]
	let capture_stop = Arc::new(AtomicBool::new(false));
	#[cfg(target_os = "windows")]
	let mut native = capture::Session::start(
		settings,
		audio.clone(),
		ready.clone(),
		audio_epoch.clone(),
		stop.clone(),
		true,
	)?;
	// The worker's stop also reaches a pending macOS picker, so call teardown closes it now.
	#[cfg(not(target_os = "windows"))]
	let _native = capture::Capture::start(
		settings,
		raw_send,
		audio,
		capture_stop.clone(),
		ready.clone(),
		audio_epoch,
		stop.clone(),
	)?;
	let mut encoding = None;
	#[cfg(target_os = "windows")]
	let mut settings = settings;
	#[cfg(target_os = "windows")]
	let mut source_change: Option<SourceChange> = None;
	let mut first_frame_deadline = Some(Instant::now() + Duration::from_secs(15));
	#[cfg(not(target_os = "windows"))]
	let mut next_frame = Instant::now();
	#[cfg(not(target_os = "windows"))]
	let interval = Duration::from_secs_f64(1.0 / f64::from(settings.fps));
	let mut latest_frame = None;
	let mut preview_shown = preview_visible.load(Ordering::Acquire);
	let mut next_preview_wake = Instant::now();

	while !stop.load(Ordering::Acquire) && !send.is_closed() {
		#[cfg(target_os = "windows")]
		let incoming = {
			let mut first_frame = None;
			if let Some(change) = &source_change
				&& Instant::now() >= change.deadline
				&& change.task.as_ref().is_some_and(|task| !task.is_finished())
			{
				change.cancel.store(true, Ordering::Release);
			}
			if source_change
				.as_ref()
				.and_then(|change| change.task.as_ref())
				.is_some_and(std::thread::JoinHandle::is_finished)
			{
				let mut change = source_change.take().expect("completed source change");
				let result = change
					.task
					.take()
					.expect("source change task")
					.join()
					.unwrap_or_else(|_| Err("The screen source worker stopped".into()))
					.and_then(|prepared| match prepared.session.failure() {
						Some(error) => Err(error),
						None => Ok(prepared),
					});
				let result = if change.cancel.load(Ordering::Acquire) {
					Err("The new screen source did not start in time".into())
				} else {
					result
				};
				if stop.load(Ordering::Acquire) || send.is_closed() {
					break;
				}
				let result = result.and_then(|prepared| {
					let chosen = change.request.settings;
					let replacement = ScreenEncoder::prepare_live_change(
						chosen,
						encoder_bitrate(&bitrate, chosen),
						Some(&prepared.first_frame),
					);
					install_live_encoder(&mut encoding, replacement, || {
						// Once the old capture stops, discard any audio already queued by it.
						drop(std::mem::replace(&mut native, prepared.session));
						audio_epoch.fetch_add(1, Ordering::AcqRel);
						native.start_audio();
						settings = chosen;
						latest_frame = None;
						keyframe.store(true, Ordering::Release);
						first_frame = Some(prepared.first_frame);
					})
				});
				let _ = change.request.reply.try_send(result);
				wake();
			}
			if source_change.is_none()
				&& let Ok(request) = updates.try_recv()
			{
				if request.settings.audio != settings.audio
					|| request.settings.cursor != settings.cursor
				{
					let _ = request.reply.try_send(Err(
						"The live share's audio and cursor settings are fixed".into(),
					));
					wake();
				} else if request.settings.source == settings.source {
					let chosen = request.settings;
					let result = if chosen == settings {
						Ok(())
					} else {
						let replacement = ScreenEncoder::prepare_live_change(
							chosen,
							encoder_bitrate(&bitrate, chosen),
							latest_frame.as_ref(),
						);
						install_live_encoder(&mut encoding, replacement, || {
							settings = chosen;
							native.set_quality(chosen);
							keyframe.store(true, Ordering::Release);
						})
					};
					let _ = request.reply.try_send(result);
					wake();
				} else {
					source_change = SourceChange::start(
						request,
						audio.clone(),
						ready.clone(),
						audio_epoch.clone(),
					);
					wake();
				}
			}
			if let Some(frame) = first_frame {
				Ok(frame)
			} else if let Some(error) = native.failure() {
				if source_change.is_none() {
					return Err(error);
				}
				std::thread::sleep(Duration::from_millis(20));
				Err(mpsc::RecvTimeoutError::Timeout)
			} else {
				native.frame(Duration::from_millis(100))
			}
		};
		#[cfg(not(target_os = "windows"))]
		let incoming = {
			if capture_stop.load(Ordering::Acquire) {
				return Err("The selected screen or window stopped sharing".into());
			}
			raw.recv_timeout(Duration::from_millis(100))
		};
		let frame = match incoming {
			Ok(frame) => Some(frame),
			Err(_) if stop.load(Ordering::Acquire) || send.is_closed() => break,
			Err(mpsc::RecvTimeoutError::Timeout)
				if first_frame_deadline.is_none_or(|deadline| Instant::now() < deadline) =>
			{
				None
			}
			Err(_) => {
				return Err(
					"No screen frames received; check screen recording permission and the selected source"
						.into(),
				);
			}
		};
		if stop.load(Ordering::Acquire) || send.is_closed() {
			break;
		}
		let now = Instant::now();
		let visible = preview_visible.load(Ordering::Acquire);
		let resumed = visible && !preview_shown;
		preview_shown = visible;
		let fresh = frame.is_some();
		if fresh && first_frame_deadline.take().is_some() {
			captured.store(true, Ordering::Release);
		}
		if !visible && let Ok(mut slot) = preview.try_lock() {
			slot.take();
		}
		let secure = ready.load(Ordering::Acquire);
		let encode = retain_screen_frame(
			&mut latest_frame,
			frame,
			secure,
			keyframe.load(Ordering::Acquire),
		)?;
		// Local capture remains available while alone; only secure media is encoded or queued.
		if !secure {
			encoding = None;
			keyframe.store(true, Ordering::Release);
		} else if encode {
			// Pace on an accumulating schedule with a little tolerance: capture timing jitter must
			// not skip every other frame, and a stalled encoder resumes from now instead of bursting.
			// Windows already paces at the capture callback. A second clock here would discard
			// admitted pictures when GPU readback or worker wakeup varies from one frame to the next.
			#[cfg(not(target_os = "windows"))]
			{
				if now + Duration::from_millis(2) < next_frame {
					continue;
				}
				next_frame = (next_frame + interval).max(now + interval / 2);
			}
			// Drop before encoding while the transport is behind, so the encoder never references
			// a picture the receiver did not get.
			if send.capacity() == 0 {
				continue;
			}
			let target = encoder_bitrate(&bitrate, settings);
			if encoding.is_none() {
				encoding = Some(ScreenEncoder::new(settings, target)?);
			}
			if encoding
				.as_mut()
				.expect("secure screen encoder")
				.set_bitrate(target)?
			{
				keyframe.store(true, Ordering::Release);
			}
			// Retain one current source snapshot, never encoded media, for a viewer's keyframe
			// request on an unchanged desktop. VideoToolbox takes packed BGRA at the stream size
			// (ScreenCaptureKit already scales); other encoders convert the source in one pass.
			#[cfg(target_os = "macos")]
			{
				let pixels = fit_frame(
					latest_frame.take().expect("latest screen frame"),
					settings.width,
					settings.height,
				)?;
				latest_frame = Some(RawFrame {
					width: settings.width,
					height: settings.height,
					stride: settings.width as usize * 4,
					data: pixels,
				});
			}
			let force_keyframe = keyframe.swap(false, Ordering::AcqRel);
			let (data, is_keyframe) = encoding.as_mut().expect("secure screen encoder").encode(
				latest_frame.as_ref().expect("latest screen frame"),
				force_keyframe,
			)?;
			if force_keyframe && (data.is_empty() || !is_keyframe) {
				keyframe.store(true, Ordering::Release);
			}
			if data.is_empty() {
				continue;
			}
			if !ready.load(Ordering::Acquire) || stop.load(Ordering::Acquire) {
				continue;
			}
			let frame = EncodedFrame {
				data,
				// A slow encode delays delivery without changing the picture's media timestamp.
				timestamp: (now.duration_since(origin).as_micros() * 90 / 1000) as u32,
				keyframe: is_keyframe,
				settings: cfg!(target_os = "windows").then_some(settings),
			};
			if send.try_send(frame).is_err() {
				keyframe.store(true, Ordering::Release);
			}
		}
		// Frames dropped by pacing or transport backpressure never reach this conversion or a
		// repaint. A change-driven capture emits no new frame on a still desktop, so also
		// republish the retained picture when the preview becomes visible again.
		if visible && (fresh || resumed) {
			if resumed {
				next_preview_wake = Instant::now();
			}
			if let Some(frame) = &latest_frame {
				push_preview(&preview, frame, wake, &mut next_preview_wake)?;
			}
		}
	}
	#[cfg(not(target_os = "windows"))]
	capture_stop.store(true, Ordering::Release);
	Ok(())
}

#[cfg(not(target_os = "linux"))]
fn encoder_bitrate(bitrate: &AtomicU32, settings: Settings) -> u32 {
	bitrate
		.load(Ordering::Acquire)
		.clamp(250_000, settings.bit_rate())
}

#[cfg(any(test, not(target_os = "linux")))]
fn retain_screen_frame(
	latest: &mut Option<RawFrame>,
	frame: Option<RawFrame>,
	ready: bool,
	keyframe: bool,
) -> Result<bool, &'static str> {
	let fresh = frame.is_some();
	if let Some(frame) = frame {
		validate_frame(&frame)?;
		*latest = Some(frame);
	}
	Ok(ready && latest.is_some() && (fresh || keyframe))
}

/// Screen encoder preferring the platform hardware H.264 encoder (Media Foundation on
/// Windows, VideoToolbox on macOS) and falling back to openh264 when it is unavailable or
/// fails mid-stream.
#[cfg(not(target_os = "linux"))]
struct ScreenEncoder {
	diagnostics: crate::diagnostics::EncoderRegistration,
	color_workers: convert::Workers,
	software: Option<Encoder>,
	/// Reused I420 picture for openh264.
	i420: Vec<u8>,
	hardware: Option<crate::video_encode::hardware::Encoder>,
	settings: Settings,
	bitrate: u32,
}

#[cfg(not(target_os = "linux"))]
impl ScreenEncoder {
	#[cfg(target_os = "windows")]
	fn prepare_live_change(
		settings: Settings,
		bitrate: u32,
		frame: Option<&RawFrame>,
	) -> Result<Self, &'static str> {
		let mut encoder = Self::new(settings, bitrate)?;
		if let Some(frame) = frame {
			// OpenH264 initializes at the first picture size. Try it before retiring the
			// current encoder, then request a fresh keyframe for the transport.
			encoder.encode(frame, true)?;
		}
		Ok(encoder)
	}

	fn new(settings: Settings, bitrate: u32) -> Result<Self, &'static str> {
		let config = crate::video_encode::Config {
			width: settings.width,
			height: settings.height,
			fps: settings.fps,
			bit_rate: bitrate,
			max_bytes: MAX_ENCODED_BYTES,
			profile: crate::video_encode::Profile::Main,
		};
		#[cfg(target_os = "macos")]
		let hardware = crate::video_encode::hardware::Encoder::new(
			config,
			crate::video_encode::SourceFormat::Bgra,
		)
		.ok();
		#[cfg(target_os = "windows")]
		let hardware = crate::video_encode::hardware::Encoder::new(config).ok();
		let hardware_active = hardware.is_some();
		let software = if hardware_active {
			None
		} else {
			Some(encoder(settings, bitrate)?)
		};
		// SereinK: name the path once per process, like the GPU adapter line. A later fallback
		// rewrites the same bounded file so it never claims hardware after CPU took over.
		static REPORTED: AtomicBool = AtomicBool::new(false);
		if !REPORTED.swap(true, Ordering::Relaxed) {
			report_screen_encoder(
				if hardware_active {
					"hardware H.264"
				} else {
					"software OpenH264"
				},
				settings,
				bitrate,
			);
		}
		Ok(Self {
			diagnostics: crate::diagnostics::EncoderRegistration::new(true, hardware_active),
			color_workers: convert::Workers::new(),
			software,
			i420: Vec::new(),
			hardware,
			settings,
			bitrate,
		})
	}

	fn set_bitrate(&mut self, bitrate: u32) -> Result<bool, &'static str> {
		if self.bitrate == bitrate {
			return Ok(false);
		}
		if self
			.hardware
			.as_mut()
			.is_some_and(|encoder| encoder.set_bitrate(bitrate).is_ok())
		{
			self.bitrate = bitrate;
			return Ok(false);
		}
		if self.hardware.is_none() {
			// OpenH264 exposes no safe runtime bitrate setter, and a restart costs an IDR:
			// follow only large moves so gradual recovery cannot cause a keyframe per second.
			if !software_rate_change(self.bitrate, bitrate) {
				return Ok(false);
			}
			self.software = Some(encoder(self.settings, bitrate)?);
			self.bitrate = bitrate;
		} else {
			// Reopen native encoders that refuse a live rate change at the target rate.
			// Release scarce hardware sessions before requesting their replacement.
			self.hardware = None;
			*self = Self::new(self.settings, bitrate)?;
			if self.hardware.is_none() {
				report_screen_encoder(
					"software OpenH264 (hardware fallback)",
					self.settings,
					bitrate,
				);
			}
		}
		Ok(true)
	}

	fn encode(
		&mut self,
		frame: &RawFrame,
		force_keyframe: bool,
	) -> Result<(Vec<u8>, bool), &'static str> {
		let (width, height) = (self.settings.width as usize, self.settings.height as usize);
		let mut software_force = force_keyframe;
		if let Some(hardware) = self.hardware.as_mut() {
			#[cfg(target_os = "macos")]
			let encoded = hardware.encode(&frame.data, (width, height), force_keyframe);
			#[cfg(target_os = "windows")]
			let encoded = hardware.encode_with(width * height * 3 / 2, force_keyframe, |picture| {
				convert::bgra_to_yuv420(
					&self.color_workers,
					frame,
					width,
					height,
					convert::Chroma::Interleaved,
					picture,
				)
			});
			if let Ok(encoded) = encoded {
				return Ok(encoded);
			}
			// The viewer must restart from a keyframe once the software encoder takes over.
			self.hardware = None;
			self.diagnostics.set(None);
			self.software = Some(encoder(self.settings, self.bitrate)?);
			self.diagnostics.set(Some(false));
			report_screen_encoder(
				"software OpenH264 (hardware fallback)",
				self.settings,
				self.bitrate,
			);
			software_force = true;
		}
		self.i420.resize(width * height * 3 / 2, 0);
		convert::bgra_to_yuv420(
			&self.color_workers,
			frame,
			width,
			height,
			convert::Chroma::Planar,
			&mut self.i420,
		)?;
		let (y, chroma) = self.i420.split_at(width * height);
		let (u, v) = chroma.split_at(width * height / 4);
		encode_yuv(
			self.software.as_mut().expect("software screen encoder"),
			&openh264::formats::YUVSlices::new(
				(y, u, v),
				(width, height),
				(width, width / 2, width / 2),
			),
			software_force,
		)
	}
}

/// Names the chosen encoder in the log and in one bounded file. Called again when hardware
/// gives up mid-stream so the file never keeps reporting the path that was abandoned.
#[cfg(not(target_os = "linux"))]
fn report_screen_encoder(kind: &str, settings: Settings, bitrate: u32) {
	eprintln!("[Serein] screen share encoder: {kind}");
	if let Ok(dir) = std::env::var("LOCALAPPDATA") {
		let path = std::path::Path::new(&dir)
			.join("Serein")
			.join("screen-encoder.txt");
		let _ = std::fs::write(
			path,
			format!(
				"encoder={kind} size={}x{} fps={} bitrate={bitrate}",
				settings.width, settings.height, settings.fps
			),
		);
	}
}

/// Whether a software encoder should restart for a new transport target.
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub(crate) fn software_rate_change(current: u32, target: u32) -> bool {
	// Always honor congestion cuts of at least 15%; grow in 25% steps.
	u64::from(target) * 100 <= u64::from(current) * 85
		|| u64::from(target) * 100 >= u64::from(current) * 125
}

#[cfg(any(target_os = "windows", test))]
pub(crate) fn i420_to_nv12(
	y: &[u8],
	u: &[u8],
	v: &[u8],
	output: &mut [u8],
) -> Result<(), &'static str> {
	if u.len() != v.len() || y.len() != u.len() * 4 || output.len() != y.len() + u.len() + v.len() {
		return Err("Invalid screen encoder color planes");
	}
	output[..y.len()].copy_from_slice(y);
	for (pair, (&u, &v)) in output[y.len()..]
		.as_chunks_mut::<2>()
		.0
		.iter_mut()
		.zip(u.iter().zip(v))
	{
		pair.copy_from_slice(&[u, v]);
	}
	Ok(())
}

pub(super) fn encoder(settings: Settings, bitrate: u32) -> Result<Encoder, &'static str> {
	let config = EncoderConfig::new()
		.bitrate(BitRate::from_bps(
			bitrate.clamp(250_000, settings.bit_rate()),
		))
		.max_frame_rate(FrameRate::from_hz(settings.fps as f32))
		.usage_type(UsageType::ScreenContentRealTime)
		.rate_control_mode(RateControlMode::Bitrate)
		.complexity(if cfg!(target_os = "windows") {
			Complexity::Low
		} else {
			Complexity::Medium
		})
		.num_threads(encoder_threads())
		.intra_frame_period(IntraFramePeriod::from_num_frames(settings.fps * 2));
	Encoder::with_api_config(OpenH264API::from_source(), config)
		.map_err(|_| "Screen video encoder is unavailable")
}

/// SereinK: drop this worker below the UI thread's priority so sharing cannot starve painting.
/// A no-op on platforms without a simple thread-priority call.
#[allow(unsafe_code)]
fn lower_priority() {
	#[cfg(target_os = "windows")]
	{
		use windows::Win32::System::Threading::{
			GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
		};
		// SAFETY: `GetCurrentThread` returns a pseudo-handle valid for the calling thread.
		unsafe {
			let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
		}
	}
	#[cfg(all(unix, not(target_os = "macos")))]
	{
		// SAFETY: adjusting own scheduling priority; a failure just keeps the current one.
		unsafe {
			libc::nice(5);
		}
	}
}

fn encoder_threads() -> u16 {
	// SereinK: leave a core for capture, the UI and the transport; a saturated low-core CPU
	// stalls the whole app during a share. Never ask OpenH264 for more than three threads.
	let cores = std::thread::available_parallelism().map_or(2, |count| count.get());
	cores.saturating_sub(1).clamp(1, 3) as u16
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(super) fn encode_pixels(
	encoder: &mut Encoder,
	yuv: &mut YUVBuffer,
	pixels: &[u8],
	dimensions: (usize, usize),
	force_keyframe: bool,
) -> Result<(Vec<u8>, bool), &'static str> {
	yuv.read_bgra8(BgraSliceU8::new(pixels, dimensions));
	encode_yuv(encoder, yuv, force_keyframe)
}

fn encode_yuv(
	encoder: &mut Encoder,
	yuv: &impl YUVSource,
	force_keyframe: bool,
) -> Result<(Vec<u8>, bool), &'static str> {
	if force_keyframe {
		encoder.force_intra_frame();
	}
	let encoded = encoder
		.encode(yuv)
		.map_err(|_| "Screen video encoding failed")?;
	let is_keyframe = matches!(encoded.frame_type(), FrameType::IDR);
	let mut encoded_len = 0usize;
	for layer_index in 0..encoded.num_layers() {
		let layer = encoded
			.layer(layer_index)
			.ok_or("Screen video encoder returned an invalid layer")?;
		for nal_index in 0..layer.nal_count() {
			encoded_len = encoded_len
				.checked_add(
					layer
						.nal_unit(nal_index)
						.ok_or("Screen video encoder returned an invalid NAL")?
						.len(),
				)
				.filter(|length| *length <= MAX_ENCODED_BYTES)
				.ok_or("Encoded screen frame exceeds the sharing limit; choose a lower quality")?;
		}
	}
	let mut data = Vec::with_capacity(encoded_len);
	encoded.write_vec(&mut data);
	Ok((data, is_keyframe))
}

fn validate_frame(frame: &RawFrame) -> Result<(usize, usize), &'static str> {
	let row_bytes = (frame.width as usize)
		.checked_mul(4)
		.ok_or("Screen capture returned an unsupported frame size")?;
	let required = frame
		.stride
		.checked_mul(frame.height as usize)
		.ok_or("Screen capture returned an unsupported frame size")?;
	if frame.width == 0
		|| frame.height == 0
		|| frame.width > 3840
		|| frame.height > 2160
		|| frame.data.len() > MAX_RAW_BYTES
		|| frame.stride < row_bytes
		|| required > frame.data.len()
	{
		return Err("Screen capture returned an unsupported frame size");
	}

	Ok((row_bytes, required))
}

// Linux capture pulls preview pictures in production; tests use it on every platform.
#[cfg(any(test, target_os = "linux"))]
pub(super) fn preview_frame(frame: &RawFrame) -> Result<image::RgbaImage, &'static str> {
	let mut image = image::RgbaImage::new(1, 1);
	preview_frame_into(&mut image, frame)?;
	Ok(image)
}

/// Tile-sized output, preserving the source aspect ratio and never upscaling.
fn preview_dimensions(width: u32, height: u32) -> (u32, u32) {
	let scale = (f64::from(PREVIEW_MAX_WIDTH) / f64::from(width))
		.min(f64::from(PREVIEW_MAX_HEIGHT) / f64::from(height))
		.min(1.0);
	(
		(f64::from(width) * scale).round().max(1.0) as u32,
		(f64::from(height) * scale).round().max(1.0) as u32,
	)
}

/// SereinK: box-filter captured BGRA straight into a small, reused RGBA tile. Converting and
/// averaging in one pass avoids a native-size RGBA copy and its per-frame allocation.
fn preview_frame_into(image: &mut image::RgbaImage, frame: &RawFrame) -> Result<(), &'static str> {
	let _ = validate_frame(frame)?;
	let (dst_w, dst_h) = preview_dimensions(frame.width, frame.height);
	if image.dimensions() != (dst_w, dst_h) {
		*image = image::RgbaImage::new(dst_w, dst_h);
	}
	let (src_w, src_h) = (frame.width as usize, frame.height as usize);
	let (wide, high) = (dst_w as usize, dst_h as usize);
	let pixels: &mut [u8] = image.as_mut();
	for dy in 0..high {
		let y0 = dy * src_h / high;
		let y1 = ((dy + 1) * src_h / high).max(y0 + 1);
		let row = &mut pixels[dy * wide * 4..(dy + 1) * wide * 4];
		for dx in 0..wide {
			let x0 = dx * src_w / wide;
			let x1 = ((dx + 1) * src_w / wide).max(x0 + 1);
			let (mut b, mut g, mut r) = (0u32, 0u32, 0u32);
			for y in y0..y1 {
				let mut at = y * frame.stride + x0 * 4;
				for _ in x0..x1 {
					b += u32::from(frame.data[at]);
					g += u32::from(frame.data[at + 1]);
					r += u32::from(frame.data[at + 2]);
					at += 4;
				}
			}
			let count = ((x1 - x0) * (y1 - y0)) as u32;
			let at = dx * 4;
			row[at..at + 4].copy_from_slice(&[
				(r / count) as u8,
				(g / count) as u8,
				(b / count) as u8,
				255,
			]);
		}
	}
	Ok(())
}

/// SereinK: put the preview into the existing slot, recycling the buffer egui handed back.
/// Throttle both conversion and repaint: the tile cannot show more than a few pictures a
/// second, and a busy lock simply defers the update to the next frame.
#[cfg(not(target_os = "linux"))]
fn push_preview(
	preview: &Mutex<Option<image::RgbaImage>>,
	frame: &RawFrame,
	wake: &impl Fn(),
	next_wake: &mut Instant,
) -> Result<(), &'static str> {
	let now = Instant::now();
	if now < *next_wake {
		return Ok(());
	}
	let Ok(mut slot) = preview.try_lock() else {
		return Ok(());
	};
	let mut image = slot.take().unwrap_or_default();
	preview_frame_into(&mut image, frame)?;
	*slot = Some(image);
	*next_wake = now + PREVIEW_WAKE_INTERVAL;
	wake();
	Ok(())
}

#[cfg(any(test, target_os = "macos"))]
fn fit_frame(frame: RawFrame, width: u32, height: u32) -> Result<Vec<u8>, &'static str> {
	let (row_bytes, required) = validate_frame(&frame)?;

	let mut packed = if frame.stride == row_bytes {
		frame.data
	} else {
		let mut packed = Vec::with_capacity(row_bytes * frame.height as usize);
		for row in frame.data[..required].chunks_exact(frame.stride) {
			packed.extend_from_slice(&row[..row_bytes]);
		}
		packed
	};
	packed.truncate(row_bytes * frame.height as usize);
	if frame.width == width && frame.height == height {
		return Ok(packed);
	}
	let image = image::RgbaImage::from_raw(frame.width, frame.height, packed)
		.ok_or("Invalid screen frame")?;
	let scale = (f64::from(width) / f64::from(frame.width))
		.min(f64::from(height) / f64::from(frame.height));
	let (scaled_width, scaled_height) = (
		(f64::from(frame.width) * scale).round().max(1.0) as u32,
		(f64::from(frame.height) * scale).round().max(1.0) as u32,
	);
	let scaled = image::imageops::resize(
		&image,
		scaled_width,
		scaled_height,
		image::imageops::FilterType::Triangle,
	);
	let mut output = image::RgbaImage::new(width, height);
	image::imageops::replace(
		&mut output,
		&scaled,
		i64::from((width - scaled_width) / 2),
		i64::from((height - scaled_height) / 2),
	);
	Ok(output.into_raw())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn failed_live_encoder_keeps_the_current_capture_and_allows_retry() {
		let mut source = SourceId::Display(1);
		let mut active = Some("display encoder");
		let switch_to_window = || source = SourceId::Window(2);
		let result =
			install_live_encoder(&mut active, Err("Encoder unavailable"), switch_to_window);

		assert_eq!(result.unwrap_err(), "Encoder unavailable");
		assert_eq!(source, SourceId::Display(1));
		assert_eq!(active, Some("display encoder"));

		install_live_encoder(&mut active, Ok("window encoder"), || {
			source = SourceId::Window(2)
		})
		.unwrap();
		assert_eq!(source, SourceId::Window(2));
		assert_eq!(active, Some("window encoder"));
	}

	#[test]
	fn own_cpal_client_name_carries_the_owning_process_id() {
		assert!(own_cpal_client(Some("cpal-pulseaudio-27190"), 27190));
		// PipeWire may append a stream suffix after the process ID.
		assert!(own_cpal_client(Some("cpal-pulseaudio-27190-call"), 27190));
		assert!(!own_cpal_client(Some("cpal-pulseaudio-271901"), 27190));
		assert!(!own_cpal_client(Some("cpal-pulseaudio-1995"), 27190));
		assert!(!own_cpal_client(Some("cpal-pulseaudio-"), 27190));
		assert!(!own_cpal_client(Some("cpal-pulseaudio-game"), 27190));
		assert!(!own_cpal_client(Some("serein"), 27190));
		assert!(!own_cpal_client(None, 27190));
	}

	#[test]
	fn bitrate_override_can_lower_but_not_raise_the_screen_preset() {
		assert_eq!(capped_bitrate(8_000_000, Some("4000")), 4_000_000);
		assert_eq!(capped_bitrate(2_000_000, Some("4000")), 2_000_000);
		assert_eq!(capped_bitrate(8_000_000, Some("10")), 8_000_000);
	}

	#[test]
	fn idle_screen_keyframe_uses_latest_snapshot_only_when_ready() {
		let frame = |value| RawFrame {
			width: 2,
			height: 2,
			stride: 8,
			data: vec![value; 16],
		};
		let mut latest = None;
		assert!(!retain_screen_frame(&mut latest, None, true, true).unwrap());
		assert!(retain_screen_frame(&mut latest, Some(frame(1)), true, false).unwrap());
		assert!(!retain_screen_frame(&mut latest, None, true, false).unwrap());
		assert!(retain_screen_frame(&mut latest, None, true, true).unwrap());
		// A security pause keeps tracking the source without encoding. Its newest snapshot
		// can be freshly encoded after readiness, even if no further capture event arrives.
		assert!(!retain_screen_frame(&mut latest, Some(frame(2)), false, true).unwrap());
		assert!(!retain_screen_frame(&mut latest, None, false, true).unwrap());
		assert!(retain_screen_frame(&mut latest, None, true, true).unwrap());
		assert_eq!(latest.as_ref().unwrap().data, vec![2; 16]);
		let mut oversized = frame(3);
		oversized.width = 3841;
		assert!(retain_screen_frame(&mut latest, Some(oversized), true, true).is_err());
		assert_eq!(latest.unwrap().data, vec![2; 16]);
	}

	#[test]
	fn local_preview_is_bounded_and_converts_padded_bgra_without_media_readiness() {
		let preview = preview_frame(&RawFrame {
			width: 1,
			height: 2,
			stride: 8,
			data: vec![1, 2, 3, 0, 9, 9, 9, 9, 4, 5, 6, 0, 9, 9, 9, 9],
		})
		.unwrap();
		assert_eq!(preview.as_raw(), &[3, 2, 1, 255, 6, 5, 4, 255]);
		let worker = Worker {
			stop: Arc::new(AtomicBool::new(false)),
			ready: Arc::new(AtomicBool::new(false)),
			preview: Arc::new(Mutex::new(Some(preview))),
			done: None,
			#[cfg(target_os = "linux")]
			status: Arc::new(Mutex::new("")),
			preview_visible: Arc::new(AtomicBool::new(true)),
			captured: Arc::new(AtomicBool::new(false)),
			#[cfg(target_os = "windows")]
			updates: mpsc::sync_channel(1).0,
		};
		assert!(worker.take_preview().is_some());
		assert!(worker.take_preview().is_none());
		assert!(!worker.ready.load(Ordering::Acquire));
		for (width, height, expected) in [
			(3840, 2160, (480, 270)),
			(2, 2160, (1, 270)),
			(3840, 2, (480, 1)),
		] {
			let frame = RawFrame {
				width,
				height,
				stride: width as usize * 4,
				data: vec![0; width as usize * height as usize * 4],
			};
			let preview = preview_frame(&frame).unwrap();
			assert_eq!((preview.width(), preview.height()), expected);
			assert_eq!(
				preview.as_raw().len(),
				expected.0 as usize * expected.1 as usize * 4
			);
		}
		// A solid source stays solid through the box filter that shrinks it to the tile size.
		let solid = RawFrame {
			width: 960,
			height: 540,
			stride: 960 * 4,
			data: [1u8, 2, 3, 255].repeat(960 * 540),
		};
		let preview = preview_frame(&solid).unwrap();
		assert_eq!((preview.width(), preview.height()), (480, 270));
		assert_eq!(&preview.as_raw()[..4], &[3, 2, 1, 255]);
		assert_eq!(&preview.as_raw()[480 * 270 * 4 - 4..], &[3, 2, 1, 255]);
		assert!(
			preview_frame(&RawFrame {
				width: 2,
				height: 2,
				stride: 4,
				data: vec![0; 8],
			})
			.is_err()
		);
	}

	#[test]
	fn synthetic_frame_is_bounded_and_encodes_a_keyframe() {
		let frame = RawFrame {
			width: 2,
			height: 2,
			stride: 12,
			data: vec![255; 24],
		};
		let pixels = fit_frame(frame, 1280, 720).unwrap();
		assert_eq!(pixels.len(), 1280 * 720 * 4);

		let settings = Settings {
			source: SourceId::Display(1),
			width: 1280,
			height: 720,
			fps: 30,
			cursor: true,
			audio: false,
		};
		let mut encoder = encoder(settings, settings.bit_rate()).unwrap();
		let mut yuv = YUVBuffer::new(1280, 720);
		let (encoded, keyframe) =
			encode_pixels(&mut encoder, &mut yuv, &pixels, (1280, 720), true).unwrap();
		assert!(keyframe);
		assert!(!encoded.is_empty() && encoded.len() <= MAX_ENCODED_BYTES);
		assert!(encoded.windows(5).any(|nal| nal == [0, 0, 0, 1, 0x65]));

		assert!(
			fit_frame(
				RawFrame {
					width: 2,
					height: 2,
					stride: 4,
					data: vec![0; 8],
				},
				1280,
				720,
			)
			.is_err()
		);
	}

	#[test]
	fn interleaves_i420_chroma_for_windows_nv12() {
		let mut nv12 = [0; 12];
		i420_to_nv12(&[1, 2, 3, 4, 5, 6, 7, 8], &[9, 10], &[11, 12], &mut nv12).unwrap();
		assert_eq!(nv12, [1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 10, 12]);
		assert!(i420_to_nv12(&[0; 4], &[0; 2], &[0; 2], &mut [0; 8]).is_err());
	}
}
