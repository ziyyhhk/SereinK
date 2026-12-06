//! One-shot picker thumbnails from Windows Graphics Capture.
//!
//! A Graphics Capture session reads the window's composited surface, so an occluded or
//! GPU-rendered window still produces a picture — the same backend the share itself uses. This
//! file deliberately holds no session between calls: each `capture` starts a session, takes its
//! first frame, and stops it again. The one frame lands in a small bounded slot and the existing
//! picker worker stays in charge of ordering and cancellation.

use crate::screen::{Source, SourceId};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use windows_capture::{
	capture::{Context, GraphicsCaptureApiError, GraphicsCaptureApiHandler},
	frame::Frame,
	graphics_capture_api::InternalCaptureControl,
	monitor::Monitor,
	settings::{
		ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
		GraphicsCaptureItemType, MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
	},
	window::Window,
};

/// Thumbnail size uploaded to the picker. Bounds both the cache and the texture upload.
const THUMB_WIDTH: u32 = 320;
const THUMB_HEIGHT: u32 = 180;
/// A frame larger than this is skipped instead of downscaled: the intermediate copy would cost
/// more than a preview is worth, and the picker already has an icon to fall back to.
const MAX_FRAME_WIDTH: u32 = 3840;
const MAX_FRAME_HEIGHT: u32 = 2160;
/// How long one call waits for a first frame before giving up. The picker worker runs several of
/// these back to back, so each one has to be short.
const FRAME_TIMEOUT: Duration = Duration::from_millis(1500);
const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// The single frame a capture hands back. Sized by the thumbnail, not by the source.
type Slot = Arc<Mutex<Option<image::RgbaImage>>>;

struct Flags {
	frame: Slot,
}

struct Handler(Flags);

impl GraphicsCaptureApiHandler for Handler {
	type Flags = Flags;
	type Error = &'static str;

	fn new(context: Context<Self::Flags>) -> Result<Self, Self::Error> {
		Ok(Self(context.flags))
	}

	fn on_frame_arrived(
		&mut self,
		frame: &mut Frame,
		control: InternalCaptureControl,
	) -> Result<(), Self::Error> {
		let thumbnail = thumbnail(frame)?;
		if let Ok(mut slot) = self.0.frame.lock() {
			*slot = Some(thumbnail);
		}
		// One frame is all a picker preview needs. Ending here also lets the capture thread
		// unwind on its own instead of waiting for the caller to drive it.
		control.stop();
		Ok(())
	}
}

