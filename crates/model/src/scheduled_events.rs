//! Bounded guild scheduled events. Absent service metadata stays unknown.
use crate::{Id, Patch};

/// Documented entity types for a guild scheduled event.
pub const STAGE_INSTANCE: u8 = 1;
pub const VOICE: u8 = 2;
pub const EXTERNAL: u8 = 3;
/// Documented scheduled-event statuses.
pub const SCHEDULED: u8 = 1;
pub const ACTIVE: u8 = 2;
pub const COMPLETED: u8 = 3;
pub const CANCELED: u8 = 4;
/// The only documented privacy level: guild only.
pub const GUILD_ONLY: u8 = 2;
pub const MAX_EVENTS: usize = 100;
pub const MAX_EVENT_BYTES: usize = 512 * 1024;
/// Cover-image data URIs carry at most 256 KiB of PNG, as server icons do.
pub const MAX_IMAGE_DATA_URI: usize = 22 + 4 * (256_usize * 1024).div_ceil(3);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Event {
	pub id: Id,
	pub guild: Id,
	pub channel_id: Option<Id>,
	pub creator_id: Option<Id>,
	pub name: String,
	pub description: Option<String>,
	/// ISO 8601 start time, as supplied by the service.
	pub start_time: String,
	pub end_time: Option<String>,
	pub privacy_level: u8,
	pub status: u8,
	pub entity_type: u8,
	pub entity_id: Option<Id>,
	pub location: Option<String>,
	/// Cover image hash from the service, or a bounded data URI before it is saved.
	pub image: Option<String>,
	pub user_count: Option<u64>,
}
impl Event {
	pub fn heap_bytes(&self) -> usize {
		self.name.capacity()
			+ self.description.as_ref().map_or(0, String::capacity)
			+ self.start_time.capacity()
			+ self.end_time.as_ref().map_or(0, String::capacity)
			+ self.location.as_ref().map_or(0, String::capacity)
			+ self.image.as_ref().map_or(0, String::capacity)
	}
	pub fn valid(&self) -> bool {
		self.id.0 != 0
			&& self.guild.0 != 0
			&& self.heap_bytes() <= MAX_EVENT_BYTES
			&& valid_name(&self.name)
			&& self
				.description
				.as_ref()
				.is_none_or(|value| !value.is_empty() && text(value, 1000, true))
			&& self.channel_id.is_none_or(|id| id.0 != 0)
			&& self.creator_id.is_none_or(|id| id.0 != 0)
			&& self.entity_id.is_none_or(|id| id.0 != 0)
			&& valid_timestamp(&self.start_time)
			&& self
				.end_time
				.as_ref()
				.is_none_or(|value| valid_timestamp(value))
			&& self.privacy_level == GUILD_ONLY
			&& matches!(self.status, SCHEDULED | ACTIVE | COMPLETED | CANCELED)
			&& self
				.location
				.as_ref()
				.is_none_or(|value| valid_location(value))
			&& self
				.image
				.as_ref()
				.is_none_or(|value| crate::valid_avatar_hash(value) || valid_image_data_uri(value))
			&& match self.entity_type {
				EXTERNAL => {
					self.channel_id.is_none()
						&& self.end_time.is_some()
						&& self
							.location
							.as_ref()
							.is_some_and(|value| valid_location(value))
				}
				STAGE_INSTANCE | VOICE => self.channel_id.is_some() && self.location.is_none(),
				_ => false,
			}
	}
}

