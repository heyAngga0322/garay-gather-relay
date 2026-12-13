use thiserror::Error;

#[derive(Debug, Error)]
pub enum SignalingError {
    #[error("Invalid message format: {0}")]
    InvalidFormat(String),

    #[error("Missing required field: {0}")]
    MissingField(String),

    #[error("Message too large: {0} bytes (max {1})")]
    MessageTooLarge(usize, usize),

    #[error("Invalid room ID: {0}")]
    InvalidRoomId(String),

    #[error("Invalid peer ID: {0}")]
    InvalidPeerId(String),

    #[error("Invalid SDP: {0}")]
    InvalidSdp(String),

    #[error("Invalid ICE candidate: {0}")]
    InvalidIceCandidate(String),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

// Re-export all shared types for backward compatibility
pub use crate::shared::types::{
    CandidateMessage, ChatMessage, MAX_CHAT_HISTORY, MAX_CHAT_MESSAGE_LENGTH,
    MAX_DISPLAY_NAME_LENGTH, MAX_ROOM_ID_LENGTH, MAX_SIGNALING_STATE_BYTES,
    MAX_WS_MESSAGE_SIZE, ParticipantState, RoomQuery, SignalMessage,
    validate_chat_message, validate_display_name, validate_message_size,
    validate_room_id, validate_signal_state,
};

#[cfg(test)]
mod tests {
    use super::{CandidateMessage, SignalMessage, validate_room_id};

    #[test]
    fn parses_webrtc_signals() {
        // Use camelCase as expected by #[serde(rename_all = "camelCase")]
        let raw = r#"{"type":"offer","room":"demo-room","peerId":"peer-1","sdp":"v=0"}"#;
        let value: SignalMessage = serde_json::from_str(raw).unwrap();
        assert_eq!(value.kind, "offer");
        assert_eq!(value.room, "demo-room");
        assert_eq!(value.peer_id, "peer-1");
        assert_eq!(value.sdp, "v=0");
    }

    #[test]
    fn room_ids_follow_the_allowed_rules() {
        assert!(validate_room_id("demo-room").is_ok());
        assert!(validate_room_id("room_7").is_ok());
        assert!(validate_room_id("Alpha-42").is_ok());

        assert!(validate_room_id("").is_err());
        assert!(validate_room_id("demo room").is_err());
        assert!(validate_room_id("bad/room").is_err());
        assert!(validate_room_id("x".repeat(65).as_str()).is_err());
    }

    #[test]
    fn ice_candidate_metadata_uses_browser_field_names() {
        let candidate = CandidateMessage {
            candidate: "candidate:example".to_owned(),
            sdp_mid: Some("0".to_owned()),
            sdp_mline_index: Some(0),
        };

        let serialized = serde_json::to_value(&candidate).unwrap();
        assert_eq!(serialized["sdpMid"], "0");
        assert_eq!(serialized["sdpMLineIndex"], 0);
        assert!(serialized.get("sdp_mid").is_none());
        assert!(serialized.get("sdp_mline_index").is_none());
    }
}