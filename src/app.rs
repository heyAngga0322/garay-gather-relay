#[cfg(feature = "native")]
use std::{
    collections::{HashMap, VecDeque},
    fmt,
    sync::Arc,
    time::{Duration, Instant},
};

#[cfg(feature = "native")]
use axum::extract::ws::{Message, WebSocket};
#[cfg(feature = "native")]
use axum::{
    Json, Router,
    extract::{Path, Query, Request, State, WebSocketUpgrade},
    http::StatusCode,
    middleware::{self, Next},
    response::IntoResponse,
    routing::{get, post},
};
#[cfg(feature = "native")]
use axum::{http::HeaderValue, response::Response};
#[cfg(feature = "native")]
use futures_util::{SinkExt, StreamExt};
#[cfg(feature = "native")]
use metrics_exporter_prometheus::PrometheusHandle;
#[cfg(feature = "native")]
use serde::{Deserialize, Serialize};
#[cfg(feature = "native")]
use serde_json::json;
#[cfg(feature = "native")]
use tokio::sync::{Mutex, mpsc};
#[cfg(feature = "native")]
use tower::ServiceBuilder;
#[cfg(feature = "native")]
use tower_http::services::{ServeDir, ServeFile};
#[cfg(feature = "native")]
use tower_http::trace::TraceLayer;

#[cfg(feature = "native")]
use crate::config::{ApiKeyConfig, ServerConfig};
#[cfg(feature = "native")]
use crate::error_logging::*;
#[cfg(feature = "native")]
use crate::metrics::MetricsRecorder;
#[cfg(feature = "native")]
use crate::signaling::{
    ChatMessage, MAX_CHAT_HISTORY, MAX_WS_MESSAGE_SIZE, RoomQuery, SignalMessage,
    validate_chat_message, validate_room_id,
};
#[cfg(feature = "native")]
use governor::{
    Quota, RateLimiter as GovRateLimiter, clock::DefaultClock, middleware::NoOpMiddleware,
    state::direct::NotKeyed,
};
#[cfg(feature = "native")]
use metrics_exporter_prometheus::PrometheusBuilder;
#[cfg(feature = "native")]
use rand::RngCore;
#[cfg(feature = "native")]
use std::num::NonZeroU32;

pub const MAX_PEERS_PER_ROOM: usize = 4;
pub const MAX_DISPLAY_NAME_LENGTH: usize = 64;
pub const MAX_SIGNALING_STATE_BYTES: usize = 4 * 1024;
pub const MAX_OUTBOUND_QUEUE_MESSAGES: usize = 32;
pub const MAX_SIGNALING_MESSAGES_PER_SECOND: usize = 10;

// Rate limiting configuration
pub const REST_API_QUOTA: u32 = 30; // requests per second per IP
pub const WS_MESSAGES_QUOTA: u32 = 50; // messages per second per peer

// DoS protection limits
pub const MAX_ROOMS: usize = 1000;
pub const MAX_MEETINGS: usize = 1000;
pub const MAX_PEERS_TOTAL: usize = 10000;
pub const EMPTY_ROOM_TTL_SECS: u64 = 5 * 60; // 5 minutes
pub const INACTIVE_MEETING_TTL_SECS: u64 = 60 * 60; // 1 hour
pub const CLEANUP_INTERVAL_SECS: u64 = 5 * 60; // 5 minutes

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

#[derive(Clone)]
pub struct AppState {
    rooms: Arc<Mutex<HashMap<String, Vec<Peer>>>>,
    meetings: Arc<Mutex<HashMap<String, MeetingState>>>,
    webrtc: Arc<crate::webrtc::WebRtcAgent>,
    allowed_origins: Arc<Vec<String>>,
    max_peers_per_room: usize,
    metrics_handle: PrometheusHandle,
    turn_config: Arc<Option<serde_json::Value>>,
    cleanup_handle: Arc<tokio::sync::Mutex<Option<tokio::task::JoinHandle<()>>>>,
    /// API keys for REST endpoint authentication (key -> config with permissions, expiration, room scope)
    api_keys: Arc<std::collections::HashMap<String, ApiKeyConfig>>,
    /// Rate limiter for REST API (global)
    rest_rate_limiter:
        Arc<GovRateLimiter<NotKeyed, governor::state::InMemoryState, DefaultClock, NoOpMiddleware>>,
    /// Per-peer WebSocket message rate limiter state
    ws_rate_limiters: Arc<Mutex<HashMap<String, VecDeque<Instant>>>>,
    /// Server configuration (for TURN credentials generation)
    config: Arc<Option<ServerConfig>>,
    /// Shutdown signal for graceful connection draining
    shutdown_tx: Arc<tokio::sync::watch::Sender<bool>>,
    /// Active WebSocket connections for connection draining
    ws_connections: Arc<Mutex<HashMap<String, mpsc::Sender<String>>>>,
}

#[derive(Clone, Debug)]
pub struct MeetingTicket {
    pub room_id: String,
    pub role: String,
    pub nonce: String,
    pub display_name: String,
    pub expires_at_ms: u128,
    pub consumed: bool,
}

