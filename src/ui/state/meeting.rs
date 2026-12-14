//! Meeting State

use crate::shared::types::{ChatMessage, ParticipantState, SignalMessage};
use dioxus::prelude::*;

#[derive(Clone, Default)]
pub struct MeetingState {
    pub room_id: Signal<String>,
    pub peer_id: Signal<String>,
    pub role: Signal<String>,
    pub participants: Signal<Vec<ParticipantState>>,
    pub chat_messages: Signal<Vec<ChatMessage>>,
    pub layout: Signal<String>, // "grid" or "speaker"
    pub pinned_peer: Signal<Option<String>>,
    pub pending_signal: Signal<Option<SignalMessage>>,
    pub local_stream: Signal<Option<web_sys::MediaStream>>,
    pub remote_streams: Signal<std::collections::HashMap<String, web_sys::MediaStream>>,
    pub is_muted: Signal<bool>,
    pub camera_on: Signal<bool>,
    pub screen_sharing: Signal<bool>,
}

impl MeetingState {
    pub fn new(room_id: String) -> Self {
        Self {
            room_id: Signal::new(room_id),
            peer_id: Signal::new(String::new()),
            role: Signal::new(String::new()),
            participants: Signal::new(Vec::new()),
            chat_messages: Signal::new(Vec::new()),
            layout: Signal::new("grid".to_string()),
            pinned_peer: Signal::new(None),
            pending_signal: Signal::new(None),
            local_stream: Signal::new(None),
            remote_streams: Signal::new(std::collections::HashMap::new()),
            is_muted: Signal::new(false),
            camera_on: Signal::new(true),
            screen_sharing: Signal::new(false),
        }
    }
}
