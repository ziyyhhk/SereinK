#![allow(unsafe_code)] // GDI calls only; every unsafe block has a SAFETY note below.

//! One-shot picker thumbnails from GDI. This is deliberately not a capture session: it
//! holds no Graphics Capture item, asks for no consent, starts no thread, and keeps no
//! handle to the window between calls. The caller runs it on its own bounded worker.

use crate::screen::{Source, SourceId};
use std::mem::size_of;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
	BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS,
	DeleteDC, DeleteObject, GetDC, GetDIBits, GetMonitorInfoW, HBITMAP, HDC, HGDIOBJ, HMONITOR,
	MONITORINFO, ReleaseDC, SRCCOPY, SelectObject, StretchBlt,
};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsIconic};
/// Thumbnail size uploaded to the picker. Bounds both the cache and the texture upload.
const THUMB_WIDTH: u32 = 320;
const THUMB_HEIGHT: u32 = 180;
/// Larger windows are skipped: the intermediate bitmap would be too big for a preview, and
/// the picker already has an icon to fall back to.
const MAX_SOURCE_WIDTH: u32 = 3840;
const MAX_SOURCE_HEIGHT: u32 = 2160;

struct Dc(HDC);

impl Drop for Dc {
	fn drop(&mut self) {
		// SAFETY: this DC was created by `memory_surface` in this module and is still owned here.
		unsafe {
			let _ = DeleteDC(self.0);
		}
	}
}

struct Bitmap(HBITMAP);

impl Drop for Bitmap {
	fn drop(&mut self) {
		// SAFETY: this bitmap was created by `memory_surface` in this module and is still owned.
		unsafe {
			let _ = DeleteObject(HGDIOBJ::from(self.0));
		}
	}
}

/// A memory DC with a bitmap selected into it. Restoring the old object first keeps GDI's
/// ownership rules intact when the fields are dropped.
struct Surface {
	dc: Dc,
	bitmap: Bitmap,
	old: HGDIOBJ,
}

impl Drop for Surface {
	fn drop(&mut self) {
		// SAFETY: both handles are live and `old` was returned by the matching SelectObject.
		unsafe {
			let _ = SelectObject(self.dc.0, self.old);
		}
	}
}

fn memory_surface(width: u32, height: u32) -> Result<Surface, &'static str> {
	if width == 0 || height == 0 || width > MAX_SOURCE_WIDTH || height > MAX_SOURCE_HEIGHT {
		return Err("Thumbnail source size is invalid");
	}
	// SAFETY: a null HWND asks GDI for a memory DC compatible with the screen.
	let dc = unsafe { CreateCompatibleDC(None) };
	if dc.0.is_null() {
		return Err("Thumbnail device context is unavailable");
	}
	let dc = Dc(dc);
	// SAFETY: the compatible DC is valid and the dimensions were bounds-checked above.
	let bitmap = unsafe { CreateCompatibleBitmap(dc.0, width as i32, height as i32) };
	if bitmap.0.is_null() {
		return Err("Thumbnail bitmap is unavailable");
	}
	let bitmap = Bitmap(bitmap);
	// SAFETY: both handles were just created and remain owned by these guards.
	let old = unsafe { SelectObject(dc.0, HGDIOBJ::from(bitmap.0)) };
	if old.0.is_null() {
		return Err("Thumbnail bitmap could not be selected");
	}
	Ok(Surface { dc, bitmap, old })
}

/// Reads a 32-bit bottom-up DIB into a top-down RGBA image, flipping rows and channels.
fn read_surface(
	surface: &Surface,
	width: u32,
	height: u32,
) -> Result<image::RgbaImage, &'static str> {
	let mut info = BITMAPINFO::default();
	info.bmiHeader = BITMAPINFOHEADER {
		biSize: size_of::<BITMAPINFOHEADER>() as u32,
		biWidth: width as i32,
		biHeight: height as i32,
		biPlanes: 1,
		biBitCount: 32,
		biCompression: 0, // BI_RGB
		biSizeImage: width * height * 4,
		..Default::default()
	};
	let mut raw = vec![0u8; width as usize * height as usize * 4];
	// SAFETY: the DC and bitmap are live; `raw` has one 32-bit pixel per source pixel and
	// `info` describes a 32-bit bottom-up DIB of exactly those dimensions.
	let lines = unsafe {
		GetDIBits(
			surface.dc.0,
			surface.bitmap.0,
			0,
			height,
			Some(raw.as_mut_ptr().cast()),
			&mut info,
			DIB_RGB_COLORS,
		)
	};
	if lines != height as i32 {
		return Err("Thumbnail pixels could not be read");
	}
	let row = width as usize * 4;
	let mut rgba = vec![0u8; raw.len()];
	for (dst_row, src_row) in rgba.chunks_exact_mut(row).zip(raw.chunks_exact(row).rev()) {
		for (dst, src) in dst_row.chunks_exact_mut(4).zip(src_row.chunks_exact(4)) {
			dst.copy_from_slice(&[src[2], src[1], src[0], 255]);
		}
	}
	image::RgbaImage::from_raw(width, height, rgba).ok_or("Thumbnail image is invalid")
}