#[derive(Clone, Debug)]
pub struct MeetingState {
    pub room_id: String,
    pub owner_name: String,
    pub host_ticket: String,
    pub host_ticket_expires_at: u128,
    pub guest_tickets: HashMap<String, MeetingTicket>,
    pub members: Vec<String>,
    pub participants: HashMap<String, crate::signaling::ParticipantState>,
    pub lock: bool,
    pub lobby: bool,
    pub chat_history: VecDeque<ChatMessage>,
    pub last_activity_ms: u128,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateMeetingRequest {
    pub display_name: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateMeetingResponse {
    pub room_id: String,
    pub invite_url: String,
    pub host_ticket: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GuestTicketRequest {
    pub display_name: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GuestTicketResponse {
    pub room_id: String,
    pub ticket: String,
    pub invite_url: String,
}

impl AppState {
    pub fn new() -> Self {
        Self::with_metrics(Self::test_metrics_handle())
    }

    pub fn with_room_capacity(max_peers_per_room: usize) -> Self {
        Self::with_metrics_and_capacity(Self::test_metrics_handle(), max_peers_per_room)
    }

    fn with_metrics(metrics_handle: PrometheusHandle) -> Self {
        Self::with_policy(MAX_PEERS_PER_ROOM, Vec::new(), metrics_handle, None)
    }

    fn with_metrics_and_capacity(
        metrics_handle: PrometheusHandle,
        max_peers_per_room: usize,
    ) -> Self {
        Self::with_policy(max_peers_per_room, Vec::new(), metrics_handle, None)
    }

    fn test_metrics_handle() -> PrometheusHandle {
        PrometheusBuilder::new().build_recorder().handle()
    }

    pub fn with_policy(
        max_peers_per_room: usize,
        allowed_origins: Vec<String>,
        metrics_handle: PrometheusHandle,
        turn_config: Option<serde_json::Value>,
    ) -> Self {
        Self::with_policy_and_keys(
            max_peers_per_room,
            allowed_origins,
            metrics_handle,
            turn_config,
            std::collections::HashMap::new(),
            None,
        )
    }

    fn with_policy_and_keys(
        max_peers_per_room: usize,
        allowed_origins: Vec<String>,
        metrics_handle: PrometheusHandle,
        turn_config: Option<serde_json::Value>,
        api_keys: std::collections::HashMap<String, ApiKeyConfig>,
        config: Option<ServerConfig>,
    ) -> Self {
        let rest_quota = Quota::per_second(
            NonZeroU32::new(REST_API_QUOTA).expect("REST_API_QUOTA must be non-zero"),
        )
        .allow_burst(
            NonZeroU32::new(REST_API_QUOTA * 2).expect("REST_API_QUOTA * 2 must be non-zero"),
        );
        let (shutdown_tx, _) = tokio::sync::watch::channel(false);

        Self {
            rooms: Arc::new(Mutex::new(HashMap::new())),
            meetings: Arc::new(Mutex::new(HashMap::new())),
            webrtc: Arc::new(crate::webrtc::WebRtcAgent::new()),
            allowed_origins: Arc::new(allowed_origins),
            max_peers_per_room: max_peers_per_room.max(1),
            metrics_handle,
            turn_config: Arc::new(turn_config),
            cleanup_handle: Arc::new(tokio::sync::Mutex::new(None)),
            api_keys: Arc::new(api_keys),
            rest_rate_limiter: Arc::new(GovRateLimiter::direct(rest_quota)),
            ws_rate_limiters: Arc::new(Mutex::new(HashMap::new())),
            config: Arc::new(config),
            shutdown_tx: Arc::new(shutdown_tx),
            ws_connections: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Trigger graceful shutdown: notify all connections and wait for them to close
    pub async fn shutdown(&self, timeout: Duration) {
        tracing::info!("Initiating graceful shutdown");

        // Signal shutdown to all connections
        let _ = self.shutdown_tx.send(true);

        // Wait for WebSocket connections to drain
        let start = Instant::now();
        loop {
            let count = self.ws_connections.lock().await.len();
            if count == 0 {
                tracing::info!("All WebSocket connections closed");
                break;
            }
            if start.elapsed() >= timeout {
                tracing::warn!(remaining = count, "Shutdown timeout reached, forcing close");
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }

        // Stop cleanup task
        if let Some(handle) = self.cleanup_handle.lock().await.take() {
            handle.abort();
        }

        // Clean up WebRTC agent
        self.webrtc.shutdown().await;

        tracing::info!("Graceful shutdown complete");
    }

    pub async fn create_meeting(
        &self,
        display_name: &str,
    ) -> Result<CreateMeetingResponse, String> {
        let trimmed = display_name.trim();
        validate_display_name(trimmed)?;

        // Enforce global limits
        let meetings_count = self.meetings.lock().await.len();
        if meetings_count >= MAX_MEETINGS {
            return Err(format!(
                "Server at maximum meeting capacity ({})",
                MAX_MEETINGS
            ));
        }

        let rooms_count = self.rooms.lock().await.len();
        if rooms_count >= MAX_ROOMS {
            return Err(format!("Server at maximum room capacity ({})", MAX_ROOMS));
        }

        let room_id = self.next_room_id().await?;
        let host_ticket = self.make_ticket(&room_id, "host").await?;
        let mut rooms = self.rooms.lock().await;
        rooms.entry(room_id.clone()).or_default();
        drop(rooms);

        // Host ticket expires in 24 hours (configurable via constant)
        const HOST_TICKET_TTL_MS: u128 = 24 * 60 * 60 * 1000;
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let host_ticket_expires_at = now_ms + HOST_TICKET_TTL_MS;

        let mut meetings = self.meetings.lock().await;
        meetings.insert(
            room_id.clone(),
            MeetingState {
                room_id: room_id.clone(),
                owner_name: trimmed.to_owned(),
                host_ticket: host_ticket.clone(),
                host_ticket_expires_at,
                guest_tickets: HashMap::new(),
                members: vec![trimmed.to_owned()],
                participants: HashMap::new(),
                lock: false,
                lobby: false,
                chat_history: VecDeque::new(),
                last_activity_ms: now_ms,
            },
        );

        Ok(CreateMeetingResponse {
            room_id: room_id.clone(),
            invite_url: format!("http://127.0.0.1:3000/?room={room_id}&ticket={host_ticket}"),
            host_ticket,
        })
    }

    pub async fn request_guest_ticket(
        &self,
        room_id: &str,
        display_name: &str,
    ) -> Result<GuestTicketResponse, String> {
        let trimmed = display_name.trim();
        validate_display_name(trimmed)?;
        validate_room_id(room_id)?;

        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();

        let mut meetings = self.meetings.lock().await;
        let meeting = meetings
            .get_mut(room_id)
            .ok_or_else(|| format!("Unknown meeting: {room_id}"))?;
        if meeting.lock {
            return Err(format!("Meeting {room_id} is locked."));
        }

        // Update last activity
        meeting.last_activity_ms = now_ms;

        let ticket = self.make_ticket(room_id, "guest").await?;
        let expires_at_ms = now_ms + 3_600_000;

        meeting.guest_tickets.insert(
            ticket.clone(),
            MeetingTicket {
                room_id: room_id.to_owned(),
                role: "guest".to_owned(),
                nonce: ticket.split(':').next_back().unwrap_or_default().to_owned(),
                display_name: trimmed.to_owned(),
                expires_at_ms,
                consumed: false,
            },
        );

        Ok(GuestTicketResponse {
            room_id: room_id.to_owned(),
            ticket: ticket.clone(),
            invite_url: format!("http://127.0.0.1:3000/?room={room_id}&ticket={ticket}"),
        })
    }

    pub async fn consume_ticket(&self, room_id: &str, ticket: &str) -> Result<String, String> {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();

        let mut meetings = self.meetings.lock().await;
        let meeting = meetings
            .get_mut(room_id)
            .ok_or_else(|| format!("Unknown meeting: {room_id}"))?;

        if ticket == meeting.host_ticket {
            if meeting.host_ticket_expires_at <= now_ms {
                return Err(format!("Host ticket for room {room_id} has expired."));
            }
            return Ok("host".to_string());
        }

        // Remove guest ticket from HashMap (consumes it) instead of just marking consumed
        let guest_ticket = meeting
            .guest_tickets
            .remove(ticket)
            .ok_or_else(|| format!("Unknown or invalid join ticket for room {room_id}"))?;

        if guest_ticket.expires_at_ms <= now_ms {
            return Err(format!("Join ticket for room {room_id} has expired."));
        }

        Ok(guest_ticket.role.clone())
    }

    pub async fn validate_ticket(&self, room_id: &str, ticket: &str) -> bool {
        self.consume_ticket(room_id, ticket).await.is_ok()
    }

    pub async fn resolve_ticket_access(
        &self,
        room_id: &str,
        ticket: &str,
        display_name: Option<&str>,
    ) -> Result<TicketAccess, String> {
        resolve_ticket_access(self, room_id, ticket, display_name).await
    }

    pub async fn register_participant(
        &self,
        room_id: &str,
        peer_id: &str,
        access: &TicketAccess,
    ) -> Result<crate::signaling::ParticipantState, String> {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();

        let mut meetings = self.meetings.lock().await;
        let meeting = meetings
            .get_mut(room_id)
            .ok_or_else(|| format!("Unknown meeting: {room_id}"))?;

        // Update last activity
        meeting.last_activity_ms = now_ms;

        validate_display_name(&access.display_name)?;

        let admitted = access.role == "host" || !meeting.lobby;
        let participant = meeting
            .participants
            .entry(peer_id.to_owned())
            .or_insert_with(|| crate::signaling::ParticipantState {
                peer_id: peer_id.to_owned(),
                display_name: access.display_name.clone(),
                role: access.role.clone(),
                muted: false,
                camera_on: true,
                screen_share: false,
                admitted,
                connected: true,
            });

        participant.peer_id = peer_id.to_owned();
        participant.display_name = access.display_name.clone();
        participant.role = access.role.clone();
        participant.admitted = admitted;
        participant.connected = true;

        if admitted
            && !meeting
                .members
                .iter()
                .any(|name| name == &participant.display_name)
        {
            meeting.members.push(participant.display_name.clone());
        }

        Ok(participant.clone())
    }

    pub async fn snapshot_roster(&self, room_id: &str) -> Vec<crate::signaling::ParticipantState> {
        let meetings = self.meetings.lock().await;
        let Some(meeting) = meetings.get(room_id) else {
            return Vec::new();
        };
        meeting
            .participants
            .values()
            .filter(|participant| participant.connected)
            .cloned()
            .collect()
    }

    pub async fn broadcast_roster_snapshot(&self, room_id: &str) {
        let snapshot = self.snapshot_roster(room_id).await;
        let payload = serde_json::to_string(&SignalMessage {
            kind: "roster".to_string(),
            room: room_id.to_owned(),
            peer_id: String::new(),
            from: String::new(),
            to: String::new(),
            display_name: String::new(),
            role: String::new(),
            muted: false,
            camera_on: false,
            screen_share: false,
            sdp: String::new(),
            candidate: None,
            participants: snapshot,
            chat_message: String::new(),
            chat_timestamp: 0,
            chat_sender: String::new(),
            chat_sender_role: String::new(),
        })
        .unwrap_or_default();

        let peers = {
            let rooms = self.rooms.lock().await;
            rooms
                .get(room_id)
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .collect::<Vec<_>>()
        };

        for peer in peers {
            if peer.tx.try_send(payload.clone()).is_err() {
                log_ws_slow_client(&peer.id, room_id, "roster");
            }
        }
    }

    pub async fn set_meeting_lobby(
        &self,
        room_id: &str,
        host_ticket: &str,
        enabled: bool,
    ) -> Result<(), String> {
        let mut meetings = self.meetings.lock().await;
        let meeting = meetings
            .get_mut(room_id)
            .ok_or_else(|| format!("Unknown meeting: {room_id}"))?;
        if host_ticket != meeting.host_ticket {
            return Err("Only the meeting host can change the lobby state.".to_owned());
        }

        meeting.lobby = enabled;
        for participant in meeting.participants.values_mut() {
            if participant.role == "guest" {
                participant.admitted = !enabled;
                participant.connected = participant.admitted;
            }
        }
        Ok(())
    }

    pub async fn admit_guest(
        &self,
        room_id: &str,
        host_ticket: &str,
        peer_id: &str,
    ) -> Result<(), String> {
        let mut meetings = self.meetings.lock().await;
        let meeting = meetings
            .get_mut(room_id)
            .ok_or_else(|| format!("Unknown meeting: {room_id}"))?;
        if host_ticket != meeting.host_ticket {
            return Err("Only the host can admit guests.".to_owned());
        }
        let participant = meeting
            .participants
            .get_mut(peer_id)
            .ok_or_else(|| format!("Participant {peer_id} is not in the meeting."))?;
        participant.admitted = true;
        participant.connected = true;
        Ok(())
    }

    pub async fn remove_participant(
        &self,
        room_id: &str,
        actor_ticket: &str,
        peer_id: &str,
    ) -> Result<(), String> {
        let mut meetings = self.meetings.lock().await;
        let meeting = meetings
            .get_mut(room_id)
            .ok_or_else(|| format!("Unknown meeting: {room_id}"))?;
        let actor_allowed =
            actor_ticket == meeting.host_ticket || meeting.participants.contains_key(actor_ticket);
        if !actor_allowed {
            return Err("Only the host or the participant can remove a member.".to_owned());
        }
        meeting.participants.remove(peer_id);
        Ok(())
    }

    pub async fn mute_participant(
        &self,
        room_id: &str,
        host_ticket: &str,
        peer_id: &str,
        muted: bool,
    ) -> Result<(), String> {
        let mut meetings = self.meetings.lock().await;
        let meeting = meetings
            .get_mut(room_id)
            .ok_or_else(|| format!("Unknown meeting: {room_id}"))?;
        if host_ticket != meeting.host_ticket {
            return Err("Only the host can mute participants.".to_owned());
        }
        let participant = meeting
            .participants
            .get_mut(peer_id)
            .ok_or_else(|| format!("Participant {peer_id} is not in the meeting."))?;
        participant.muted = muted;
        Ok(())
    }

    async fn next_room_id(&self) -> Result<String, String> {
        const CHARSET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut bytes = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut bytes);
        let mut room = String::with_capacity(12);
        for value in bytes {
            let idx = (value as usize) % CHARSET.len();
            room.push(CHARSET[idx] as char);
        }
        Ok(room)
    }

    async fn make_ticket(&self, room_id: &str, role: &str) -> Result<String, String> {
        let mut bytes = [0u8; 18];
        rand::thread_rng().fill_bytes(&mut bytes);
        let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
        let mut nonce = String::with_capacity(18);
        for value in bytes {
            let idx = (value as usize) % alphabet.len();
            nonce.push(alphabet[idx] as char);
        }
        Ok(format!("{role}:{room_id}:{nonce}"))
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug)]
pub struct Peer {
    id: String,
    tx: mpsc::Sender<String>,
}

#[derive(Debug, Clone)]
pub enum RoomAdmissionError {
    InvalidRoomId(String),
    RoomFull { room: String, limit: usize },
}

impl fmt::Display for RoomAdmissionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RoomAdmissionError::InvalidRoomId(msg) => write!(f, "Invalid room ID: {}", msg),
            RoomAdmissionError::RoomFull { room, limit } => {
                write!(f, "Room {} is at capacity (limit: {})", room, limit)
            }
        }
    }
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

pub async fn try_register_peer(
    state: &AppState,
    room_id: &str,
    peer_id: &str,
    tx: mpsc::Sender<String>,
) -> Result<(), RoomAdmissionError> {
    validate_room_id(room_id).map_err(RoomAdmissionError::InvalidRoomId)?;

    // Check global peer limit
    let total_peers: usize = {
        let rooms = state.rooms.lock().await;
        rooms.values().map(|v| v.len()).sum()
    };
    if total_peers >= MAX_PEERS_TOTAL {
        return Err(RoomAdmissionError::RoomFull {
            room: room_id.to_string(),
            limit: MAX_PEERS_TOTAL,
        });
    }

    let mut rooms = state.rooms.lock().await;
    let room_members = rooms.entry(room_id.to_string()).or_default();
    if room_members.len() >= state.max_peers_per_room {
        return Err(RoomAdmissionError::RoomFull {
            room: room_id.to_string(),
            limit: state.max_peers_per_room,
        });
    }

    room_members.push(Peer {
        id: peer_id.to_string(),
        tx,
    });
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TicketAccess {
    pub room_id: String,
    pub role: String,
    pub display_name: String,
}

pub async fn resolve_ticket_access(
    state: &AppState,
    room_id: &str,
    ticket: &str,
    display_name: Option<&str>,
) -> Result<TicketAccess, String> {
    let trimmed_room = room_id.trim();
    validate_room_id(trimmed_room)?;
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();

    let mut meetings = state.meetings.lock().await;
    let meeting = meetings
        .get_mut(trimmed_room)
        .ok_or_else(|| format!("Unknown meeting: {trimmed_room}"))?;

    if ticket == meeting.host_ticket {
        if meeting.host_ticket_expires_at <= now_ms {
            return Err(format!("Host ticket for room {trimmed_room} has expired."));
        }
        return Ok(TicketAccess {
            room_id: trimmed_room.to_owned(),
            role: "host".to_owned(),
            display_name: meeting.owner_name.clone(),
        });
    }

    // Remove guest ticket from HashMap (consumes it) instead of just marking consumed
    let guest_ticket = meeting
        .guest_tickets
        .remove(ticket)
        .ok_or_else(|| format!("Unknown or invalid join ticket for room {trimmed_room}"))?;

    if guest_ticket.expires_at_ms <= now_ms {
        return Err(format!("Join ticket for room {trimmed_room} has expired."));
    }
    if meeting.lobby {
        return Err("This meeting is in the lobby. A host must admit the guest first.".to_owned());
    }

    let resolved_name = display_name
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(guest_ticket.display_name.trim());
    if resolved_name.is_empty() {
        return Err("Display name cannot be empty.".to_owned());
    }

    Ok(TicketAccess {
        room_id: trimmed_room.to_owned(),
        role: guest_ticket.role.clone(),
        display_name: resolved_name.to_owned(),
    })
}

pub fn origin_is_allowed<S>(origin: &str, allowed_origins: &[S]) -> bool
where
    S: AsRef<str>,
{
    let normalized_origin = origin.trim();
    if normalized_origin.is_empty() {
        return false;
    }
    allowed_origins.iter().any(|candidate| {
        candidate
            .as_ref()
            .trim()
            .trim_end_matches('/')
            .eq_ignore_ascii_case(normalized_origin.trim_end_matches('/'))
    })
}

/// Background cleanup task to prevent unbounded HashMap growth
async fn cleanup_task(state: AppState) {
    let mut interval =
        tokio::time::interval(tokio::time::Duration::from_secs(CLEANUP_INTERVAL_SECS));
    loop {
        interval.tick().await;
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();

        // Clean up empty rooms
        let mut rooms_removed = 0;
        {
            let mut rooms = state.rooms.lock().await;
            let mut meetings = state.meetings.lock().await;

            // Find empty rooms older than TTL
            let empty_rooms: Vec<String> = rooms
                .iter()
                .filter_map(|(room_id, peers)| {
                    if peers.is_empty()
                        && let Some(meeting) = meetings.get(room_id)
                    {
                        let inactive_ms = now_ms.saturating_sub(meeting.last_activity_ms);
                        if inactive_ms > (EMPTY_ROOM_TTL_SECS as u128 * 1000) {
                            return Some(room_id.clone());
                        }
                    }
                    None
                })
                .collect();

            for room_id in empty_rooms {
                rooms.remove(&room_id);
                meetings.remove(&room_id);
                rooms_removed += 1;
            }

            // Clean up inactive meetings (no activity for TTL)
            let inactive_meetings: Vec<String> = meetings
                .iter()
                .filter_map(|(room_id, meeting)| {
                    let inactive_ms = now_ms.saturating_sub(meeting.last_activity_ms);
                    if inactive_ms > (INACTIVE_MEETING_TTL_SECS as u128 * 1000) {
                        Some(room_id.clone())
                    } else {
                        None
                    }
                })
                .collect();

            for room_id in inactive_meetings {
                rooms.remove(&room_id);
                meetings.remove(&room_id);
                rooms_removed += 1;
            }

            // Clean up expired guest tickets
            for meeting in meetings.values_mut() {
                let expired_tickets: Vec<String> = meeting
                    .guest_tickets
                    .iter()
                    .filter(|(_, ticket)| ticket.expires_at_ms <= now_ms)
                    .map(|(k, _)| k.clone())
                    .collect();
                for ticket in expired_tickets {
                    meeting.guest_tickets.remove(&ticket);
                }
            }
        }

        // Clean up WebRTC agent state for disconnected peers
        state.webrtc.cleanup_stale_peers().await;

        // Clean up old chat messages based on TTL
        let chat_ttl_ms = state
            .config
            .as_ref()
            .as_ref()
            .map(|c| c.chat_ttl_hours * 3600 * 1000)
            .unwrap_or(24 * 3600 * 1000) as u128;
        let mut meetings = state.meetings.lock().await;
        for meeting in meetings.values_mut() {
            let cutoff = now_ms.saturating_sub(chat_ttl_ms);
            let original_len = meeting.chat_history.len();
            meeting
                .chat_history
                .retain(|msg| msg.timestamp >= cutoff as u64);
            if meeting.chat_history.len() < original_len {
                MetricsRecorder::chat_history_size(&meeting.room_id, meeting.chat_history.len());
            }
        }
        drop(meetings);

        if rooms_removed > 0 {
            MetricsRecorder::cleanup_rooms_removed(rooms_removed as u64);
            tracing::debug!(rooms_removed, "Cleanup task removed stale rooms/meetings");
        }
    }
}

/// Check if an API key has a specific permission and is not expired
fn check_permission(
    api_keys: &std::collections::HashMap<String, ApiKeyConfig>,
    key: &str,
    permission: &str,
    room_id: Option<&str>,
) -> bool {
    if let Some(key_config) = api_keys.get(key) {
        // Check expiration
        if let Some(expires_at) = key_config.expires_at_ms {
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            if now_ms >= expires_at {
                return false;
            }
        }
        // Check room scope (empty = all rooms allowed)
        if let Some(room) = room_id
            && !key_config.rooms.is_empty()
            && !key_config.rooms.contains(&room.to_string())
        {
            return false;
        }
        // Check permission
        key_config
            .permissions
            .iter()
            .any(|p| p == permission || p == "*")
    } else {
        false
    }
}

/// Middleware to check API key permissions for specific endpoints
async fn api_auth_middleware(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<impl IntoResponse, (StatusCode, Json<serde_json::Value>)> {
    // Only apply to API routes that need authentication
    let path = request.uri().path();
    let required_permission = if path.starts_with("/api/meeting") {
        if path.ends_with("/ticket") {
            "meeting:tickets"
        } else {
            "meeting:create"
        }
    } else if path == "/api/ice-config" {
        "ice:config"
    } else {
        // Not an authenticated route, pass through
        return Ok(next.run(request).await);
    };

    // If no API keys configured, allow (development mode)
    if state.api_keys.is_empty() {
        return Ok(next.run(request).await);
    }

    // Extract API key from Authorization header
    let auth_header = request
        .headers()
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .ok_or_else(|| {
            (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "error": "Missing Authorization header" })),
            )
        })?;

    if !auth_header.starts_with("Bearer ") {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Invalid Authorization header format, expected Bearer token" })),
        ));
    }

    let api_key = auth_header["Bearer ".len()..].trim();

    // Validate API key and permission
    // Extract room_id from path for room-scoped keys
    let room_id = if path.starts_with("/api/meeting/") {
        path.split('/').nth(3)
    } else {
        None
    };
    if !check_permission(&state.api_keys, api_key, required_permission, room_id) {
        return Err((
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "Insufficient permissions" })),
        ));
    }

    Ok(next.run(request).await)
}

