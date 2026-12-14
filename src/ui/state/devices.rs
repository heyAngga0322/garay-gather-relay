//! Devices State

use crate::ui::hooks::use_media_devices::MediaDevice;
use dioxus::prelude::*;

#[derive(Clone, Default)]
pub struct DevicesState {
    pub audio_inputs: Signal<Vec<MediaDevice>>,
    pub video_inputs: Signal<Vec<MediaDevice>>,
    pub audio_outputs: Signal<Vec<MediaDevice>>,
    pub selected_audio_input: Signal<String>,
    pub selected_video_input: Signal<String>,
    pub selected_audio_output: Signal<String>,
    pub current_stream: Signal<Option<web_sys::MediaStream>>,
    pub error: Signal<Option<String>>,
}

impl DevicesState {
    pub fn new() -> Self {
        Self {
            audio_inputs: Signal::new(Vec::new()),
            video_inputs: Signal::new(Vec::new()),
            audio_outputs: Signal::new(Vec::new()),
            selected_audio_input: Signal::new(String::new()),
            selected_video_input: Signal::new(String::new()),
            selected_audio_output: Signal::new(String::new()),
            current_stream: Signal::new(None),
            error: Signal::new(None),
        }
    }
}
