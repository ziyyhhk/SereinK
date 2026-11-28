//! Discord DM and guild voice media. No bot manager, relay, recording, or key persistence.
mod activity;
pub mod audio;
pub mod camera;
mod capture;
mod crypto;
mod diagnostics;
mod jitter;
mod mixer;
mod presentation;
pub mod screen;
mod stream_audio_receive;
mod stream_playout;
mod stream_sync;
mod teardown;
mod timer;
mod transport;
mod transport_feedback;
mod video;
mod video_av1;
mod video_codec;
// Linux has no shared hardware encoder, but the camera's GStreamer encoder still takes the
// same configuration, so the facade is compiled on every supported platform.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
mod video_encode;
mod video_feedback;
mod video_hevc;
mod video_playout;
mod video_receive;
mod video_sps;
pub use crypto::Identity;
pub use teardown::wait_for_media_threads;
pub use transport::{DISCONNECTED_BY_DISCORD, run, run_stream, run_with_identity, watch_stream};
pub use video_receive::{RemoteFrame, VideoSink};
pub mod camera_video;

pub use presentation::{PlaybackFrame, Presentation};

pub type Frame = [f32; 960];
/// At most this many soundboard sounds are tracked per device.
pub const MAX_SOUNDBOARD_SOUNDS: usize = 32;
/// One decoded 20 ms mono48k injection frame, tagged with the playback epoch it belongs to.
/// Frames from a stopped or replaced sound carry an older epoch and are discarded in the tick.
#[derive(Clone, Copy)]
pub struct SoundboardFrame {
	/// Stable numeric id of the sound, zero when unused.
	pub id: u64,
	/// Playback epoch; equal to [`Controls::soundboard_epoch`] while current.
	pub epoch: u64,
	pub samples: Frame,
}
#[derive(Clone, Copy)]
pub struct Controls {
	pub muted: bool,
	/// Local indicator threshold; independent of received participants.
	pub activity_threshold_db: i16,
	/// Zero means off; a new value invalidates frames from the previous camera instance.
	pub camera: u64,
	pub camera_rate: model::voice_settings::CameraFrameRate,
	pub deafened: bool,
	/// Session-only playback percentages (0–200); zero user IDs are unused.
	pub user_volumes: [(u64, u16); 64],
	/// Watched stream playback percentage, independently muted with zero.
	pub stream_volume: u16,
	/// Global soundboard playback percentage; zero or [`Self::soundboard_muted`] silences it.
	pub soundboard_volume: u16,
	pub soundboard_muted: bool,
	/// Bumped on stop, removal or replacement; older injected frames are discarded.
	pub soundboard_epoch: u64,
	/// Per-sound `(id, percentage, muted)` slots; zero ids are unused.
	pub soundboard_sounds: [(u64, u16, bool); MAX_SOUNDBOARD_SOUNDS],
}
impl Default for Controls {
	fn default() -> Self {
		Self {
			muted: false,
			activity_threshold_db: -45,
			camera: 0,
			camera_rate: model::voice_settings::CameraFrameRate::default(),
			deafened: false,
			user_volumes: [(0, 100); 64],
			stream_volume: 100,
			soundboard_volume: 100,
			soundboard_muted: false,
			soundboard_epoch: 0,
			soundboard_sounds: [(0, 100, false); MAX_SOUNDBOARD_SOUNDS],
		}
	}
}
pub enum Status {
	Connecting,
	Discovering,
	TransportReady,
	CameraAvailable(bool),
	Securing,
	WaitingForPeer,
	Ready {
		privacy_code: String,
	},
	RemoteAudio,
	/// Round trip on the call's signaling socket. Cleared when the socket is replaced.
	Latency(Option<std::time::Duration>),
	/// Latest active user IDs, zero-padded to the 64-participant limit.
	Speaking(Box<[u64; 64]>),
}

#[cfg(test)]
mod test_mls;

// Exercise the exact vendored SHAKE adapter, without enabling unused HPKE backends.
#[cfg(test)]
#[path = "../../../vendor/hpke-rs/src/serein_sha3.rs"]
mod hpke_sha3;
