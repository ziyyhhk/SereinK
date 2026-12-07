//! One bounded guild soundboard sound.
//!
//! The retained [`Sound`] never carries audio data: the service sound object has no
//! audio field, and files are fetched from the CDN by ID. The base64 data URI exists
//! only transiently on [`NewSound`] for a single create request, mirroring how an
//! icon data URI rides on an edit before it becomes a stored hash.
use crate::{Id, Patch, User};

/// Documented sound names are 2-32 characters.
pub const MAX_NAME_CHARS: usize = 32;
/// Standard-emoji names are one unicode character in the docs; ZWJ/flag sequences
/// need a few code points, so the bound stays generous but finite.
pub const MAX_EMOJI_NAME_CHARS: usize = 32;
/// Documented maximum sound file size is 512 KiB (with a separate duration cap).
pub const MAX_SOUND_FILE_BYTES: usize = 512 * 1024;
/// Longest accepted data URI prefix is `data:audio/mpeg;base64,` (23 bytes).
pub const MAX_SOUND_DATA_URI: usize = 23 + 4 * MAX_SOUND_FILE_BYTES.div_ceil(3);
pub const MAX_SOUND_BYTES: usize = 4096;
pub const MAX_NEW_SOUND_BYTES: usize = MAX_SOUND_DATA_URI + 4096;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sound {
	pub id: Id,
	pub guild: Id,
	pub name: String,
	pub emoji_id: Option<Id>,
	pub emoji_name: Option<String>,
	pub volume: f32,
	pub available: bool,
	pub user: Option<User>,
}
impl Sound {
	pub fn heap_bytes(&self) -> usize {
		self.name.capacity()
			+ self.emoji_name.as_ref().map_or(0, String::capacity)
			+ self.user.as_ref().map_or(0, User::heap_bytes)
	}
	pub fn valid(&self) -> bool {
		self.id.0 != 0
			&& self.guild.0 != 0
			&& valid_name(&self.name)
			&& valid_volume(self.volume)
			&& self.emoji_id.is_none_or(|id| id.0 != 0)
			&& self.emoji_name.as_deref().is_none_or(valid_emoji_name)
			&& self.user.as_ref().is_none_or(|user| user.id.0 != 0)
			&& self.heap_bytes() <= MAX_SOUND_BYTES
	}
}

/// Parameters for creating one sound. `sound` is the base64 data URI Discord expects
/// (`data:audio/mpeg;base64,...` or `data:audio/ogg;base64,...`); `volume` absent
/// means Discord applies its default of 1.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewSound {
	pub name: String,
	pub sound: String,
	pub volume: Option<f32>,
	pub emoji_id: Option<Id>,
	pub emoji_name: Option<String>,
}
impl NewSound {
	pub fn heap_bytes(&self) -> usize {
		self.name.capacity()
			+ self.sound.capacity()
			+ self.emoji_name.as_ref().map_or(0, String::capacity)
	}
	pub fn valid(&self) -> bool {
		self.sound.capacity() <= MAX_SOUND_DATA_URI
			&& self.heap_bytes() <= MAX_NEW_SOUND_BYTES
			&& valid_name(&self.name)
			&& valid_sound_data_uri(&self.sound)
			&& self.volume.is_none_or(valid_volume)
			&& self.emoji_id.is_none_or(|id| id.0 != 0)
			&& self.emoji_name.as_deref().is_none_or(valid_emoji_name)
	}
}

/// A partial modify. Absent emoji fields leave the emoji alone; `Patch::Null`
/// clears it. The audio itself cannot be replaced through this endpoint.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Edit {
	pub name: Option<String>,
	pub volume: Option<f32>,
	pub emoji_id: Patch<Id>,
	pub emoji_name: Patch<String>,
}
impl Edit {
	pub fn is_empty(&self) -> bool {
		self == &Self::default()
	}
	pub fn valid(&self) -> bool {
		self.name
			.as_ref()
			.is_none_or(|name| name.capacity() <= MAX_NAME_CHARS * 4 && valid_name(name))
			&& self.volume.is_none_or(valid_volume)
			&& !matches!(self.emoji_id, Patch::Value(Id(0)))
			&& match &self.emoji_name {
				Patch::Value(name) => {
					name.capacity() <= MAX_EMOJI_NAME_CHARS * 4 && valid_emoji_name(name)
				}
				_ => true,
			}
	}
}
fn valid_volume(volume: f32) -> bool {
	volume.is_finite() && (0.0..=1.0).contains(&volume)
}
fn valid_name(value: &str) -> bool {
	(2..=MAX_NAME_CHARS).contains(&value.chars().count()) && text(value, MAX_NAME_CHARS)
}
fn valid_emoji_name(value: &str) -> bool {
	!value.trim().is_empty() && text(value, MAX_EMOJI_NAME_CHARS)
}
fn text(value: &str, max: usize) -> bool {
	value.len() <= max * 4 && value.chars().count() <= max && !value.chars().any(char::is_control)
}
fn valid_sound_data_uri(value: &str) -> bool {
	let data = value
		.strip_prefix("data:audio/mpeg;base64,")
		.or_else(|| value.strip_prefix("data:audio/ogg;base64,"));
	let Some(data) = data else {
		return false;
	};
	!data.is_empty()
		&& data.len() <= 4 * MAX_SOUND_FILE_BYTES.div_ceil(3)
		&& data
			.bytes()
			.all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
}