/// REST API rate limiting middleware (global)
async fn rest_rate_limit_middleware(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, (StatusCode, Json<serde_json::Value>)> {
    // Check rate limit
    if state.rest_rate_limiter.check().is_err() {
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "Rate limit exceeded. Please slow down." })),
        ));
    }
    Ok(next.run(request).await)
}

/// Security headers middleware for defense-in-depth
async fn security_headers_middleware(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();

    // Content Security Policy - restrict resources to same origin
    headers.insert(
        "Content-Security-Policy",
        HeaderValue::from_static(
            "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; connect-src 'self' ws: wss:; frame-ancestors 'none'; base-uri 'self'; form-action 'self'",
        ),
    );

    // Prevent clickjacking
    headers.insert("X-Frame-Options", HeaderValue::from_static("DENY"));

    // Prevent MIME type sniffing
    headers.insert(
        "X-Content-Type-Options",
        HeaderValue::from_static("nosniff"),
    );

    // Referrer policy
    headers.insert(
        "Referrer-Policy",
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );

    // Permissions policy - restrict browser features
    headers.insert(
        "Permissions-Policy",
        HeaderValue::from_static(
            "camera=(self), microphone=(self), display-capture=(self), fullscreen=(self)",
        ),
    );

    // HSTS (only if using HTTPS in production)
    // headers.insert("Strict-Transport-Security", HeaderValue::from_static("max-age=31536000; includeSubDomains"));

    response
}

