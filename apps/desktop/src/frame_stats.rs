//! Opt-in frame timing for diagnosing lag on machines that cannot use a hardware GPU.
//!
//! Set `SEREINK_STATS=1` before launching: every two seconds one line is appended to
//! `%LOCALAPPDATA%\Serein\frame-stats.txt` and printed to stderr. `interval` is the wall time
//! between frames (so it includes painting and presenting); `work` is the time the previous
//! frame spent in the app's own `logic` and `ui` passes. A large gap between the two means the
//! cost is in the renderer or the swapchain, not in Serein's UI code.

use std::{
	io::Write as _,
	path::PathBuf,
	time::{Duration, Instant},
};

const WINDOW: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct Stats {
	enabled: bool,
	path: Option<PathBuf>,
	last_frame: Option<Instant>,
	last_pass: Option<Instant>,
	window_start: Option<Instant>,
	frames: u32,
	interval_sum: f64,
	interval_max: f64,
	work_sum: f64,
	work_max: f64,
}

impl Stats {
	pub fn new() -> Self {
		let enabled = std::env::var_os("SEREINK_STATS").is_some();
		let path = enabled.then(|| {
			std::env::var_os("LOCALAPPDATA")
				.map(PathBuf::from)
				.unwrap_or_default()
				.join("Serein")
				.join("frame-stats.txt")
		});
		Self {
			enabled,
			path,
			..Self::default()
		}
	}

	/// The frame boundary: called from the raw input hook before every pass.
	pub fn frame(&mut self) {
		if !self.enabled {
			return;
		}
		let now = Instant::now();
		if let Some(last) = self.last_frame {
			let interval = (now - last).as_secs_f64() * 1000.0;
			self.interval_sum += interval;
			self.interval_max = self.interval_max.max(interval);
		}
		if let Some(pass) = self.last_pass {
			let work = (now - pass).as_secs_f64() * 1000.0;
			self.work_sum += work;
			self.work_max = self.work_max.max(work);
		}
		self.last_frame = Some(now);
		self.frames += 1;
		let start = *self.window_start.get_or_insert(now);
		if now - start >= WINDOW {
			self.flush(now - start);
		}
	}

	/// The start of this frame's `logic` pass.
	pub fn pass(&mut self) {
		if self.enabled {
			self.last_pass = Some(Instant::now());
		}
	}

	fn flush(&mut self, elapsed: Duration) {
		let frames = f64::from(self.frames.max(1));
		let line = format!(
			"fps={:.1} frames={} interval_avg={:.1}ms interval_max={:.1}ms work_avg={:.1}ms work_max={:.1}ms",
			frames / elapsed.as_secs_f64().max(0.001),
			self.frames,
			self.interval_sum / frames,
			self.interval_max,
			self.work_sum / frames,
			self.work_max,
		);
		if let Some(path) = &self.path
			&& let Ok(mut file) = std::fs::OpenOptions::new()
				.create(true)
				.append(true)
				.open(path)
		{
			let _ = writeln!(file, "{line}");
		}
		eprintln!("[Serein] {line}");
		self.window_start = Some(Instant::now());
		self.frames = 0;
		self.interval_sum = 0.0;
		self.interval_max = 0.0;
		self.work_sum = 0.0;
		self.work_max = 0.0;
	}
}
