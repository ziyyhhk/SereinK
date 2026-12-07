//! Documented guild scheduled-event routes (`/guilds/{id}/scheduled-events`).
use crate::{DecodeError, permissions::List};
use model::{
	Id, Patch,
	scheduled_events::{
		EXTERNAL, Edit, Event, GUILD_ONLY, MAX_EVENTS, NewEvent, STAGE_INSTANCE, VOICE,
	},
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

pub const MAX_WIRE: usize = 1024 * 1024;

#[derive(Deserialize)]
struct EntityMetadata {
	#[serde(default)]
	location: Option<String>,
}
#[derive(Deserialize)]
struct EventWire {
	id: Id,
	guild_id: Id,
	#[serde(default)]
	channel_id: Option<Id>,
	#[serde(default)]
	creator_id: Option<Id>,
	name: String,
	#[serde(default)]
	description: Option<String>,
	scheduled_start_time: String,
	#[serde(default)]
	scheduled_end_time: Option<String>,
	#[serde(default)]
	privacy_level: u8,
	status: u8,
	entity_type: u8,
	#[serde(default)]
	entity_id: Option<Id>,
	#[serde(default)]
	entity_metadata: Option<EntityMetadata>,
	#[serde(default)]
	image: Option<String>,
	#[serde(default)]
	user_count: Option<u64>,
}
impl EventWire {
	fn checked(self) -> Result<Event, DecodeError> {
		let event = Event {
			id: self.id,
			guild: self.guild_id,
			channel_id: self.channel_id,
			creator_id: self.creator_id,
			name: self.name,
			description: self.description,
			start_time: self.scheduled_start_time,
			end_time: self.scheduled_end_time,
			privacy_level: self.privacy_level,
			status: self.status,
			entity_type: self.entity_type,
			entity_id: self.entity_id,
			location: self.entity_metadata.and_then(|value| value.location),
			image: self.image,
			user_count: self.user_count,
		};
		timestamps_valid(&event.start_time, event.end_time.as_deref())?;
		if !event.valid() {
			return Err(DecodeError);
		}
		Ok(event)
	}
}
pub fn decode_list(bytes: &[u8]) -> Result<Vec<Event>, DecodeError> {
	if bytes.len() > MAX_WIRE {
		return Err(DecodeError);
	}
	let wire: List<EventWire, { MAX_EVENTS }> = crate::decode(bytes)?;
	let mut seen = std::collections::BTreeSet::new();
	let mut events = Vec::with_capacity(wire.0.len());
	for value in wire.0 {
		let event = value.checked()?;
		if !seen.insert(event.id) {
			return Err(DecodeError);
		}
		events.push(event);
	}
	Ok(events)
}
/// Decodes a `GUILD_SCHEDULED_EVENT_DELETE` dispatch payload
/// (`{"id": ..., "guild_id": ...}`). Unknown future fields are tolerated;
/// both IDs must be valid nonzero Discord IDs (enforced by [`Id`]).
pub fn decode_delete(bytes: &[u8]) -> Result<(Id, Id), DecodeError> {
	if bytes.len() > MAX_WIRE {
		return Err(DecodeError);
	}
	#[derive(Deserialize)]
	struct Deleted {
		id: Id,
		guild_id: Id,
	}
	let wire: Deleted = crate::decode(bytes)?;
	Ok((wire.id, wire.guild_id))
}
pub fn decode_event(bytes: &[u8]) -> Result<Event, DecodeError> {
	if bytes.len() > MAX_WIRE {
		return Err(DecodeError);
	}
	let wire: EventWire = crate::decode(bytes)?;
	wire.checked()
}
/// The POST body Discord expects. The only documented privacy level is
/// guild-only, so it is sent unconditionally rather than stored on `NewEvent`.
pub fn encode_create(event: &NewEvent) -> Result<Value, DecodeError> {
	if !event.valid() {
		return Err(DecodeError);
	}
	timestamps_valid(&event.start_time, event.end_time.as_deref())?;
	if let Some(image) = &event.image
		&& !crate::group_actions::valid_icon_data_uri(image)
	{
		return Err(DecodeError);
	}
	let mut body = Map::new();
	body.insert("name".into(), json!(event.name));
	body.insert("privacy_level".into(), json!(GUILD_ONLY));
	body.insert("scheduled_start_time".into(), json!(event.start_time));
	if let Some(end_time) = &event.end_time {
		body.insert("scheduled_end_time".into(), json!(end_time));
	}
	if let Some(description) = &event.description {
		body.insert("description".into(), json!(description));
	}
	body.insert("channel_id".into(), json!(event.channel_id));
	body.insert("entity_type".into(), json!(event.entity_type));
	match event.entity_type {
		EXTERNAL => {
			body.insert(
				"entity_metadata".into(),
				json!({"location": event.location}),
			);
		}
		STAGE_INSTANCE | VOICE => {
			body.insert("entity_metadata".into(), Value::Null);
		}
		_ => return Err(DecodeError),
	}
	if let Some(image) = &event.image {
		body.insert("image".into(), json!(image));
	}
	Ok(Value::Object(body))
}
/// The PATCH body for one event. Field-level validity is not enough on its
/// own: the merged event must still satisfy the entity rules, so a change of
/// `entity_type` has to arrive with its channel, location and end time.
pub fn encode_patch(patch: &Edit, existing: &Event) -> Result<Value, DecodeError> {
	if patch.is_empty() || !patch.valid() || !existing.valid() {
		return Err(DecodeError);
	}
	if let Patch::Value(image) = &patch.image
		&& !crate::group_actions::valid_icon_data_uri(image)
	{
		return Err(DecodeError);
	}
	let mut merged = existing.clone();
	patch.apply(&mut merged);
	timestamps_valid(&merged.start_time, merged.end_time.as_deref())?;
	if !merged.valid() {
		return Err(DecodeError);
	}
	let mut body = Map::new();
	if let Some(name) = &patch.name {
		body.insert("name".into(), json!(name));
	}
	match &patch.description {
		Patch::Value(value) => {
			body.insert("description".into(), json!(value));
		}
		Patch::Null => {
			body.insert("description".into(), Value::Null);
		}
		Patch::Absent => {}
	}
	match &patch.channel_id {
		Patch::Value(value) => {
			body.insert("channel_id".into(), json!(value));
		}
		Patch::Null => {
			body.insert("channel_id".into(), Value::Null);
		}
		Patch::Absent => {}
	}
	if let Some(status) = patch.status {
		body.insert("status".into(), json!(status));
	}
	if let Some(start_time) = &patch.start_time {
		body.insert("scheduled_start_time".into(), json!(start_time));
	}
	match &patch.end_time {
		Patch::Value(value) => {
			body.insert("scheduled_end_time".into(), json!(value));
		}
		Patch::Null => {
			body.insert("scheduled_end_time".into(), Value::Null);
		}
		Patch::Absent => {}
	}
	if let Some(entity_type) = patch.entity_type {
		body.insert("entity_type".into(), json!(entity_type));
	}
	match &patch.location {
		Patch::Value(value) => {
			body.insert("entity_metadata".into(), json!({"location": value}));
		}
		Patch::Null => {
			body.insert("entity_metadata".into(), Value::Null);
		}
		Patch::Absent => {}
	}
	match &patch.image {
		Patch::Value(value) => {
			body.insert("image".into(), json!(value));
		}
		Patch::Null => {
			body.insert("image".into(), Value::Null);
		}
		Patch::Absent => {}
	}
	Ok(Value::Object(body))
}
fn timestamps_valid(start: &str, end: Option<&str>) -> Result<(), DecodeError> {
	let start = timestamp(start)?;
	if let Some(end) = end
		&& timestamp(end)? <= start
	{
		return Err(DecodeError);
	}
	Ok(())
}
fn timestamp(value: &str) -> Result<time::OffsetDateTime, DecodeError> {
	if value.len() > 64 {
		return Err(DecodeError);
	}
	time::OffsetDateTime::parse(value, &time::format_description::well_known::Rfc3339)
		.map_err(|_| DecodeError)
}

#[cfg(test)]
mod tests {
	use super::*;

	const VOICE_EVENT: &[u8] = br#"{"id":"30","guild_id":"10","channel_id":"20","creator_id":"40","name":"Launch night","description":"Synthetic","scheduled_start_time":"2026-01-01T20:00:00Z","scheduled_end_time":null,"privacy_level":2,"status":1,"entity_type":2,"entity_id":null,"entity_metadata":null,"image":null,"user_count":7}"#;
	const EXTERNAL_EVENT: &[u8] = br#"{"id":"31","guild_id":"10","channel_id":null,"creator_id":"40","name":"Watch party","scheduled_start_time":"2026-01-02T20:00:00Z","scheduled_end_time":"2026-01-02T23:00:00Z","privacy_level":2,"status":1,"entity_type":3,"entity_id":null,"entity_metadata":{"location":"Synthetic arena"},"image":null}"#;

	fn external_new() -> NewEvent {
		NewEvent {
			name: "Watch party".into(),
			description: None,
			start_time: "2026-01-02T20:00:00Z".into(),
			end_time: Some("2026-01-02T23:00:00Z".into()),
			channel_id: None,
			entity_type: EXTERNAL,
			location: Some("Synthetic arena".into()),
			image: None,
		}
	}

	#[test]
	fn events_round_trip_through_decode_create_and_patch() {
		let event = decode_event(VOICE_EVENT).unwrap();
		assert_eq!(event.id, Id(30));
		assert_eq!(event.guild, Id(10));
		assert_eq!(event.channel_id, Some(Id(20)));
		assert_eq!(event.creator_id, Some(Id(40)));
		assert_eq!(event.entity_type, VOICE);
		assert_eq!(event.location, None);
		assert_eq!(event.user_count, Some(7));

		let list = Value::Array(vec![
			serde_json::from_slice::<Value>(VOICE_EVENT).unwrap(),
			serde_json::from_slice::<Value>(EXTERNAL_EVENT).unwrap(),
		]);
		let list = serde_json::to_vec(&list).unwrap();
		let events = decode_list(&list).unwrap();
		assert_eq!(events.len(), 2);
		assert_eq!(events[1].location.as_deref(), Some("Synthetic arena"));
		assert_eq!(events[1].end_time.as_deref(), Some("2026-01-02T23:00:00Z"));

		let body = encode_create(&external_new()).unwrap();
		assert_eq!(body["privacy_level"], json!(GUILD_ONLY));
		assert_eq!(body["channel_id"], Value::Null);
		assert_eq!(
			body["entity_metadata"]["location"],
			json!("Synthetic arena")
		);
		assert_eq!(body["scheduled_start_time"], json!("2026-01-02T20:00:00Z"));
		assert_eq!(body["scheduled_end_time"], json!("2026-01-02T23:00:00Z"));

		let voice_body = encode_create(&NewEvent {
			channel_id: Some(Id(20)),
			entity_type: VOICE,
			end_time: None,
			location: None,
			..NewEvent {
				name: "Launch night".into(),
				start_time: "2026-01-01T20:00:00Z".into(),
				..external_new()
			}
		})
		.unwrap();
		assert_eq!(voice_body["channel_id"], json!("20"));
		assert_eq!(voice_body["entity_metadata"], Value::Null);
		assert!(voice_body.get("scheduled_end_time").is_none());

		let patch = Edit {
			name: Some("Launch night, moved".into()),
			..Edit::default()
		};
		let body = encode_patch(&patch, &event).unwrap();
		assert_eq!(body, json!({"name": "Launch night, moved"}));
		let mut merged = event.clone();
		patch.apply(&mut merged);
		assert_eq!(merged.name, "Launch night, moved");
		assert!(merged.valid());
	}

	#[test]
	fn external_events_require_end_location_and_null_channel() {
		let mut missing_location = external_new();
		missing_location.location = None;
		assert!(encode_create(&missing_location).is_err());

		let mut missing_end = external_new();
		missing_end.end_time = None;
		assert!(encode_create(&missing_end).is_err());

		let mut with_channel = external_new();
		with_channel.channel_id = Some(Id(20));
		assert!(encode_create(&with_channel).is_err());

		assert!(decode_event(br#"{"id":"31","guild_id":"10","channel_id":null,"name":"Watch party","scheduled_start_time":"2026-01-02T20:00:00Z","scheduled_end_time":"2026-01-02T23:00:00Z","privacy_level":2,"status":1,"entity_type":3,"entity_metadata":null}"#).is_err());
		assert!(decode_event(br#"{"id":"30","guild_id":"10","channel_id":"20","name":"Launch night","scheduled_start_time":"2026-01-01T20:00:00Z","scheduled_end_time":null,"privacy_level":2,"status":1,"entity_type":2,"entity_metadata":{"location":"Synthetic arena"}}"#).is_err());
		assert!(decode_event(br#"{"id":"30","guild_id":"10","channel_id":"20","name":"Launch night","scheduled_start_time":"2026-01-01T20:00:00Z","privacy_level":1,"status":1,"entity_type":2}"#).is_err());
		assert!(decode_event(br#"{"id":"30","guild_id":"10","channel_id":"20","name":"Launch night","scheduled_start_time":"2026-01-01T20:00:00Z","privacy_level":2,"status":1,"entity_type":9}"#).is_err());
	}

	#[test]
	fn scheduled_event_delete_decodes_ids_and_tolerates_future_fields() {
		assert_eq!(
			decode_delete(br#"{"id":"30","guild_id":"10","future_field":{"x":1}}"#).unwrap(),
			(Id(30), Id(10))
		);
		for payload in [
			br#"{"id":"0","guild_id":"10"}"#.as_slice(),
			br#"{"id":"30"}"#,
			br#"{"id":"30","guild_id":"0"}"#,
			br#"{"id":"not-a-number","guild_id":"10"}"#,
			br#"{"id":30,"guild_id":"10"}"#,
		] {
			assert!(decode_delete(payload).is_err(), "{payload:?}");
		}
		assert!(decode_delete(&vec![b' '; MAX_WIRE + 1]).is_err());
	}

	#[test]
	fn malformed_and_oversized_payloads_are_rejected() {
		assert!(decode_event(b"{not json").is_err());
		assert!(decode_list(b"{not json").is_err());
		assert!(decode_list(br#"{"id":"30"}"#).is_err());
		assert!(decode_event(&vec![b' '; MAX_WIRE + 1]).is_err());
		assert!(decode_list(&vec![b' '; MAX_WIRE + 1]).is_err());
		let mut many = Vec::new();
		for _ in 0..MAX_EVENTS + 1 {
			many.push(serde_json::from_slice::<Value>(VOICE_EVENT).unwrap());
		}
		assert!(decode_list(&serde_json::to_vec(&many).unwrap()).is_err());
	}
}