/// Parameters for creating one scheduled event. The server assigns
/// `id`, `creator_id`, `entity_id`, `status` and `user_count`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NewEvent {
	pub name: String,
	pub description: Option<String>,
	pub start_time: String,
	pub end_time: Option<String>,
	pub channel_id: Option<Id>,
	pub entity_type: u8,
	pub location: Option<String>,
	/// Cover image as a PNG data URI.
	pub image: Option<String>,
}
impl NewEvent {
	pub fn heap_bytes(&self) -> usize {
		self.name.capacity()
			+ self.description.as_ref().map_or(0, String::capacity)
			+ self.start_time.capacity()
			+ self.end_time.as_ref().map_or(0, String::capacity)
			+ self.location.as_ref().map_or(0, String::capacity)
			+ self.image.as_ref().map_or(0, String::capacity)
	}
	pub fn valid(&self) -> bool {
		self.heap_bytes() <= MAX_EVENT_BYTES
			&& valid_name(&self.name)
			&& self
				.description
				.as_ref()
				.is_none_or(|value| !value.is_empty() && text(value, 1000, true))
			&& self.channel_id.is_none_or(|id| id.0 != 0)
			&& valid_timestamp(&self.start_time)
			&& self
				.end_time
				.as_ref()
				.is_none_or(|value| valid_timestamp(value))
			&& self.image.as_ref().is_none_or(|value| {
				value.capacity() <= MAX_IMAGE_DATA_URI && valid_image_data_uri(value)
			})
			&& match self.entity_type {
				EXTERNAL => {
					self.channel_id.is_none()
						&& self.end_time.is_some()
						&& self
							.location
							.as_ref()
							.is_some_and(|value| valid_location(value))
				}
				STAGE_INSTANCE | VOICE => {
					self.channel_id.is_some()
						&& self.channel_id.is_none_or(|id| id.0 != 0)
						&& self.location.is_none()
				}
				_ => false,
			}
	}
}

