//! Signaling State

use crate::shared::types::*;
use dioxus::prelude::*;

#[derive(Clone, Default)]
pub struct SignalingState {
    pub peer_id: Signal<String>,
    pub room_id: Signal<String>,
    pub role: Signal<String>,
    pub participants: Signal<Vec<ParticipantState>>,
}

impl SignalingState {
    pub fn new() -> Self {
        Self {
            peer_id: Signal::new(String::new()),
            room_id: Signal::new(String::new()),
            role: Signal::new(String::new()),
            participants: Signal::new(Vec::new()),
        }
    }
}