pub async fn create_app(
    metrics_handle: PrometheusHandle,
    max_peers_per_room: usize,
    turn_config: Option<serde_json::Value>,
    api_keys: std::collections::HashMap<String, ApiKeyConfig>,
) -> (Router, AppState) {
    // Initialize server start time for uptime tracking
    let _ = SERVER_START_TIME.set(std::time::Instant::now());

    let allowed_origins: Vec<String> = std::env::var("WEBRTC_ALLOWED_ORIGINS")
        .or_else(|_| std::env::var("ALLOWED_ORIGINS"))
        .map(|value| {
            value
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let app_env = std::env::var("APP_ENV").unwrap_or_else(|_| "development".to_owned());
    if app_env == "production" && allowed_origins.is_empty() {
        panic!("WEBRTC_ALLOWED_ORIGINS must be configured in production mode.");
    }

    // Load server configuration for TURN credentials generation
    let config = crate::config::ServerConfig::load().ok();

    let state = AppState::with_policy_and_keys(
        max_peers_per_room,
        allowed_origins.clone(),
        metrics_handle,
        turn_config,
        api_keys,
        config,
    );

    // Start background cleanup task
    let cleanup_state = state.clone();
    let cleanup_handle = tokio::spawn(async move {
        cleanup_task(cleanup_state).await;
    });
    *state.cleanup_handle.lock().await = Some(cleanup_handle);

    tracing::info!(capacity = max_peers_per_room, origins = ?allowed_origins, env = %app_env, "Server configured");

    // Static file serving for the Vue.js frontend (built to ../web)
    // In production, the web directory is copied into the container at /app/web
    // In development, it's at ../web relative to the binary
    let static_dir = std::env::var("GARAY_STATIC_DIR").unwrap_or_else(|_| "../web".to_string());
    let static_dir_clone = static_dir.clone();

    // Dioxus WASM app serving
    // Dioxus CLI outputs to target/dx/garay/release/web/ (or similar)
    let dioxus_static_dir = std::env::var("GARAY_DIOXUS_STATIC_DIR")
        .unwrap_or_else(|_| "target/dx/garay/release/web".to_string());

    let router = Router::new()
        // Dioxus WASM app routes (must come before fallback)
        .route("/", get(dioxus_index_handler))
        // Serve root-level static files (favicon.svg, etc.) from Dioxus output
        .route("/{*path}", get(dioxus_root_static_handler))
        // Serve Dioxus static assets (images, fonts, etc.)
        .nest_service(
            "/assets",
            ServeDir::new(format!("{}/assets", dioxus_static_dir))
                .append_index_html_on_directories(true),
        )
        // API routes (must come before static file serving to avoid conflicts)
        .route("/health", get(health))
        .route("/ready", get(readiness))
        .route("/live", get(liveness))
        .route("/metrics", get(prometheus_metrics))
        // Protected API routes with authentication and rate limiting middleware
        .route("/api/meeting", post(create_meeting_handler))
        .route(
            "/api/meeting/{room}/ticket",
            post(request_guest_ticket_handler),
        )
        .route("/api/ice-config", get(ice_config_handler))
        .route("/api/turn-credentials", get(turn_credentials_handler))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            rest_rate_limit_middleware,
        ))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            api_auth_middleware,
        ))
        // Public WebSocket endpoint (uses ticket-based auth)
        .route("/ws", get(websocket_handler))
        // Static file serving for the frontend
        .fallback_service(
            ServeDir::new(&static_dir)
                .not_found_service(ServeFile::new(format!("{static_dir_clone}/index.html"))),
        )
        .layer(
            ServiceBuilder::new()
                .layer(middleware::from_fn(security_headers_middleware))
                .layer(TraceLayer::new_for_http())
                .into_inner(),
        )
        .with_state(state.clone());

    (router, state)
}