/// Fields a modification may set. `Patch::Null` clears a nullable field;
/// `Patch::Absent` (and `None` for non-nullable fields) leaves it unchanged.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Edit {
	pub name: Option<String>,
	pub description: Patch<String>,
	pub channel_id: Patch<Id>,
	pub start_time: Option<String>,
	pub end_time: Patch<String>,
	pub entity_type: Option<u8>,
	/// Lifecycle transition: SCHEDULED=1 ACTIVE=2 COMPLETED=3 CANCELED=4.
	pub status: Option<u8>,
	pub location: Patch<String>,
	/// Replacement cover image as a PNG data URI.
	pub image: Patch<String>,
}
impl Edit {
	pub fn heap_bytes(&self) -> usize {
		self.name.as_ref().map_or(0, String::capacity)
			+ patch_bytes(&self.description)
			+ self.start_time.as_ref().map_or(0, String::capacity)
			+ patch_bytes(&self.end_time)
			+ patch_bytes(&self.location)
			+ patch_bytes(&self.image)
	}
	pub fn is_empty(&self) -> bool {
		self == &Self::default()
	}
	pub fn valid(&self) -> bool {
		self.heap_bytes() <= MAX_EVENT_BYTES
			&& self
				.name
				.as_ref()
				.is_none_or(|value| value.capacity() <= 400 && valid_name(value))
			&& match &self.description {
				Patch::Value(value) => {
					!value.is_empty() && value.capacity() <= 4000 && text(value, 1000, true)
				}
				_ => true,
			}
			&& !matches!(self.channel_id, Patch::Value(Id(0)))
			&& self
				.start_time
				.as_ref()
				.is_none_or(|value| valid_timestamp(value))
			&& match &self.end_time {
				Patch::Value(value) => valid_timestamp(value),
				_ => true,
			}
			&& self
				.entity_type
				.is_none_or(|value| matches!(value, STAGE_INSTANCE | VOICE | EXTERNAL))
			&& self
				.status
				.is_none_or(|value| matches!(value, SCHEDULED | ACTIVE | COMPLETED | CANCELED))
			&& match &self.location {
				Patch::Value(value) => valid_location(value),
				_ => true,
			}
			&& match &self.image {
				Patch::Value(value) => {
					value.capacity() <= MAX_IMAGE_DATA_URI && valid_image_data_uri(value)
				}
				_ => true,
			}
	}
	/// Apply this edit to a known event. Cross-field entity rules are
	/// rechecked by [`Event::valid`] on the merged result, not here.
	pub fn apply(&self, event: &mut Event) {
		if let Some(value) = &self.name {
			event.name.clone_from(value);
		}
		match &self.description {
			Patch::Value(value) => event.description = Some(value.clone()),
			Patch::Null => event.description = None,
			Patch::Absent => {}
		}
		match &self.channel_id {
			Patch::Value(value) => event.channel_id = Some(*value),
			Patch::Null => event.channel_id = None,
			Patch::Absent => {}
		}
		if let Some(value) = &self.start_time {
			event.start_time.clone_from(value);
		}
		match &self.end_time {
			Patch::Value(value) => event.end_time = Some(value.clone()),
			Patch::Null => event.end_time = None,
			Patch::Absent => {}
		}
		if let Some(value) = self.entity_type {
			event.entity_type = value;
		}
		if let Some(value) = self.status {
			event.status = value;
		}
		match &self.location {
			Patch::Value(value) => event.location = Some(value.clone()),
			Patch::Null => event.location = None,
			Patch::Absent => {}
		}
		match &self.image {
			Patch::Value(value) => event.image = Some(value.clone()),
			Patch::Null => event.image = None,
			Patch::Absent => {}
		}
	}
}
fn patch_bytes(value: &Patch<String>) -> usize {
	match value {
		Patch::Value(value) => value.capacity(),
		Patch::Null | Patch::Absent => 0,
	}
}
fn text(value: &str, max: usize, multiline: bool) -> bool {
	value.len() <= max * 4
		&& value.chars().count() <= max
		&& value
			.chars()
			.all(|c| !c.is_control() || (multiline && matches!(c, '\n' | '\r' | '\t')))
}
fn valid_name(value: &str) -> bool {
	!value.trim().is_empty() && text(value, 100, false)
}
fn valid_location(value: &str) -> bool {
	!value.trim().is_empty() && text(value, 100, false)
}
fn valid_image_data_uri(value: &str) -> bool {
	value.len() <= MAX_IMAGE_DATA_URI
		&& value
			.strip_prefix("data:image/png;base64,")
			.is_some_and(|data| {
				!data.is_empty()
					&& data
						.bytes()
						.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
			})
}
fn two_digits(value: &[u8], index: usize) -> Option<u32> {
	let first = *value.get(index)?;
	let second = *value.get(index + 1)?;
	if !first.is_ascii_digit() || !second.is_ascii_digit() {
		return None;
	}
	Some(u32::from(first - b'0') * 10 + u32::from(second - b'0'))
}
fn all_digits(value: &[u8]) -> bool {
	!value.is_empty() && value.iter().all(|b| b.is_ascii_digit())
}
/// Bounded ISO 8601 shape check (`YYYY-MM-DDTHH:MM:SS[.fraction]` with a `Z`
/// or `±HH:MM` offset). The wire layer parses instants strictly and orders
/// start before end; this only rejects text that cannot be an instant.
fn valid_timestamp(value: &str) -> bool {
	let bytes = value.as_bytes();
	if !(20..=64).contains(&bytes.len()) {
		return false;
	}
	let core_end = if matches!(bytes.last(), Some(b'Z' | b'z')) {
		bytes.len() - 1
	} else if bytes.len() >= 6
		&& matches!(bytes.get(bytes.len() - 6), Some(b'+' | b'-'))
		&& bytes.get(bytes.len() - 3) == Some(&b':')
	{
		let hours = two_digits(bytes, bytes.len() - 5);
		let minutes = two_digits(bytes, bytes.len() - 2);
		if !hours.is_some_and(|hours| hours <= 23) || !minutes.is_some_and(|minutes| minutes <= 59)
		{
			return false;
		}
		bytes.len() - 6
	} else {
		return false;
	};
	let Some(core) = bytes.get(..core_end) else {
		return false;
	};
	if core.len() < 19
		|| core.get(4) != Some(&b'-')
		|| core.get(7) != Some(&b'-')
		|| !matches!(core.get(10), Some(b'T' | b't'))
		|| core.get(13) != Some(&b':')
		|| core.get(16) != Some(&b':')
		|| !all_digits(&core[0..4])
	{
		return false;
	}
	let month = two_digits(core, 5);
	let day = two_digits(core, 8);
	let hour = two_digits(core, 11);
	let minute = two_digits(core, 14);
	let second = two_digits(core, 17);
	month.is_some_and(|value| (1..=12).contains(&value))
		&& day.is_some_and(|value| (1..=31).contains(&value))
		&& hour.is_some_and(|value| value <= 23)
		&& minute.is_some_and(|value| value <= 59)
		&& second.is_some_and(|value| value <= 59)
		&& (core.len() == 19
			|| (core.get(19) == Some(&b'.') && core.get(20..).is_some_and(all_digits)))
}
