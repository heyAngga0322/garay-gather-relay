use serde::{Deserialize, Serialize};

/// Shared types used by both the server and the Dioxus WASM client
/// This eliminates type duplication between Rust and TypeScript

pub const MAX_ROOM_ID_LENGTH: usize = 64;
pub const MAX_WS_MESSAGE_SIZE: usize = 64 * 1024;
pub const MAX_CHAT_MESSAGE_LENGTH: usize = 1000;
pub const MAX_CHAT_HISTORY: usize = 100;
pub const MAX_DISPLAY_NAME_LENGTH: usize = 64;
pub const MAX_SIGNALING_STATE_BYTES: usize = 4 * 1024;

#[derive(Debug, Serialize, Deserialize, Clone, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ParticipantState {
    #[serde(default)]
    pub peer_id: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub camera_on: bool,
    #[serde(default)]
    pub screen_share: bool,
    #[serde(default)]
    pub admitted: bool,
    #[serde(default)]
    pub connected: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct SignalMessage {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub room: String,
    #[serde(default)]
    pub peer_id: String,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub to: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub camera_on: bool,
    #[serde(default)]
    pub screen_share: bool,
    #[serde(default)]
    pub sdp: String,
    #[serde(default)]
    pub candidate: Option<CandidateMessage>,
    #[serde(default)]
    pub participants: Vec<ParticipantState>,
    // Chat fields
    #[serde(default)]
    pub chat_message: String,
    #[serde(default)]
    pub chat_timestamp: u64,
    #[serde(default)]
    pub chat_sender: String,
    #[serde(default)]
    pub chat_sender_role: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct CandidateMessage {
    #[serde(default)]
    pub candidate: String,
    #[serde(default, rename = "sdpMid", alias = "sdp_mid")]
    pub sdp_mid: Option<String>,
    #[serde(default, rename = "sdpMLineIndex", alias = "sdp_mline_index")]
    pub sdp_mline_index: Option<u16>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: String,
    pub sender_id: String,
    pub sender_name: String,
    pub sender_role: String,
    pub content: String,
    pub timestamp: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomQuery {
    pub room: Option<String>,
    pub ticket: Option<String>,
    pub display_name: Option<String>,
}

pub fn validate_room_id(room_id: &str) -> Result<(), String> {
    let trimmed = room_id.trim();
    if trimmed.is_empty() {
        return Err("Room ID cannot be empty.".to_owned());
    }
    if room_id != trimmed {
        return Err("Room ID cannot include leading or trailing whitespace.".to_owned());
    }
    if room_id.len() > MAX_ROOM_ID_LENGTH {
        return Err(format!(
            "Room ID must be {} characters or fewer.",
            MAX_ROOM_ID_LENGTH
        ));
    }
    if room_id
        .chars()
        .any(|ch| !ch.is_ascii_alphanumeric() && !matches!(ch, '-' | '_'))
    {
        return Err("Room ID may only contain letters, numbers, '-' and '_'".to_owned());
    }
    Ok(())
}

pub fn validate_display_name(display_name: &str) -> Result<(), String> {
    let trimmed = display_name.trim();
    if trimmed.is_empty() {
        return Err("Display name cannot be empty.".to_owned());
    }
    if trimmed.len() > MAX_DISPLAY_NAME_LENGTH {
        return Err(format!(
            "Display name must be {} characters or fewer.",
            MAX_DISPLAY_NAME_LENGTH
        ));
    }
    Ok(())
}

pub fn validate_chat_message(message: &str) -> Result<(), String> {
    let trimmed = message.trim();
    if trimmed.is_empty() {
        return Err("Chat message cannot be empty.".to_owned());
    }
    if trimmed.len() > MAX_CHAT_MESSAGE_LENGTH {
        return Err(format!(
            "Chat message must be {} characters or fewer.",
            MAX_CHAT_MESSAGE_LENGTH
        ));
    }
    Ok(())
}

pub fn validate_signal_state(value: &str) -> Result<(), String> {
    let size = value.len();
    if size > MAX_SIGNALING_STATE_BYTES {
        return Err(format!(
            "Signal state exceeds the limit of {} bytes.",
            MAX_SIGNALING_STATE_BYTES
        ));
    }
    Ok(())
}

pub fn validate_message_size(message: &str) -> Result<(), String> {
    let size = message.len();
    if size > MAX_WS_MESSAGE_SIZE {
        return Err(format!(
            "WebSocket message size {} exceeds the limit of {} bytes.",
            size, MAX_WS_MESSAGE_SIZE
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{CandidateMessage, SignalMessage, validate_display_name, validate_room_id};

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

    #[test]
    fn display_name_validation_works() {
        assert!(validate_display_name("Alina").is_ok());
        assert!(validate_display_name("   ").is_err());
        assert!(validate_display_name("x".repeat(65).as_str()).is_err());
    }
}
