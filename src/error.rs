use crate::config::ConfigError;
use crate::metrics::MetricsError;
use crate::signaling::SignalingError;
use crate::webrtc::WebRtcError;
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;
use thiserror::Error;

/// Unified application error type
#[derive(Debug, Error)]
pub enum AppError {
    #[error("Configuration error: {0}")]
    Config(#[from] ConfigError),

    #[error("WebRTC error: {0}")]
    WebRtc(#[from] WebRtcError),

    #[error("Signaling error: {0}")]
    Signaling(#[from] SignalingError),

    #[error("Metrics error: {0}")]
    Metrics(#[from] MetricsError),

    #[error("Room not found: {0}")]
    RoomNotFound(String),

    #[error("Peer not found: {0}")]
    PeerNotFound(String),

    #[error("Meeting not found: {0}")]
    MeetingNotFound(String),

    #[error("Invalid ticket: {0}")]
    InvalidTicket(String),

    #[error("Ticket expired: {0}")]
    TicketExpired(String),

    #[error("Room capacity exceeded: {0}")]
    CapacityExceeded(String),

    #[error("Room is locked: {0}")]
    RoomLocked(String),

    #[error("User not admitted (in lobby): {0}")]
    NotAdmitted(String),

    #[error("Invalid display name: {0}")]
    InvalidDisplayName(String),

    #[error("Invalid room ID: {0}")]
    InvalidRoomId(String),

    #[error("Invalid signaling message: {0}")]
    InvalidSignalingMessage(String),

    #[error("Authentication required")]
    Unauthorized,

    #[error("Forbidden: {0}")]
    Forbidden(String),

    #[error("Rate limit exceeded: {0}")]
    RateLimited(String),

    #[error("Origin not allowed: {0}")]
    OriginNotAllowed(String),

    #[error("Internal server error: {0}")]
    Internal(String),

    #[error("Service unavailable: {0}")]
    ServiceUnavailable(String),

    #[error("Bad request: {0}")]
    BadRequest(String),

    #[error("WebSocket error: {0}")]
    WebSocket(String),

    #[error("TURN configuration error: {0}")]
    TurnConfig(String),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("TLS error: {0}")]
    Tls(String),

    #[error("Join error: {0}")]
    Join(String),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, error_message) = match &self {
            AppError::Unauthorized => (StatusCode::UNAUTHORIZED, "Authentication required"),
            AppError::Forbidden(msg) => (StatusCode::FORBIDDEN, msg.as_str()),
            AppError::RateLimited(msg) => (StatusCode::TOO_MANY_REQUESTS, msg.as_str()),
            AppError::OriginNotAllowed(msg) => (StatusCode::FORBIDDEN, msg.as_str()),
            AppError::RoomNotFound(_) | AppError::MeetingNotFound(_) => {
                (StatusCode::NOT_FOUND, "Resource not found")
            }
            AppError::PeerNotFound(_) => (StatusCode::NOT_FOUND, "Peer not found"),
            AppError::InvalidTicket(_) | AppError::TicketExpired(_) => {
                (StatusCode::UNAUTHORIZED, "Invalid or expired ticket")
            }
            AppError::CapacityExceeded(_) | AppError::RoomLocked(_) => {
                (StatusCode::CONFLICT, "Room unavailable")
            }
            AppError::NotAdmitted(_) => (StatusCode::FORBIDDEN, "Not admitted to room"),
            AppError::InvalidDisplayName(_)
            | AppError::InvalidRoomId(_)
            | AppError::InvalidSignalingMessage(_)
            | AppError::BadRequest(_) => (StatusCode::BAD_REQUEST, "Invalid request"),
            AppError::ServiceUnavailable(_) => {
                (StatusCode::SERVICE_UNAVAILABLE, "Service unavailable")
            }
            AppError::Internal(_)
            | AppError::WebSocket(_)
            | AppError::TurnConfig(_)
            | AppError::Config(_)
            | AppError::WebRtc(_)
            | AppError::Signaling(_)
            | AppError::Metrics(_)
            | AppError::Serialization(_)
            | AppError::Io(_)
            | AppError::Tls(_)
            | AppError::Join(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Internal server error"),
        };

        tracing::error!(error = %self, status = %status.as_u16(), "Request error");

        (
            status,
            Json(json!({
                "error": error_message,
                "details": self.to_string()
            })),
        )
            .into_response()
    }
}

/// Result type alias for application operations
pub type AppResult<T> = Result<T, AppError>;

/// Extension trait for converting common errors to AppError
pub trait ToAppError<T> {
    fn to_app_error(self, context: &str) -> AppResult<T>;
}

impl<T, E: std::error::Error + Send + Sync + 'static> ToAppError<T> for Result<T, E> {
    fn to_app_error(self, context: &str) -> AppResult<T> {
        self.map_err(|e| AppError::Internal(format!("{context}: {e}")))
    }
}