/// Handler for serving the Dioxus WASM index.html
async fn dioxus_index_handler() -> impl IntoResponse {
    let dioxus_static_dir = std::env::var("GARAY_DIOXUS_STATIC_DIR")
        .unwrap_or_else(|_| "target/dx/garay/release/web".to_string());
    let index_path = std::path::Path::new(&dioxus_static_dir).join("index.html");

    match tokio::fs::read_to_string(&index_path).await {
        Ok(html) => (
            StatusCode::OK,
            [("Content-Type", "text/html; charset=utf-8")],
            html,
        )
            .into_response(),
        Err(_) => (
            StatusCode::NOT_FOUND,
            "Dioxus app not built. Run 'dx build --release' first.".to_string(),
        )
            .into_response(),
    }
}

/// Handler for serving favicon and other root-level static files from Dioxus output
async fn dioxus_root_static_handler(Path(path): Path<String>) -> impl IntoResponse {
    let dioxus_static_dir = std::env::var("GARAY_DIOXUS_STATIC_DIR")
        .unwrap_or_else(|_| "target/dx/garay/release/web".to_string());
    // Strip leading slash if present (Axum Path extractor for {*path} includes it)
    let clean_path = path.strip_prefix('/').unwrap_or(&path);
    let asset_path = std::path::Path::new(&dioxus_static_dir).join(clean_path);

    tracing::debug!(path = %clean_path, asset_path = ?asset_path, "Serving root static file");

    match tokio::fs::read(&asset_path).await {
        Ok(content) => {
            let content_type = mime_guess::from_path(&asset_path)
                .first_or_octet_stream()
                .to_string();
            (
                StatusCode::OK,
                [("Content-Type", content_type.as_str())],
                content,
            )
                .into_response()
        }
        Err(e) => {
            tracing::warn!(path = %clean_path, error = %e, "Failed to serve root static file");
            (StatusCode::NOT_FOUND, "Asset not found".to_string()).into_response()
        }
    }
}

async fn ice_config_handler(State(state): State<AppState>) -> impl IntoResponse {
    if let Some(config) = state.turn_config.as_ref() {
        (StatusCode::OK, Json(config.clone())).into_response()
    } else {
        (
            StatusCode::OK,
            Json(serde_json::json!({ "iceServers": [] })),
        )
            .into_response()
    }
}

async fn turn_credentials_handler(State(state): State<AppState>) -> impl IntoResponse {
    if let Some(config) = state.config.as_ref()
        && let Some((username, credential)) = config.generate_turn_credentials()
    {
        let urls = config
            .turn
            .as_ref()
            .map(|t| t.urls.clone())
            .unwrap_or_default();
        let turn_servers: Vec<_> = urls
            .into_iter()
            .filter(|url| url.starts_with("turn:") || url.starts_with("turns:"))
            .map(|url| serde_json::json!({ "urls": url, "username": username, "credential": credential }))
            .collect();
        (
            StatusCode::OK,
            Json(serde_json::json!({ "iceServers": turn_servers })),
        )
            .into_response()
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({ "error": "TURN REST API not configured" })),
        )
            .into_response()
    }
}

// Server start time for uptime calculation
static SERVER_START_TIME: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

async fn health() -> impl IntoResponse {
    let uptime = SERVER_START_TIME
        .get()
        .map(|start| start.elapsed().as_secs())
        .unwrap_or(0);
    (
        StatusCode::OK,
        Json(json!({
            "status": "ok",
            "service": "webrtc-signal-server",
            "version": SERVER_VERSION,
            "uptime_seconds": uptime,
        })),
    )
}

async fn readiness() -> impl IntoResponse {
    // Readiness: server can accept traffic (dependencies healthy)
    // In this MVP, we're ready if the server is running
    let uptime = SERVER_START_TIME
        .get()
        .map(|start| start.elapsed().as_secs())
        .unwrap_or(0);
    (
        StatusCode::OK,
        Json(json!({
            "status": "ready",
            "service": "webrtc-signal-server",
            "version": SERVER_VERSION,
            "uptime_seconds": uptime,
        })),
    )
}

async fn liveness() -> impl IntoResponse {
    // Liveness: server process is alive
    let uptime = SERVER_START_TIME
        .get()
        .map(|start| start.elapsed().as_secs())
        .unwrap_or(0);
    (
        StatusCode::OK,
        Json(json!({
            "status": "alive",
            "service": "webrtc-signal-server",
            "version": SERVER_VERSION,
            "uptime_seconds": uptime,
        })),
    )
}

async fn prometheus_metrics(State(state): State<AppState>) -> impl IntoResponse {
    let metrics = state.metrics_handle.render();
    (
        StatusCode::OK,
        [("Content-Type", "text/plain; version=0.0.4")],
        metrics,
    )
}

