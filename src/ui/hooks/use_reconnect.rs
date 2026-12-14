//! Reconnection Hook - Handles WebSocket reconnection with exponential backoff

use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;
use rand::Rng;
use wasm_bindgen_futures::spawn_local;

use crate::ui::hooks::use_websocket::WebSocketHandle;
use crate::ui::state::meeting::MeetingState;

#[derive(Clone, Debug)]
pub enum ReconnectState {
    Connected,
    Disconnected,
    Reconnecting { attempt: u32, next_retry_ms: u64 },
    Failed(String),
}

pub fn use_reconnect(ws_handle: WebSocketHandle) -> ReconnectHandle {
    let meeting_state = use_context::<MeetingState>();

    let reconnect_state = use_signal(|| ReconnectState::Disconnected);
    let max_retries = 10;
    let base_delay_ms = 1000;
    let max_delay_ms = 30000;

    ReconnectHandle {
        meeting_state: meeting_state.clone(),
        ws_handle: ws_handle.clone(),
        reconnect_state: reconnect_state.clone(),
        max_retries,
        base_delay_ms,
        max_delay_ms,
    }
}

#[derive(Clone)]
pub struct ReconnectHandle {
    meeting_state: MeetingState,
    ws_handle: WebSocketHandle,
    reconnect_state: Signal<ReconnectState>,
    max_retries: u32,
    base_delay_ms: u64,
    max_delay_ms: u64,
}

impl ReconnectHandle {
    pub fn start(&self) {
        let meeting_state = self.meeting_state.clone();
        let ws_handle = self.ws_handle.clone();
        let reconnect_state = self.reconnect_state.clone();
        let max_retries = self.max_retries;
        let base_delay_ms = self.base_delay_ms;
        let max_delay_ms = self.max_delay_ms;

        spawn_local(async move {
            reconnect_with_backoff(
                meeting_state,
                ws_handle,
                reconnect_state,
                max_retries,
                base_delay_ms,
                max_delay_ms,
            )
            .await;
        });
    }

    pub fn cancel(&self) {
        let mut reconnect_state = self.reconnect_state.clone();
        reconnect_state.set(ReconnectState::Disconnected);
    }

    pub fn state(&self) -> ReconnectState {
        self.reconnect_state.read().clone()
    }
}

async fn reconnect_with_backoff(
    meeting_state: MeetingState,
    ws_handle: WebSocketHandle,
    mut reconnect_state: Signal<ReconnectState>,
    max_retries: u32,
    base_delay_ms: u64,
    max_delay_ms: u64,
) {
    let room_id = meeting_state.room_id.read().clone();
    let display_name = meeting_state
        .participants
        .read()
        .iter()
        .find(|p| p.peer_id == meeting_state.peer_id.read().clone())
        .map(|p| p.display_name.clone())
        .unwrap_or_else(|| "Guest".to_string());

    for attempt in 1..=max_retries {
        // Calculate delay with exponential backoff and jitter
        let delay = std::cmp::min(base_delay_ms * 2_u64.pow(attempt - 1), max_delay_ms);

        // Add jitter (±25%)
        let jitter = (delay as f64 * 0.25 * (rand::rng().random::<f64>() * 2.0 - 1.0)) as i64;
        let delay_with_jitter = std::cmp::max(100, (delay as i64 + jitter) as u64);

        reconnect_state.set(ReconnectState::Reconnecting {
            attempt,
            next_retry_ms: delay_with_jitter,
        });

        // Wait before retry
        TimeoutFuture::new(delay_with_jitter as u32).await;

        // Attempt reconnection
        ws_handle.connect(room_id.clone(), display_name.clone());

        // Wait a bit to see if connection succeeds
        TimeoutFuture::new(3000).await;

        // Check if connected (this would need a proper connection state check)
        // For now, we'll rely on the WebSocket hook's connected state
        if ws_handle.is_connected() {
            reconnect_state.set(ReconnectState::Connected);
            return;
        }
    }

    reconnect_state.set(ReconnectState::Failed(format!(
        "Failed to reconnect after {} attempts",
        max_retries
    )));
}
