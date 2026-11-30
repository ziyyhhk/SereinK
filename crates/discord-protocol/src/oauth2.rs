//! Wire decode for the account's own authorization list. The `GET /oauth2/tokens` route and its
//! response are **unofficial** and **live-unverified** (documented by discord-userdoccers and
//! implemented by discord.py-self); the source returns only the most recent authorization per
//! application. No access or refresh token field is read into state.

use crate::DecodeError;
use model::{
	Id,
	oauth2::{
		AuthorizedApp, MAX_DESCRIPTION, MAX_ICON_HASH, MAX_ITEMS, MAX_NAME, MAX_SCOPE, MAX_SCOPES,
	},
};
use serde_json::Value;

/// The REST read is capped at one mebibyte; refuse anything larger before allocating entries.
pub const MAX_RESPONSE: usize = 1024 * 1024;

/// Decodes a bounded list of authorizations. Malformed entries are skipped rather than failing
/// the whole page, so one unexpected object cannot hide the rest of the account's apps.
pub fn authorized_apps(bytes: &[u8]) -> Result<Vec<AuthorizedApp>, DecodeError> {
	if bytes.len() > MAX_RESPONSE {
		return Err(DecodeError);
	}
	let entries: Vec<Value> = serde_json::from_slice(bytes).map_err(|_| DecodeError)?;
	let mut apps = Vec::with_capacity(entries.len().min(MAX_ITEMS));
	for entry in &entries {
		if apps.len() == MAX_ITEMS {
			break;
		}
		if let Some(app) = decode_entry(entry) {
			apps.push(app);
		}
	}
	apps.shrink_to_fit();
	Ok(apps)
}

fn decode_entry(value: &Value) -> Option<AuthorizedApp> {
	let object = value.as_object()?;
	let id = object.get("id")?.as_str()?.parse::<Id>().ok()?;
	let application = object.get("application")?.as_object()?;
	let name = bounded_text(application.get("name"), MAX_NAME)?;
	// Optional fields degrade to empty, never to a guess or a token.
	let description =
		bounded_text(application.get("description"), MAX_DESCRIPTION).unwrap_or_default();
	let icon = application
		.get("icon")
		.and_then(|value| bounded_text(Some(value), MAX_ICON_HASH))
		.filter(|hash| hash.bytes().all(|byte| byte.is_ascii_hexdigit()));
	let scopes = object.get("scopes")?.as_array()?;
	if scopes.len() > MAX_SCOPES {
		return None;
	}
	let scopes = scopes
		.iter()
		.map(|scope| bounded_text(Some(scope), MAX_SCOPE))
		.collect::<Option<Vec<_>>>()?;
	let app = AuthorizedApp {
		id,
		name,
		description,
		scopes,
		icon,
	};
	app.valid().then_some(app)
}

fn bounded_text(value: Option<&Value>, maximum: usize) -> Option<String> {
	let value = value?.as_str()?;
	if value.is_empty()
		|| value.len() > maximum
		|| value.trim().len() != value.len()
		|| value.chars().any(char::is_control)
	{
		return None;
	}
	Some(value.to_owned())
}

#[cfg(test)]
mod tests {
	use super::*;
	use serde_json::json;

	fn decode(value: Value) -> Result<Vec<AuthorizedApp>, DecodeError> {
		authorized_apps(&serde_json::to_vec(&value).unwrap())
	}

	fn app(id: &str, name: &str) -> Value {
		json!({
			"id": id,
			"scopes": ["identify", "email"],
			"application": {"id": "7", "name": name, "description": "A tool", "icon": "abcdef"},
			"disclosures": [1, 2]
		})
	}

	#[test]
	fn decode_skips_malformed_entries_and_never_reads_token_fields() {
		let mut secret = app("9", "Good app");
		secret["access_token"] = json!("SYNTHETIC_ACCESS_TOKEN");
		secret["refresh_token"] = json!("SYNTHETIC_REFRESH_TOKEN");
		let entries = vec![
			secret,
			app("not-a-snowflake", "Bad id"),
			app("10", &"x".repeat(MAX_NAME + 1)),
			json!({"id":"11","scopes":["a".repeat(MAX_SCOPE + 1)],"application":{"name":"Bad scope"}}),
			json!({"id":"12","scopes":vec!["a"; MAX_SCOPES + 1],"application":{"name":"Too many"}}),
			app("13", "Last app"),
		];
		let decoded = decode(Value::Array(entries)).unwrap();
		assert_eq!(
			decoded.iter().map(|app| app.id.0).collect::<Vec<_>>(),
			[9, 13]
		);
		let text = format!("{decoded:?}");
		assert!(!text.contains("SYNTHETIC_ACCESS_TOKEN"));
		assert!(!text.contains("SYNTHETIC_REFRESH_TOKEN"));
		assert_eq!(decoded[0].scopes, ["identify", "email"]);
		assert_eq!(decoded[0].icon.as_deref(), Some("abcdef"));
	}

	#[test]
	fn decode_rejects_oversize_and_non_array_and_caps_item_count() {
		assert!(authorized_apps(&vec![b' '; MAX_RESPONSE + 1]).is_err());
		assert!(decode(json!({"error":"not a list"})).is_err());
		let entries: Vec<Value> = (0..MAX_ITEMS + 25)
			.map(|index| app(&(index as u64 + 1).to_string(), "Synthetic"))
			.collect();
		assert_eq!(decode(Value::Array(entries)).unwrap().len(), MAX_ITEMS);
	}
}