async fn create_meeting_handler(
    State(state): State<AppState>,
    Json(payload): Json<CreateMeetingRequest>,
) -> impl IntoResponse {
    match state.create_meeting(&payload.display_name).await {
        Ok(response) => {
            MetricsRecorder::room_created();
            MetricsRecorder::ticket_issued("host");
            (StatusCode::OK, Json(response)).into_response()
        }
        Err(error) => (StatusCode::BAD_REQUEST, Json(json!({ "error": error }))).into_response(),
    }
}

async fn request_guest_ticket_handler(
    State(state): State<AppState>,
    Path(room_id): Path<String>,
    Json(payload): Json<GuestTicketRequest>,
) -> impl IntoResponse {
    match state
        .request_guest_ticket(&room_id, &payload.display_name)
        .await
    {
        Ok(response) => {
            MetricsRecorder::ticket_issued("guest");
            (StatusCode::OK, Json(response)).into_response()
        }
        Err(error) => {
            MetricsRecorder::ticket_rejected(&error);
            (StatusCode::BAD_REQUEST, Json(json!({ "error": error }))).into_response()
        }
    }
}

async fn websocket_handler(
    Query(query): Query<RoomQuery>,
    headers: axum::http::HeaderMap,
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
) -> impl IntoResponse {
    let room_id = query.room.unwrap_or_else(|| "demo-room".to_string());
    if let Err(message) = validate_room_id(&room_id) {
        return (
            StatusCode::BAD_REQUEST,
            format!("Invalid room ID: {message}"),
        )
            .into_response();
    }

    let origin = headers
        .get("origin")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if !state.allowed_origins.is_empty() {
        match origin {
            Some(value) if origin_is_allowed(value, &state.allowed_origins) => {}
            _ => {
                MetricsRecorder::origin_rejected();
                return (
                    StatusCode::FORBIDDEN,
                    "Origin not allowed for this signaling endpoint.".to_string(),
                )
                    .into_response();
            }
        }
    }

    let access = if let Some(ticket) = query.ticket.as_ref() {
        match state
            .resolve_ticket_access(&room_id, &ticket, query.display_name.as_deref())
            .await
        {
            Ok(access) => Some(access),
            Err(message) => {
                return (
                    StatusCode::UNAUTHORIZED,
                    format!("Ticket rejected: {message}"),
                )
                    .into_response();
            }
        }
    } else {
        query
            .display_name
            .filter(|name| !name.trim().is_empty())
            .map(|display_name| TicketAccess {
                room_id: room_id.clone(),
                role: "guest".to_string(),
                display_name: display_name.trim().to_string(),
            })
    };

    // Check capacity before upgrading
    let rooms = state.rooms.lock().await;
    let current_peers = rooms.get(&room_id).map(|v| v.len()).unwrap_or(0);
    drop(rooms);
    if current_peers >= state.max_peers_per_room {
        MetricsRecorder::capacity_rejected(&room_id);
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            format!(
                "Room {} is at capacity ({})",
                room_id, state.max_peers_per_room
            ),
        )
            .into_response();
    }

    // Configure WebSocket frame size limits to prevent DoS via fragmented messages
    const MAX_WS_FRAME_SIZE: usize = 16_384; // 16KB max frame size
    ws.max_message_size(MAX_WS_MESSAGE_SIZE)
        .max_frame_size(MAX_WS_FRAME_SIZE)
        .on_upgrade(move |socket| handle_socket(socket, room_id, access, state))
}

#[cfg(test)]
mod tests {
    use super::{
        AppState, MAX_OUTBOUND_QUEUE_MESSAGES, MAX_PEERS_PER_ROOM, MAX_SIGNALING_STATE_BYTES,
        RoomAdmissionError, origin_is_allowed, resolve_ticket_access, try_register_peer,
        validate_display_name, validate_message_size, validate_signal_state,
    };
    use crate::signaling::MAX_WS_MESSAGE_SIZE;

    #[test]
    fn oversized_websocket_messages_are_rejected() {
        assert!(validate_message_size("small").is_ok());
        let oversized = "x".repeat(MAX_WS_MESSAGE_SIZE + 1);
        assert!(validate_message_size(&oversized).is_err());
    }

    #[tokio::test]
    async fn rooms_reject_peers_after_capacity_is_reached() {
        let state = AppState::new();
        let room_id = "capacity-room";

        for peer_number in 1..=MAX_PEERS_PER_ROOM {
            let (tx, _rx) = tokio::sync::mpsc::channel(MAX_OUTBOUND_QUEUE_MESSAGES);
            assert!(
                try_register_peer(&state, room_id, &format!("peer-{peer_number}"), tx)
                    .await
                    .is_ok()
            );
        }

        let (tx, _rx) = tokio::sync::mpsc::channel(MAX_OUTBOUND_QUEUE_MESSAGES);
        match try_register_peer(
            &state,
            room_id,
            &format!("peer-{}", MAX_PEERS_PER_ROOM + 1),
            tx,
        )
        .await
        {
            Err(RoomAdmissionError::RoomFull { limit, .. }) => {
                assert_eq!(limit, MAX_PEERS_PER_ROOM);
            }
            other => panic!("expected room-full error, got: {other:?}"),
        }

        assert_eq!(
            state
                .rooms
                .lock()
                .await
                .get(room_id)
                .map(Vec::len)
                .unwrap_or_default(),
            MAX_PEERS_PER_ROOM
        );
    }

    #[tokio::test]
    async fn configured_room_capacity_allows_three_peers() {
        let state = AppState::with_room_capacity(3);

        for peer_id in ["peer-1", "peer-2", "peer-3"] {
            let (tx, _rx) = tokio::sync::mpsc::channel(MAX_OUTBOUND_QUEUE_MESSAGES);
            assert!(
                try_register_peer(&state, "three-peer-room", peer_id, tx)
                    .await
                    .is_ok()
            );
        }

        let (tx, _rx) = tokio::sync::mpsc::channel(MAX_OUTBOUND_QUEUE_MESSAGES);
        match try_register_peer(&state, "three-peer-room", "peer-4", tx).await {
            Err(RoomAdmissionError::RoomFull { limit, .. }) => assert_eq!(limit, 3),
            other => panic!("expected room-full error at configured capacity, got: {other:?}"),
        }
    }

    #[tokio::test]
    async fn rejected_peers_do_not_leave_stale_room_state() {
        let state = AppState::new();
        let room_id = "cleanup-room";

        for peer_number in 1..=MAX_PEERS_PER_ROOM {
            let (tx, _rx) = tokio::sync::mpsc::channel(MAX_OUTBOUND_QUEUE_MESSAGES);
            assert!(
                try_register_peer(&state, room_id, &format!("peer-{peer_number}"), tx)
                    .await
                    .is_ok()
            );
        }

        let rejected_peer = format!("peer-{}", MAX_PEERS_PER_ROOM + 1);
        let (tx, _rx) = tokio::sync::mpsc::channel(MAX_OUTBOUND_QUEUE_MESSAGES);
        assert!(
            try_register_peer(&state, room_id, &rejected_peer, tx)
                .await
                .is_err()
        );

        let room = state
            .rooms
            .lock()
            .await
            .get(room_id)
            .cloned()
            .unwrap_or_default();
        assert_eq!(room.len(), MAX_PEERS_PER_ROOM);
        assert!(room.iter().all(|peer| peer.id != rejected_peer));
    }

