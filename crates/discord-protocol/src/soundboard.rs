//! Documented guild soundboard sounds:
//! https://docs.discord.com/developers/resources/soundboard
//!
//! The sound object carries `sound_id` (not `id`) and no audio data; the list
//! envelope is `{"items": [...]}`. The `soundboard_sounds` envelope and a bare
//! `id` field are tolerated as fallbacks because this client speaks the v9 user
//! API, where undocumented shapes have been observed for sibling routes.
use crate::{DecodeError, UserDto, permissions::List};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use model::{
	Id, Patch,
	soundboard::{Edit, MAX_SOUND_FILE_BYTES, NewSound, Sound},
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

/// Encodes a local MP3/Ogg file as the documented soundboard data URI.
/// Rejects unknown formats and files over Discord's 512 KiB cap.
pub fn sound_data_uri(bytes: &[u8], ogg: bool) -> Option<String> {
	if bytes.is_empty() || bytes.len() > MAX_SOUND_FILE_BYTES {
		return None;
	}
	let valid = if ogg {
		bytes.starts_with(b"OggS")
	} else {
		bytes.starts_with(b"ID3")
			|| (bytes.len() >= 2 && bytes[0] == 0xff && bytes[1] & 0xe0 == 0xe0)
	};
	valid.then(|| {
		format!(
			"data:{};base64,{}",
			if ogg { "audio/ogg" } else { "audio/mpeg" },
			STANDARD.encode(bytes)
		)
	})
}

pub const MAX_WIRE: usize = 1024 * 1024;
pub const MAX_SOUNDS: usize = 1024;

#[derive(Deserialize)]
struct SoundDto {
	name: String,
	#[serde(alias = "id")]
	sound_id: Id,
	volume: f64,
	#[serde(default)]
	emoji_id: Option<Id>,
	#[serde(default)]
	emoji_name: Option<String>,
	#[serde(default)]
	guild_id: Option<Id>,
	available: bool,
	#[serde(default)]
	user: Option<UserDto>,
}
impl SoundDto {
	fn checked(self, guild: Id) -> Result<Sound, DecodeError> {
		if guild.0 == 0
			|| self.guild_id.is_some_and(|id| id != guild)
			|| !self.volume.is_finite()
			|| !(0.0..=1.0).contains(&self.volume)
		{
			return Err(DecodeError);
		}
		let sound = Sound {
			id: self.sound_id,
			guild,
			name: self.name,
			emoji_id: self.emoji_id,
			emoji_name: self.emoji_name,
			volume: self.volume as f32,
			available: self.available,
			user: self.user.map(UserDto::into_model),
		};
		if !sound.valid() {
			return Err(DecodeError);
		}
		Ok(sound)
	}
}

/// Decodes `GET /guilds/{guild}/soundboard-sounds`. A sound naming another guild,
/// or a repeated sound ID, rejects the whole list rather than one row.
pub fn decode_list(bytes: &[u8], guild: Id) -> Result<Vec<Sound>, DecodeError> {
	if bytes.len() > MAX_WIRE {
		return Err(DecodeError);
	}
	#[derive(Deserialize)]
	struct SoundList {
		#[serde(default)]
		items: Option<List<SoundDto, MAX_SOUNDS>>,
		#[serde(default)]
		soundboard_sounds: Option<List<SoundDto, MAX_SOUNDS>>,
	}
	let wire: SoundList = crate::decode(bytes)?;
	let items = match (wire.items, wire.soundboard_sounds) {
		(Some(items), None) => items,
		(None, Some(items)) => items,
		_ => return Err(DecodeError),
	};
	let sounds = items
		.0
		.into_iter()
		.map(|sound| sound.checked(guild))
		.collect::<Result<Vec<_>, _>>()?;
	let mut seen = std::collections::BTreeSet::new();
	if sounds.iter().any(|sound| !seen.insert(sound.id)) {
		return Err(DecodeError);
	}
	Ok(sounds)
}

/// Decodes one created or modified sound, or a single-sound read.
pub fn decode_sound(bytes: &[u8], guild: Id) -> Result<Sound, DecodeError> {
	if bytes.len() > MAX_WIRE {
		return Err(DecodeError);
	}
	let wire: SoundDto = crate::decode(bytes)?;
	wire.checked(guild)
}

/// Decodes a `GUILD_SOUNDBOARD_SOUND_DELETE` dispatch payload
/// (`{"guild_id": ..., "sound_id": ...}`). Unknown future fields are tolerated;
/// both IDs must be valid nonzero Discord IDs (enforced by [`Id`]).
pub fn decode_delete(bytes: &[u8]) -> Result<(Id, Id), DecodeError> {
	if bytes.len() > MAX_WIRE {
		return Err(DecodeError);
	}
	#[derive(Deserialize)]
	struct Deleted {
		guild_id: Id,
		sound_id: Id,
	}
	let wire: Deleted = crate::decode(bytes)?;
	Ok((wire.guild_id, wire.sound_id))
}

/// Decodes a `GUILD_SOUNDBOARD_SOUNDS_UPDATE` dispatch payload
/// (`{"guild_id": ..., "soundboard_sounds": [...]}`), returning the guild and
/// the full replacement list. Each sound gets the same checks as
/// [`decode_list`]: a sound naming another guild, or a repeated sound ID,
/// rejects the whole update.
pub fn decode_list_update(bytes: &[u8]) -> Result<(Id, Vec<Sound>), DecodeError> {
	if bytes.len() > MAX_WIRE {
		return Err(DecodeError);
	}
	#[derive(Deserialize)]
	struct ListUpdate {
		guild_id: Id,
		soundboard_sounds: List<SoundDto, MAX_SOUNDS>,
	}
	let wire: ListUpdate = crate::decode(bytes)?;
	let sounds = wire
		.soundboard_sounds
		.0
		.into_iter()
		.map(|sound| sound.checked(wire.guild_id))
		.collect::<Result<Vec<_>, _>>()?;
	let mut seen = std::collections::BTreeSet::new();
	if sounds.iter().any(|sound| !seen.insert(sound.id)) {
		return Err(DecodeError);
	}
	Ok((wire.guild_id, sounds))
}

/// The create body. The model check bounds the data URI's shape; the payload is
/// also decoded here so an oversized or non-base64 sound never reaches the wire.
pub fn encode_create(sound: &NewSound) -> Result<Value, DecodeError> {
	if !sound.valid() || !valid_sound_data(&sound.sound) {
		return Err(DecodeError);
	}
	let mut body = Map::new();
	body.insert("name".into(), json!(sound.name));
	body.insert("sound".into(), json!(sound.sound));
	if let Some(volume) = sound.volume {
		body.insert("volume".into(), json!(f64::from(volume)));
	}
	if let Some(emoji_id) = sound.emoji_id {
		body.insert("emoji_id".into(), json!(emoji_id));
	}
	if let Some(emoji_name) = &sound.emoji_name {
		body.insert("emoji_name".into(), json!(emoji_name));
	}
	Ok(Value::Object(body))
}

/// The modify body; absent fields are omitted, never sent as null.
pub fn encode_patch(edit: &Edit) -> Result<Value, DecodeError> {
	if !edit.valid() || edit.is_empty() {
		return Err(DecodeError);
	}
	let mut body = Map::new();
	if let Some(name) = &edit.name {
		body.insert("name".into(), json!(name));
	}
	if let Some(volume) = edit.volume {
		body.insert("volume".into(), json!(f64::from(volume)));
	}
	insert_patch(&mut body, "emoji_id", &edit.emoji_id);
	insert_patch(&mut body, "emoji_name", &edit.emoji_name);
	Ok(Value::Object(body))
}
/// The send body for `POST /channels/{channel.id}/send-soundboard-sound`.
/// `source_guild_id` is included iff the sound's guild is nonzero and differs
/// from the channel's guild; an unavailable sound or a zero sound ID is rejected.
pub fn encode_send(
	sound: &model::soundboard::Sound,
	channel_guild: Option<Id>,
) -> Result<Value, DecodeError> {
	if sound.id.0 == 0 || !sound.available {
		return Err(DecodeError);
	}
	let mut body = Map::new();
	body.insert("sound_id".into(), json!(sound.id));
	if sound.guild.0 != 0 && channel_guild != Some(sound.guild) {
		body.insert("source_guild_id".into(), json!(sound.guild));
	}
	Ok(Value::Object(body))
}
fn insert_patch<T: serde::Serialize>(body: &mut Map<String, Value>, key: &str, patch: &Patch<T>) {
	match patch {
		Patch::Value(value) => {
			body.insert(key.into(), json!(value));
		}
		Patch::Null => {
			body.insert(key.into(), Value::Null);
		}
		Patch::Absent => {}
	}
}
fn sound_data(value: &str) -> Option<&str> {
	value
		.strip_prefix("data:audio/mpeg;base64,")
		.or_else(|| value.strip_prefix("data:audio/ogg;base64,"))
}
fn valid_sound_data(value: &str) -> bool {
	sound_data(value).is_some_and(|data| {
		STANDARD
			.decode(data)
			.is_ok_and(|bytes| !bytes.is_empty() && bytes.len() <= MAX_SOUND_FILE_BYTES)
	})
}

#[cfg(test)]
mod tests {
	use super::*;

	const GUILD: Id = Id(613425648685547541);
	const LIST: &str = r#"{"items":[{"name":"Yay","sound_id":"1106714396018884649","volume":1,"emoji_id":"989193655938064464","emoji_name":null,"guild_id":"613425648685547541","available":true,"user":{"id":"42","username":"creator","global_name":"Creator"}},{"name":"quack","sound_id":"1","volume":0.5,"emoji_id":null,"emoji_name":"🦆","available":false}]}"#;

	fn new_sound() -> NewSound {
		NewSound {
			name: "airhorn".into(),
			sound: format!(
				"data:audio/mpeg;base64,{}",
				STANDARD.encode(b"ID3synthetic-audio")
			),
			volume: Some(0.5),
			emoji_id: Some(Id(7)),
			emoji_name: None,
		}
	}

	#[test]
	fn sounds_decode_with_guild_and_creator_and_reject_foreign_or_duplicate_rows() {
		let sounds = decode_list(LIST.as_bytes(), GUILD).unwrap();
		assert_eq!(sounds.len(), 2);
		assert_eq!(sounds[0].id, Id(1106714396018884649));
		assert_eq!(sounds[0].guild, GUILD);
		assert_eq!(sounds[0].volume, 1.0);
		assert_eq!(sounds[0].emoji_id, Some(Id(989193655938064464)));
		assert_eq!(sounds[0].emoji_name, None);
		assert!(sounds[0].available);
		let creator = sounds[0].user.as_ref().unwrap();
		assert_eq!((creator.id, creator.name.as_str()), (Id(42), "Creator"));
		// The second sound omits guild_id, as default sounds do; the requested guild fills it.
		assert_eq!(sounds[1].guild, GUILD);
		assert_eq!(sounds[1].emoji_name.as_deref(), Some("🦆"));
		assert_eq!(sounds[1].volume, 0.5);
		assert!(!sounds[1].available && sounds[1].user.is_none());
		assert_eq!(
			decode_sound(
				br#"{"name":"Yay","sound_id":"5","volume":0.25,"emoji_id":null,"emoji_name":null,"available":true}"#,
				GUILD
			)
			.unwrap()
			.volume,
			0.25
		);

		assert!(decode_list(LIST.as_bytes(), Id(9)).is_err());
		assert!(decode_list(&vec![b' '; MAX_WIRE + 1], GUILD).is_err());
		let payloads: &[&[u8]] = &[
			// Volume above the documented range.
			br#"{"items":[{"name":"loud","sound_id":"5","volume":1.5,"available":true}]}"#,
			// A repeated sound ID.
			br#"{"items":[{"name":"one","sound_id":"5","volume":1,"available":true},{"name":"two","sound_id":"5","volume":1,"available":true}]}"#,
			// No list envelope at all.
			br#"[{"name":"one","sound_id":"5","volume":1,"available":true}]"#,
			// A one-character name is below the documented minimum.
			br#"{"items":[{"name":"x","sound_id":"5","volume":1,"available":true}]}"#,
		];
		for payload in payloads {
			assert!(decode_list(payload, GUILD).is_err(), "{payload:?}");
		}
	}

	#[test]
	fn create_and_patch_bodies_keep_absent_fields_absent_and_reject_invalid_sounds() {
		let sound = new_sound();
		let body = encode_create(&sound).unwrap();
		assert_eq!(body["name"], json!("airhorn"));
		assert_eq!(body["sound"], json!(sound.sound));
		assert_eq!(body["volume"], json!(0.5));
		assert_eq!(body["emoji_id"], json!("7"));
		assert!(body.get("emoji_name").is_none());

		let mut quiet = new_sound();
		quiet.volume = None;
		assert!(encode_create(&quiet).unwrap().get("volume").is_none());

		for invalid in [
			NewSound {
				name: "x".into(),
				..new_sound()
			},
			NewSound {
				name: "n".repeat(33),
				..new_sound()
			},
			NewSound {
				volume: Some(1.5),
				..new_sound()
			},
			NewSound {
				volume: Some(f32::NAN),
				..new_sound()
			},
			NewSound {
				emoji_id: Some(Id(0)),
				..new_sound()
			},
			// Raw base64 without the data URI Discord documents.
			NewSound {
				sound: STANDARD.encode(b"ID3synthetic-audio"),
				..new_sound()
			},
			// A container Discord does not accept for soundboard sounds.
			NewSound {
				sound: format!(
					"data:audio/wav;base64,{}",
					STANDARD.encode(b"RIFFsynthetic")
				),
				..new_sound()
			},
			// Not base64 at all.
			NewSound {
				sound: "data:audio/mpeg;base64,bad!".into(),
				..new_sound()
			},
			// Valid base64, but the decoded file passes the 512 KiB cap.
			NewSound {
				sound: format!(
					"data:audio/ogg;base64,{}",
					STANDARD.encode(vec![0; MAX_SOUND_FILE_BYTES + 1])
				),
				..new_sound()
			},
		] {
			assert!(!invalid.valid() || encode_create(&invalid).is_err());
		}
		assert!(
			encode_create(&NewSound {
				sound: "data:audio/mpeg;base64,bad!".into(),
				..new_sound()
			})
			.is_err()
		);

		let body = encode_patch(&Edit {
			name: Some("new name".into()),
			volume: Some(0.25),
			emoji_id: Patch::Null,
			emoji_name: Patch::Value("🔊".into()),
		})
		.unwrap();
		assert_eq!(
			body,
			json!({"name":"new name","volume":0.25,"emoji_id":null,"emoji_name":"🔊"})
		);
		assert!(encode_patch(&Edit::default()).is_err());
		assert!(
			encode_patch(&Edit {
				emoji_id: Patch::Value(Id(0)),
				..Edit::default()
			})
			.is_err()
		);
	}

	#[test]
	fn soundboard_delete_and_list_update_decode_with_guild_checks() {
		assert_eq!(
			decode_delete(
				br#"{"guild_id":"613425648685547541","sound_id":"5","future_field":true}"#
			)
			.unwrap(),
			(GUILD, Id(5))
		);
		let (guild, sounds) = decode_list_update(
			br#"{"guild_id":"613425648685547541","soundboard_sounds":[{"name":"Yay","sound_id":"5","volume":1,"available":true},{"name":"quack","sound_id":"1","volume":0.5,"emoji_name":"duck","available":false}]}"#,
		)
		.unwrap();
		assert_eq!(guild, GUILD);
		assert_eq!(sounds.len(), 2);
		assert_eq!(sounds[0].id, Id(5));
		// The second sound omits guild_id; the envelope guild fills it.
		assert_eq!(sounds[1].guild, GUILD);
		assert_eq!(sounds[1].emoji_name.as_deref(), Some("duck"));

		for payload in [
			br#"{"guild_id":"613425648685547541","sound_id":"0"}"#.as_slice(),
			br#"{"sound_id":"5"}"#,
			br#"{"guild_id":"613425648685547541"}"#,
		] {
			assert!(decode_delete(payload).is_err(), "{payload:?}");
		}
		for payload in [
			// A sound naming another guild.
			br#"{"guild_id":"613425648685547541","soundboard_sounds":[{"name":"Yay","sound_id":"5","volume":1,"guild_id":"9","available":true}]}"#.as_slice(),
			// A repeated sound ID.
			br#"{"guild_id":"613425648685547541","soundboard_sounds":[{"name":"Yay","sound_id":"5","volume":1,"available":true},{"name":"quack","sound_id":"5","volume":1,"available":true}]}"#,
			// No sound list under the dispatch envelope key.
			br#"{"guild_id":"613425648685547541","items":[]}"#,
		] {
			assert!(decode_list_update(payload).is_err(), "{payload:?}");
		}
		assert!(decode_list_update(&vec![b' '; MAX_WIRE + 1]).is_err());
	}

	#[test]
	fn send_body_includes_source_guild_only_cross_guild_and_rejects_unplayable_sounds() {
		const SOURCE: Id = Id(987654321);
		fn playable_sound(guild: Id) -> Sound {
			Sound {
				id: Id(1106714396018884649),
				guild,
				name: "airhorn".into(),
				emoji_id: None,
				emoji_name: None,
				volume: 1.0,
				available: true,
				user: None,
			}
		}
		assert_eq!(
			encode_send(&playable_sound(SOURCE), Some(GUILD)).unwrap(),
			json!({"sound_id":"1106714396018884649","source_guild_id":"987654321"})
		);
		assert_eq!(
			encode_send(&playable_sound(SOURCE), None).unwrap(),
			json!({"sound_id":"1106714396018884649","source_guild_id":"987654321"})
		);
		assert_eq!(
			encode_send(&playable_sound(GUILD), Some(GUILD)).unwrap(),
			json!({"sound_id":"1106714396018884649"})
		);
		assert_eq!(
			encode_send(&playable_sound(Id(0)), Some(GUILD)).unwrap(),
			json!({"sound_id":"1106714396018884649"})
		);
		let mut unavailable = playable_sound(GUILD);
		unavailable.available = false;
		assert!(encode_send(&unavailable, Some(GUILD)).is_err());
		let mut missing_id = playable_sound(GUILD);
		missing_id.id = Id(0);
		assert!(encode_send(&missing_id, Some(GUILD)).is_err());
	}
}
