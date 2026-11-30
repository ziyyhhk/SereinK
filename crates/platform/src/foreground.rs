//! Read-only foreground executable identity and the native styles for the in-game call overlay.
//! Queries only the window that owns the foreground and this user's limited process handle;
//! never reads another user's processes, memory, arguments, environment or open files.

/// Saves the window's original extended style so the overlay can restore it exactly.
#[derive(Default)]
pub struct OverlayWindow {
	#[cfg(target_os = "windows")]
	original_style: Option<isize>,
	active: bool,
}

impl OverlayWindow {
	/// Applies (or restores) topmost, layered, click-through and no-activate styles on the
	/// existing winit HWND. No second window and no eframe viewport is created.
	pub fn set(&mut self, window: &winit::window::Window, enabled: bool) -> bool {
		#[cfg(target_os = "windows")]
		{
			native::set_overlay(window, &mut self.original_style, &mut self.active, enabled)
		}
		#[cfg(not(target_os = "windows"))]
		{
			let _ = (window, enabled);
			self.active = false;
			false
		}
	}

	pub fn is_active(&self) -> bool {
		self.active
	}
}

/// Full image path of the executable owning the foreground window, when it can be queried.
pub fn foreground_executable() -> Option<String> {
	#[cfg(target_os = "windows")]
	{
		native::foreground_executable()
	}
	#[cfg(not(target_os = "windows"))]
	{
		None
	}
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
mod native {
	use windows::{
		Win32::{
			Foundation::{CloseHandle, HWND},
			System::Threading::{
				OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
				QueryFullProcessImageNameW,
			},
			UI::WindowsAndMessaging::{
				GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW, GetWindowThreadProcessId,
				HWND_NOTOPMOST, HWND_TOPMOST, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
				SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, WS_EX_LAYERED,
				WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
			},
		},
		core::PWSTR,
	};
	use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

	// One extra unit distinguishes an overlong image path from an exactly bounded one.
	const MAX_PATH_UNITS: usize = 512;
	const OVERLAY_BITS: u32 =
		WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0;

	pub fn foreground_executable() -> Option<String> {
		// SAFETY: this only queries the live foreground window; no pointer is passed in.
		let hwnd = unsafe { GetForegroundWindow() };
		if hwnd.0.is_null() {
			return None;
		}
		let mut pid = 0u32;
		// SAFETY: the foreground HWND is live for this synchronous call and `pid` outlives it.
		let _thread = unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
		if pid == 0 {
			return None;
		}
		// SAFETY: a failed open returns an error, never a handle; this grants query only.
		let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
		let mut buffer = [0u16; MAX_PATH_UNITS + 1];
		let mut length = buffer.len() as u32;
		// SAFETY: the buffer is writable for `length` UTF-16 units and outlives the call.
		let read = unsafe {
			QueryFullProcessImageNameW(
				process,
				PROCESS_NAME_WIN32,
				PWSTR(buffer.as_mut_ptr()),
				&mut length,
			)
		};
		// SAFETY: this function owns the successful OpenProcess result.
		let _ = unsafe { CloseHandle(process) };
		read.ok()?;
		String::from_utf16(buffer.get(..length as usize)?).ok()
	}

	pub fn set_overlay(
		window: &winit::window::Window,
		original_style: &mut Option<isize>,
		active: &mut bool,
		enabled: bool,
	) -> bool {
		let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|h| h.as_raw()) else {
			return false;
		};
		// SAFETY: winit keeps this HWND alive for the borrowed window; no callback data is stored.
		let hwnd = HWND(handle.hwnd.get() as _);
		unsafe {
			let current = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
			if current == 0 {
				return false;
			}
			if enabled {
				let saved = *original_style.get_or_insert(current);
				let wanted = saved | OVERLAY_BITS as isize;
				if current != wanted {
					if SetWindowLongPtrW(hwnd, GWL_EXSTYLE, wanted) == 0 {
						return false;
					}
					let _ = SetWindowPos(
						hwnd,
						None,
						0,
						0,
						0,
						0,
						SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
					);
				}
				if current & WS_EX_TOPMOST.0 as isize == 0 {
					let _ = SetWindowPos(
						hwnd,
						Some(HWND_TOPMOST),
						0,
						0,
						0,
						0,
						SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
					);
				}
				*active = true;
			} else {
				let saved = original_style.take().unwrap_or(current);
				let insert_after = if saved & WS_EX_TOPMOST.0 as isize == 0 {
					HWND_NOTOPMOST
				} else {
					HWND_TOPMOST
				};
				let _ = SetWindowPos(
					hwnd,
					Some(insert_after),
					0,
					0,
					0,
					0,
					SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
				);
				if SetWindowLongPtrW(hwnd, GWL_EXSTYLE, saved) == 0 {
					return false;
				}
				let _ = SetWindowPos(
					hwnd,
					None,
					0,
					0,
					0,
					0,
					SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
				);
				*active = false;
			}
		}
		true
	}
}