    #[tokio::test]
    async fn remaining_peers_receive_a_departure_notification() {
        use axum::{Router, routing::get};
        use futures_util::StreamExt;
        use serde_json::Value;
        use tokio_tungstenite::{connect_async, tungstenite::Message};

        let state = AppState::new();
        let app = Router::new()
            .route("/ws", get(super::websocket_handler))
            .with_state(state);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let (mut first, _) = connect_async(format!("ws://{address}/ws?room=leave-test"))
            .await
            .unwrap();
        let first_welcome: Value = match first.next().await.unwrap().unwrap() {
            Message::Text(payload) => serde_json::from_str(payload.as_ref()).unwrap(),
            message => panic!("expected welcome text message, got {message:?}"),
        };

        let (mut second, _) = connect_async(format!("ws://{address}/ws?room=leave-test"))
            .await
            .unwrap();
        let _second_welcome = second.next().await.unwrap().unwrap();
        let joined: Value = match first.next().await.unwrap().unwrap() {
            Message::Text(payload) => {
                let value: Value = serde_json::from_str(payload.as_ref()).unwrap();
                match value["type"].as_str() {
                    Some("peer-joined") => value,
                    Some("roster") => {
                        let next = first.next().await.unwrap().unwrap();
                        match next {
                            Message::Text(payload) => {
                                serde_json::from_str(payload.as_ref()).unwrap()
                            }
                            message => panic!("expected peer-joined text message, got {message:?}"),
                        }
                    }
                    other => panic!("expected peer-joined or roster message, got {other:?}"),
                }
            }
            message => panic!("expected peer-joined text message, got {message:?}"),
        };
        assert_eq!(joined["type"], "peer-joined");

        second.close(None).await.unwrap();
        let left: Value = loop {
            match first.next().await.unwrap().unwrap() {
                Message::Text(payload) => {
                    let value: Value = serde_json::from_str(payload.as_ref()).unwrap();
                    if value["type"].as_str() == Some("peer-left") {
                        break value;
                    }
                }
                message => panic!("expected peer-left text message, got {message:?}"),
            }
        };
        assert_eq!(left["type"], "peer-left");
        // SignalMessage uses camelCase serialization (peerId), not snake_case
        assert_ne!(left["peerId"], first_welcome["peerId"]);

        server.abort();
    }

    #[tokio::test]
    async fn ticket_auth_and_origin_checks_follow_server_policy() {
        let state = AppState::new();
        let meeting = state.create_meeting("Host User").await.unwrap();
        let guest_ticket = state
            .request_guest_ticket(&meeting.room_id, "Guest User")
            .await
            .unwrap()
            .ticket;

        let host_access =
            resolve_ticket_access(&state, &meeting.room_id, &meeting.host_ticket, None)
                .await
                .unwrap();
        assert_eq!(host_access.role, "host");

        let guest_access = resolve_ticket_access(&state, &meeting.room_id, &guest_ticket, None)
            .await
            .unwrap();
        assert_eq!(guest_access.role, "guest");
        assert!(
            resolve_ticket_access(&state, &meeting.room_id, &guest_ticket, None)
                .await
                .is_err()
        );

        let allowed = origin_is_allowed("https://example.com", &["https://example.com"]);
        assert!(allowed);
        assert!(!origin_is_allowed(
            "https://evil.test",
            &["https://example.com"]
        ));
    }

    #[test]
    fn participant_name_and_state_payloads_are_bounded() {
        let long_name = "x".repeat(256);
        assert!(validate_display_name(&long_name).is_err());
        assert!(validate_display_name("   ").is_err());
        assert!(validate_display_name("Alina").is_ok());

        let oversized_state = "x".repeat(MAX_SIGNALING_STATE_BYTES + 1);
        assert!(validate_signal_state(&oversized_state).is_err());
        assert!(validate_signal_state("online").is_ok());
    }
}

