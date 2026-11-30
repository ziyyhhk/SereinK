//! Pace callback batches into 20 ms packets without discarding normal speech.
use crate::Frame;
use std::sync::mpsc::Receiver;

#[derive(Default)]
pub(crate) struct CapturePacer {
	// One frame of lookahead absorbs callback/worker jitter. The input channel
	// remains capped at eight frames: at most nine frames / 34,560 PCM bytes total.
	pending: Option<Frame>,
}

impl CapturePacer {
	/// Local detection while alone: consume audio without retaining it for transmission.
	pub fn preview(&mut self, input: &Receiver<Frame>) -> Option<Frame> {
		self.pending = None;
		let mut latest = None;
		for _ in 0..8 {
			let Ok(frame) = input.try_recv() else {
				break;
			};
			latest = Some(frame);
		}
		latest
	}

	pub fn next(&mut self, input: &Receiver<Frame>, enabled: bool, stalled: bool) -> Option<Frame> {
		if !enabled {
			// Mute, deafen and security gates still drop the whole partial batch.
			self.pending = None;
			for _ in 0..8 {
				if input.try_recv().is_err() {
					break;
				}
			}
			return None;
		}
		if stalled {
			// A missed tick drops only the stale backlog. Keep the newest frame: each
			// received frame overwrites `pending`, so the older lookahead is discarded and
			// the next tick sends recent speech instead of extending the cutout.
			for _ in 0..8 {
				let Ok(frame) = input.try_recv() else {
					break;
				};
				self.pending = Some(frame);
			}
			return None;
		}
		let frame = self.pending.take();
		self.pending = input.try_recv().ok();
		frame
	}
}
