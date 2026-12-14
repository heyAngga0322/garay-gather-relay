//! Media State

use dioxus::prelude::*;

#[derive(Clone, Default)]
pub struct MediaState {
    pub local_stream: Option<()>, // Placeholder for MediaStream
    pub remote_streams: Vec<()>,  // Placeholder for MediaStreams
    pub audio_enabled: bool,
    pub video_enabled: bool,
    pub screen_share: bool,
}

impl MediaState {
    pub fn new() -> Self {
        Self::default()
    }
}