async fn handle_socket(
    socket: WebSocket,
    room_id: String,
    access: Option<TicketAccess>,
    state: AppState,
) {
    let mut peer_id = String::with_capacity(18);
    peer_id.push_str("peer-");
    let alphabet = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut bytes);
    for value in bytes {
        let idx = (value as usize) % alphabet.len();
        peer_id.push(alphabet[idx] as char);
    }

    let display_name = access
        .as_ref()
        .map(|item| item.display_name.clone())
        .unwrap_or_else(|| "Guest".to_string());
    let role = access
        .as_ref()
        .map(|item| item.role.clone())
        .unwrap_or_else(|| "guest".to_string());

    // Record peer join metrics
    MetricsRecorder::peer_joined(&room_id);
    tracing::info!(peer_id = %peer_id, room_id = %room_id, display_name = %display_name, role = %role, "Peer joined");

    let (mut sender, mut receiver) = socket.split();
    let (tx, mut rx) = mpsc::channel::<String>(MAX_OUTBOUND_QUEUE_MESSAGES);
    let (webrtc_tx, mut webrtc_rx) = mpsc::unbounded_channel::<String>();

    let _existing_peers = {
        let rooms = state.rooms.lock().await;
        rooms
            .get(&room_id)
            .map(|peers| peers.iter().map(|peer| peer.id.clone()).collect::<Vec<_>>())
            .unwrap_or_default()
    };

    if let Err(error) = try_register_peer(&state, &room_id, &peer_id, tx.clone()).await {
        MetricsRecorder::peer_left(&room_id);
        log_room_admission_error(&room_id, &error, "capacity_or_validation");
        drop(sender);
        return;
    }

    if let Some(access) = access.as_ref() {
        let _ = state
            .register_participant(&room_id, &peer_id, access)
            .await
            .map_err(|error| {
                log_webrtc_error(&peer_id, &room_id, &error, "participant_registration")
            });
    }

    state
        .webrtc
        .register_peer(&room_id, &peer_id, webrtc_tx)
        .await;

    // Register WebSocket connection for connection draining
    {
        let mut connections = state.ws_connections.lock().await;
        connections.insert(peer_id.clone(), tx.clone());
    }

    // Subscribe to shutdown signal
    let shutdown_rx = state.shutdown_tx.subscribe();

    let socket_tx = tx.clone();
    let forward_webrtc = tokio::spawn(async move {
        while let Some(payload) = webrtc_rx.recv().await {
            if socket_tx.send(payload).await.is_err() {
                break;
            }
        }
    });

    let roster = state.snapshot_roster(&room_id).await;
    let welcome = SignalMessage {
        kind: "welcome".to_string(),
        room: room_id.clone(),
        peer_id: peer_id.clone(),
        from: String::new(),
        to: peer_id.clone(),
        display_name: display_name.clone(),
        role: role.clone(),
        muted: false,
        camera_on: true,
        screen_share: false,
        sdp: String::new(),
        candidate: None,
        participants: roster.clone(),
        chat_message: String::new(),
        chat_timestamp: 0,
        chat_sender: String::new(),
        chat_sender_role: String::new(),
    };
    if let Ok(payload) = serde_json::to_string(&welcome) {
        let _ = tx.send(payload).await;
    }

    let joined_notification = SignalMessage {
        kind: "peer-joined".to_string(),
        room: room_id.clone(),
        peer_id: peer_id.clone(),
        from: peer_id.clone(),
        to: String::new(),
        display_name: display_name.clone(),
        role: role.clone(),
        muted: false,
        camera_on: true,
        screen_share: false,
        sdp: String::new(),
        candidate: None,
        participants: roster.clone(),
        chat_message: String::new(),
        chat_timestamp: 0,
        chat_sender: String::new(),
        chat_sender_role: String::new(),
    };

    let joined_payload = serde_json::to_string(&joined_notification).unwrap();
    let peers = {
        let rooms = state.rooms.lock().await;
        rooms.get(&room_id).cloned().unwrap_or_default()
    };

    for peer in peers {
        if peer.id != peer_id && peer.tx.send(joined_payload.clone()).await.is_err() {
            log_ws_slow_client(&peer.id, &room_id, "peer-joined");
        }
    }

    // NOTE: We intentionally do NOT send individual peer-joined for existing peers to the new peer
    // because the welcome message already includes the full roster. Sending redundant peer-joined
    // messages would cause clients to process duplicate join notifications.

    state.broadcast_roster_snapshot(&room_id).await;

    let send_task = tokio::spawn(async move {
        while let Some(message) = rx.recv().await {
            if sender.send(Message::Text(message.into())).await.is_err() {
                break;
            }
        }
    });

    loop {
        // Check for shutdown signal
        if *shutdown_rx.borrow() {
            tracing::info!(peer_id = %peer_id, "Shutdown signal received, closing connection");
            let shutdown_msg = SignalMessage {
                kind: "server-shutdown".to_string(),
                room: room_id.clone(),
                peer_id: peer_id.clone(),
                from: "server".to_string(),
                to: peer_id.clone(),
                display_name: String::new(),
                role: String::new(),
                muted: false,
                camera_on: false,
                screen_share: false,
                sdp: String::new(),
                candidate: None,
                participants: Vec::new(),
                chat_message: "Server is shutting down".to_string(),
                chat_timestamp: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as u64,
                chat_sender: "server".to_string(),
                chat_sender_role: "server".to_string(),
            };
            if let Ok(payload) = serde_json::to_string(&shutdown_msg) {
                let _ = tx.send(payload).await;
            }
            break;
        }

        tokio::select! {
            biased;
            message = receiver.next() => {
                let Some(Ok(message)) = message else {
                    break;
                };
                if let Message::Text(text) = message {
            if let Err(error) = validate_message_size(&text) {
                log_ws_error(&peer_id, &room_id, &error, "message_size_exceeded");
                break;
            }

            // Per-peer WebSocket message rate limiting
            {
                let mut limiters = state.ws_rate_limiters.lock().await;
                let now = Instant::now();
                let window = Duration::from_secs(1);
                let timestamps = limiters.entry(peer_id.clone()).or_default();
                timestamps.retain(|ts| now.duration_since(*ts) < window);
                if timestamps.len() >= MAX_SIGNALING_MESSAGES_PER_SECOND {
                    log_ws_error(&peer_id, &room_id, &"rate limit exceeded".to_string(), "ws_rate_limit");
                    break;
                }
                timestamps.push_back(now);
            }

            let Ok(signal) = serde_json::from_str::<SignalMessage>(&text) else {
                continue;
            };

            if !signal.display_name.trim().is_empty() {
                if let Err(error) = validate_display_name(&signal.display_name) {
                    log_ws_error(&peer_id, &room_id, &error, "invalid_display_name");
                    break;
                }
                if let Err(error) = validate_signal_state(&signal.display_name) {
                    log_ws_error(&peer_id, &room_id, &error, "display_name_payload_too_large");
                    break;
                }
            }

            let mut signal = signal;
            signal.room = room_id.clone();
            signal.peer_id = peer_id.clone();
            signal.from = peer_id.clone();

            if !signal.display_name.trim().is_empty() {
                let mut meetings = state.meetings.lock().await;
                if let Some(meeting) = meetings.get_mut(&room_id)
                    && let Some(participant) = meeting.participants.get_mut(&peer_id) {
                        participant.display_name = signal.display_name.trim().to_string();
                    }
            }

            if signal.kind == "state" || signal.kind == "participant-state" {
                if let Err(error) = validate_signal_state(&signal.display_name) {
                    log_ws_error(&peer_id, &room_id, &error, "state_payload_too_large");
                    break;
                }
                let mut meetings = state.meetings.lock().await;
                if let Some(meeting) = meetings.get_mut(&room_id)
                    && let Some(participant) = meeting.participants.get_mut(&peer_id) {
                        participant.muted = signal.muted;
                        participant.camera_on = signal.camera_on;
                        participant.screen_share = signal.screen_share;
                        participant.display_name = signal.display_name.trim().to_string();
                    }
                drop(meetings);
                state.broadcast_roster_snapshot(&room_id).await;
            } else if signal.kind == "chat" {
                if let Err(error) = validate_chat_message(&signal.chat_message) {
                    log_ws_error(&peer_id, &room_id, &error, "invalid_chat_message");
                    continue;
                }
                let timestamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as u64;

                let chat_message = ChatMessage {
                    id: format!("msg-{}", timestamp),
                    sender_id: peer_id.clone(),
                    sender_name: display_name.clone(),
                    sender_role: role.clone(),
                    content: signal.chat_message.trim().to_string(),
                    timestamp,
                };

                // Store in room history (bounded)
                {
                    let mut meetings = state.meetings.lock().await;
                    if let Some(meeting) = meetings.get_mut(&room_id) {
                        meeting.chat_history.push_back(chat_message.clone());
                        if meeting.chat_history.len() > MAX_CHAT_HISTORY {
                            meeting.chat_history.pop_front();
                        }
                    }
                }

                // Broadcast to all peers in room
                let broadcast = SignalMessage {
                    kind: "chat-message".to_string(),
                    room: room_id.clone(),
                    peer_id: peer_id.clone(),
                    from: peer_id.clone(),
                    to: String::new(),
                    display_name: String::new(),
                    role: String::new(),
                    muted: false,
                    camera_on: false,
                    screen_share: false,
                    sdp: String::new(),
                    candidate: None,
                    participants: Vec::new(),
                    chat_message: chat_message.content,
                    chat_timestamp: chat_message.timestamp,
                    chat_sender: chat_message.sender_name,
                    chat_sender_role: chat_message.sender_role,
                };

                if let Ok(payload) = serde_json::to_string(&broadcast) {
                    let rooms = state.rooms.lock().await;
                    if let Some(peers) = rooms.get(&room_id) {
                        for peer in peers {
                            if peer.tx.try_send(payload.clone()).is_err() {
                                log_ws_slow_client(&peer.id, &room_id, "chat-message");
                            }
                        }
                    }
                }

                MetricsRecorder::chat_message_received();
                MetricsRecorder::chat_message_sent();

                // Update chat history size metric
                {
                    let meetings = state.meetings.lock().await;
                    if let Some(meeting) = meetings.get(&room_id) {
                        MetricsRecorder::chat_history_size(&room_id, meeting.chat_history.len());
                    }
                }
            }

            match state
                .webrtc
                .process_signal(&signal, &room_id, &peer_id)
                .await
            {
                Ok(Some(response)) => {
                    if let Ok(payload) = serde_json::to_string(&response) {
                        let _ = tx.send(payload).await;
                    }
                    if response.kind == "answer"
                        && let Err(error) = state
                            .webrtc
                            .flush_queued_negotiation(&room_id, &peer_id)
                            .await
                    {
                        log_webrtc_negotiation_error(&peer_id, &room_id, &error, "flush_queued");
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    log_webrtc_error(&peer_id, &room_id, &error, "process_signal");
                }
            }
        }
            }
        }
    }

    send_task.abort();
    forward_webrtc.abort();
    state.webrtc.remove_peer(&room_id, &peer_id).await;

    // Remove WebSocket connection from tracking
    {
        let mut connections = state.ws_connections.lock().await;
        connections.remove(&peer_id);
    }

    let remaining_peers = {
        let mut rooms = state.rooms.lock().await;
        let remaining_peers = if let Some(peers) = rooms.get_mut(&room_id) {
            peers.retain(|peer| peer.id != peer_id);
            peers.iter().map(|peer| peer.tx.clone()).collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let is_empty = rooms.get(&room_id).is_some_and(Vec::is_empty);
        if is_empty {
            rooms.remove(&room_id);
            MetricsRecorder::room_deleted();
        }
        remaining_peers
    };

    // Record peer leave metrics
    MetricsRecorder::peer_left(&room_id);
    tracing::info!(peer_id = %peer_id, room_id = %room_id, display_name = %display_name, "Peer left");

    let left_notification = SignalMessage {
        kind: "peer-left".to_string(),
        room: room_id.clone(),
        peer_id: peer_id.clone(),
        from: peer_id,
        to: String::new(),
        display_name,
        role,
        muted: false,
        camera_on: true,
        screen_share: false,
        sdp: String::new(),
        candidate: None,
        participants: Vec::new(),
        chat_message: String::new(),
        chat_timestamp: 0,
        chat_sender: String::new(),
        chat_sender_role: String::new(),
    };
    if let Ok(payload) = serde_json::to_string(&left_notification) {
        for peer in remaining_peers {
            if peer.try_send(payload.clone()).is_err() {
                log_ws_slow_client("unknown", &room_id, "peer-left");
            }
        }
    }
}
