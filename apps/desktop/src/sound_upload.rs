//! One bounded local soundboard preparation job; selecting a file never uploads it.
use eframe::egui;
use model::Id;
use std::{
	io::Read,
	path::{Path, PathBuf},
	sync::{
		Arc,
		atomic::{AtomicBool, Ordering},
		mpsc,
	},
};

type Scope = (u64, Id, u64);
/// (suggested sound name from the filename, MP3/Ogg data URI)
type Prepared = (String, String);
type Selected = Result<Option<Prepared>, &'static str>;

struct Choosing {
	scope: Scope,
	result: mpsc::Receiver<Selected>,
	cancelled: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct SoundUpload {
	choosing: Option<Choosing>,
}

impl SoundUpload {
	pub fn start(
		&mut self,
		scope: Scope,
		runtime: &tokio::runtime::Handle,
		context: &egui::Context,
		parent: Arc<winit::window::Window>,
	) -> Result<(), &'static str> {
		if self.choosing.is_some() {
			return Err("Close the previous sound picker first");
		}
		let dialog = platform::save::sound_source(parent);
		let (send, result) = mpsc::sync_channel(1);
		let cancelled = Arc::new(AtomicBool::new(false));
		let flag = cancelled.clone();
		let context = context.clone();
		runtime.spawn(async move {
			let result = match dialog.await {
				Some(path) if !flag.load(Ordering::Acquire) => {
					let flag = flag.clone();
					tokio::task::spawn_blocking(move || read(&path, &flag).map(Some))
						.await
						.unwrap_or(Err("Sound preparation interrupted; choose it again"))
				}
				_ => Ok(None),
			};
			let _ = send.send(if flag.load(Ordering::Acquire) {
				Ok(None)
			} else {
				result
			});
			context.request_repaint();
		});
		self.choosing = Some(Choosing {
			scope,
			result,
			cancelled,
		});
		Ok(())
	}

	pub fn cancel(&self) {
		if let Some(job) = &self.choosing {
			job.cancelled.store(true, Ordering::Release);
		}
	}

	pub fn poll(
		&mut self,
		generation: u64,
		valid: impl FnOnce(Id) -> bool,
	) -> Option<(Scope, Selected)> {
		let job = self.choosing.as_ref()?;
		if job.scope.0 != generation || !valid(job.scope.1) {
			self.cancel();
		}
		let result = match job.result.try_recv() {
			Ok(result) => result,
			Err(mpsc::TryRecvError::Empty) => return None,
			Err(mpsc::TryRecvError::Disconnected) => {
				Err("Sound preparation interrupted; choose it again")
			}
		};
		let job = self.choosing.take()?;
		(!job.cancelled.load(Ordering::Acquire)).then_some((job.scope, result))
	}
}

impl Drop for SoundUpload {
	fn drop(&mut self) {
		self.cancel();
	}
}

fn read(path: &Path, cancelled: &AtomicBool) -> Result<Prepared, &'static str> {
	let extension = path
		.extension()
		.and_then(|value| value.to_str())
		.unwrap_or_default()
		.to_ascii_lowercase();
	let ogg = match extension.as_str() {
		"mp3" => false,
		"ogg" => true,
		_ => return Err("Choose an MP3 or Ogg sound file"),
	};
	let metadata =
		std::fs::symlink_metadata(path).map_err(|_| "Could not open the chosen sound")?;
	let cap = model::soundboard::MAX_SOUND_FILE_BYTES as u64;
	if !metadata.is_file()
		|| metadata.file_type().is_symlink()
		|| metadata.len() == 0
		|| metadata.len() > cap
	{
		return Err("Choose a regular MP3 or Ogg file up to 512 KB");
	}
	let mut bytes = Vec::with_capacity(metadata.len() as usize);
	std::fs::File::open(path)
		.map_err(|_| "Could not open the chosen sound")?
		.take(cap + 1)
		.read_to_end(&mut bytes)
		.map_err(|_| "Could not read the chosen sound")?;
	if cancelled.load(Ordering::Acquire) {
		return Err("Sound preparation cancelled");
	}
	let uri = discord_protocol::soundboard::sound_data_uri(&bytes, ogg)
		.ok_or("That file is not a valid MP3 or Ogg sound, or is over 512 KB")?;
	let mut name: String = path
		.file_stem()
		.and_then(|name| name.to_str())
		.unwrap_or("sound")
		.chars()
		.filter(|character| !character.is_control())
		.take(32)
		.collect();
	if name.trim().is_empty() {
		name = "sound".into();
	}
	Ok((name, uri))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn prepared_sound_is_bounded_data_uri() {
		let root = std::env::temp_dir().join("serein-sound-upload-test.mp3");
		let mut bytes = b"ID3".to_vec();
		bytes.extend_from_slice(&[0u8; 100]);
		std::fs::write(&root, &bytes).unwrap();
		let (name, uri) = read(&root, &AtomicBool::new(false)).unwrap();
		assert_eq!(name, "serein-sound-upload-test");
		assert!(uri.starts_with("data:audio/mpeg;base64,"));
		std::fs::remove_file(root).unwrap();
	}
}