/// Copies the first frame into a top-down RGBA thumbnail. Graphics Capture hands out rows with a
/// device pitch, so each row is indexed by that pitch rather than by the frame width. The source
/// rectangle is box-filtered down to the thumbnail size; alpha is forced opaque because the
/// captured surface may carry no alpha at all.
fn thumbnail(frame: &mut Frame<'_>) -> Result<image::RgbaImage, &'static str> {
	let (width, height) = (frame.width(), frame.height());
	if width == 0 || height == 0 || width > MAX_FRAME_WIDTH || height > MAX_FRAME_HEIGHT {
		return Err("Captured frame exceeds the thumbnail limit");
	}
	let mut buffer = frame
		.buffer()
		.map_err(|_| "Captured frame could not be read")?;
	if buffer.color_format() != ColorFormat::Rgba8 {
		return Err("Captured frame has an unexpected pixel format");
	}
	let stride = buffer.row_pitch() as usize;
	let row_bytes = (width as usize)
		.checked_mul(4)
		.ok_or("Captured frame row is invalid")?;
	if stride < row_bytes {
		return Err("Captured frame has an invalid stride");
	}
	let raw = buffer.as_raw_buffer();
	if raw.len()
		< stride
			.checked_mul(height as usize)
			.ok_or("Captured frame is too large")?
	{
		return Err("Captured frame buffer is incomplete");
	}

	let mut out = vec![0u8; THUMB_WIDTH as usize * THUMB_HEIGHT as usize * 4];
	for ty in 0..THUMB_HEIGHT {
		let y0 = (ty * height) / THUMB_HEIGHT;
		let y1 = (((ty + 1) * height) / THUMB_HEIGHT).max(y0 + 1);
		for tx in 0..THUMB_WIDTH {
			let x0 = (tx * width) / THUMB_WIDTH;
			let x1 = (((tx + 1) * width) / THUMB_WIDTH).max(x0 + 1);
			let mut sum = [0u32; 3];
			for y in y0..y1 {
				let row = &raw[(y as usize) * stride..];
				for x in x0..x1 {
					let pixel = &row[(x as usize) * 4..][..4];
					sum[0] += pixel[0] as u32;
					sum[1] += pixel[1] as u32;
					sum[2] += pixel[2] as u32;
				}
			}
			let count = (x1 - x0) * (y1 - y0);
			let at = ((ty * THUMB_WIDTH + tx) as usize) * 4;
			out[at] = (sum[0] / count) as u8;
			out[at + 1] = (sum[1] / count) as u8;
			out[at + 2] = (sum[2] / count) as u8;
			out[at + 3] = 255;
		}
	}
	image::RgbaImage::from_raw(THUMB_WIDTH, THUMB_HEIGHT, out).ok_or("Thumbnail image is invalid")
}

/// A blank frame is how Windows reports a protected or not-yet-rendered window; the picker keeps
/// its icon for those instead of showing a black card.
fn blank(image: &image::RgbaImage) -> bool {
	image
		.as_raw()
		.as_chunks::<4>()
		.0
		.iter()
		.all(|pixel| pixel[0] == 0 && pixel[1] == 0 && pixel[2] == 0)
}

/// Runs one capture session for the item and returns its first frame.
///
/// Every optional session setting stays at its default so an older Windows build cannot reject
/// the session for lacking cursor, border or interval configuration; only the pixel format
/// matters here. The handler stops the session after one frame; on a timeout this still asks
/// Windows to stop and joins the worker, so no capture thread outlives the thumbnail call.
fn one_shot<T>(item: T) -> Result<image::RgbaImage, &'static str>
where
	T: TryInto<GraphicsCaptureItemType> + Send + 'static,
{
	let slot: Slot = Arc::new(Mutex::new(None));
	let flags = Flags {
		frame: Arc::clone(&slot),
	};
	let settings = Settings::new(
		item,
		CursorCaptureSettings::Default,
		DrawBorderSettings::Default,
		SecondaryWindowSettings::Default,
		MinimumUpdateIntervalSettings::Default,
		DirtyRegionSettings::Default,
		ColorFormat::Rgba8,
		flags,
	);
	let control = Handler::start_free_threaded(settings).map_err(|error| start_failure(&error))?;
	let deadline = Instant::now() + FRAME_TIMEOUT;
	loop {
		let ready = slot
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.is_some();
		if ready || control.is_finished() || Instant::now() >= deadline {
			break;
		}
		std::thread::sleep(POLL_INTERVAL);
	}
	let _ = control.stop();
	let image = slot
		.lock()
		.unwrap_or_else(PoisonError::into_inner)
		.take()
		.ok_or("No thumbnail frame was captured")?;
	if blank(&image) {
		return Err("Captured source has no visible content");
	}
	Ok(image)
}

/// `E_ACCESSDENIED`; Windows 11's "Screenshots and screen recording" privacy setting returns it.
const ACCESS_DENIED: u32 = 0x8007_0005;
const DENIED: &str = "Windows blocked screen capture for this app";

fn start_failure(error: &GraphicsCaptureApiError<&'static str>) -> &'static str {
	use windows_capture::graphics_capture_api;
	match error {
		GraphicsCaptureApiError::GraphicsCaptureApiError(
			graphics_capture_api::Error::WindowsError(windows),
		) if windows.code().0 as u32 == ACCESS_DENIED => DENIED,
		GraphicsCaptureApiError::DirectXError(_) => {
			"The graphics driver could not start screen capture"
		}
		GraphicsCaptureApiError::FailedToInitWinRT
		| GraphicsCaptureApiError::FailedToCreateDispatcherQueueController
		| GraphicsCaptureApiError::FailedToShutdownDispatcherQueue
		| GraphicsCaptureApiError::FailedToSetDispatcherQueueCompletedHandler
		| GraphicsCaptureApiError::FailedToRunMessageLoop
		| GraphicsCaptureApiError::FailedToStartCaptureThread
		| GraphicsCaptureApiError::FailedToJoinThread => {
			"Windows could not start its screen-capture service"
		}
		GraphicsCaptureApiError::ItemConvertFailed => {
			"The selected screen or window cannot be captured"
		}
		GraphicsCaptureApiError::GraphicsCaptureApiError(
			graphics_capture_api::Error::Unsupported,
		) => "Windows Graphics Capture is unavailable on this Windows build",
		GraphicsCaptureApiError::GraphicsCaptureApiError(_) => {
			"Windows refused to start screen capture"
		}
		GraphicsCaptureApiError::NewHandlerError(_)
		| GraphicsCaptureApiError::FrameHandlerError(_) => "Screen capture could not be started",
	}
}

fn monitor_id(monitor: &Monitor) -> u64 {
	u64::try_from(monitor.as_raw_hmonitor() as usize).unwrap_or(0)
}

fn window_id(window: &Window) -> u64 {
	u64::try_from(window.as_raw_hwnd() as usize).unwrap_or(0)
}

pub(crate) fn capture(source: &Source) -> Result<image::RgbaImage, &'static str> {
	match source.id {
		SourceId::Display(id) => {
			let monitor = Monitor::enumerate()
				.map_err(|_| "Displays could not be enumerated")?
				.into_iter()
				.find(|monitor| monitor_id(monitor) == id)
				.ok_or("Selected display is no longer available")?;
			one_shot(monitor)
		}
		SourceId::Window(id) => {
			let window = Window::enumerate()
				.map_err(|_| "Windows could not be enumerated")?
				.into_iter()
				.find(|window| window_id(window) == id)
				.ok_or("Selected window is no longer available")?;
			one_shot(window)
		}
		// System pickers have no capture item until the owner chooses something.
		_ => Err("This source has no one-shot thumbnail"),
	}
}