/// A blank print is how Windows reports a minimized or protected window; the picker keeps
/// its icon for those instead of showing a black card.
fn blank(image: &image::RgbaImage) -> bool {
	image
		.as_raw()
		.chunks_exact(4)
		.all(|pixel| pixel[0] == 0 && pixel[1] == 0 && pixel[2] == 0)
}

fn display(id: u64) -> Result<image::RgbaImage, &'static str> {
	if id == 0 {
		return Err("Display is unavailable");
	}
	let monitor = HMONITOR(id as usize as *mut core::ffi::c_void);
	let mut info = MONITORINFO {
		cbSize: size_of::<MONITORINFO>() as u32,
		..Default::default()
	};
	// SAFETY: the handle came from the enumerated source and `info` is a live, sized struct.
	let valid = unsafe { GetMonitorInfoW(monitor, &mut info) };
	if !valid.as_bool() {
		return Err("Display is no longer available");
	}
	let rect = info.rcMonitor;
	let width = (rect.right - rect.left).max(0) as u32;
	let height = (rect.bottom - rect.top).max(0) as u32;
	if width == 0 || height == 0 || width > MAX_SOURCE_WIDTH || height > MAX_SOURCE_HEIGHT {
		return Err("Display has no shareable area");
	}
	let small = memory_surface(THUMB_WIDTH, THUMB_HEIGHT)?;
	// SAFETY: a null HWND returns the desktop DC spanning all monitors; it is released below.
	let screen = unsafe { GetDC(None) };
	if screen.0.is_null() {
		return Err("Screen device context is unavailable");
	}
	// SAFETY: `screen` is live until ReleaseDC, `small.dc` owns a compatible bitmap, and the
	// coordinates came from GetMonitorInfoW. A refused blit leaves a blank card, which reads
	// as unavailable rather than capturing anything.
	let copied = unsafe {
		StretchBlt(
			small.dc.0,
			0,
			0,
			THUMB_WIDTH as i32,
			THUMB_HEIGHT as i32,
			Some(screen),
			rect.left,
			rect.top,
			width as i32,
			height as i32,
			SRCCOPY,
		)
	};
	// SAFETY: release the desktop DC acquired above.
	unsafe {
		let _ = ReleaseDC(None, screen);
	}
	if !copied.as_bool() {
		return Err("Display thumbnail could not be read");
	}
	read_surface(&small, THUMB_WIDTH, THUMB_HEIGHT)
}

/// SereinK: capture the window's *visible* rectangle from the desktop, not `PrintWindow`.
/// PrintWindow returns false or a black frame for most DirectComposition/Chromium and game
/// windows on current Windows, which left the picker showing only icons. A desktop blit of the
/// window rect shows exactly what the owner would see, and costs one small GDI copy.
fn window(id: u64, _width: u32, _height: u32) -> Result<image::RgbaImage, &'static str> {
	if id == 0 {
		return Err("Window is unavailable");
	}
	let hwnd = HWND(id as usize as *mut core::ffi::c_void);
	// SAFETY: the handle came from enumeration and is only queried, never retained.
	if unsafe { IsIconic(hwnd) }.as_bool() {
		return Err("Minimized windows have no visible thumbnail");
	}
	let mut rect = RECT::default();
	// SAFETY: `rect` is a live, sized struct owned by this call.
	if !unsafe { GetWindowRect(hwnd, &mut rect) }.as_bool() {
		return Err("Window is no longer available");
	}
	let width = (rect.right - rect.left).max(0) as u32;
	let height = (rect.bottom - rect.top).max(0) as u32;
	if width == 0 || height == 0 || width > MAX_SOURCE_WIDTH || height > MAX_SOURCE_HEIGHT {
		return Err("Window has no shareable area");
	}
	let small = memory_surface(THUMB_WIDTH, THUMB_HEIGHT)?;
	// SAFETY: a null HWND returns the desktop DC spanning all monitors; it is released below.
	let screen = unsafe { GetDC(None) };
	if screen.0.is_null() {
		return Err("Screen device context is unavailable");
	}
	// SAFETY: both DCs are live and the coordinates came from GetWindowRect.
	let copied = unsafe {
		StretchBlt(
			small.dc.0,
			0,
			0,
			THUMB_WIDTH as i32,
			THUMB_HEIGHT as i32,
			Some(screen),
			rect.left,
			rect.top,
			width as i32,
			height as i32,
			SRCCOPY,
		)
	};
	// SAFETY: release the desktop DC acquired above.
	unsafe {
		let _ = ReleaseDC(None, screen);
	}
	if !copied.as_bool() {
		return Err("Window thumbnail could not be read");
	}
	let image = read_surface(&small, THUMB_WIDTH, THUMB_HEIGHT)?;
	if blank(&image) {
		return Err("Window has no visible content");
	}
	Ok(image)
}

pub(crate) fn capture(source: &Source) -> Result<image::RgbaImage, &'static str> {
	match source.id {
		SourceId::Window(id) => window(id, source.width, source.height),
		SourceId::Display(id) => display(id),
		// System pickers have no handle to snapshot before the owner picks something.
		_ => Err("This source has no one-shot thumbnail"),
	}
}
