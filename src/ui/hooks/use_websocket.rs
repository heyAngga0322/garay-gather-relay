use dioxus::prelude::*;
use futures_util::{SinkExt, StreamExt};
use gloo_net::websocket::Message;
use gloo_net::websocket::futures::WebSocket;
use wasm_bindgen_futures::spawn_local;

use crate::shared::types::{ParticipantState, SignalMessage};
use crate::ui::state::meeting::MeetingState;
use crate::ui::state::signaling::SignalingState;

/// Internal WebSocket state
struct WebSocketState {
    ws: Option<WebSocket>,
    connected: bool,
    error: Option<String>,
}

/// Hook for managing WebSocket connection to the signaling server
pub fn use_websocket() -> WebSocketHandle {
    let signaling_state = use_context::<SignalingState>();
    let meeting_state = use_context::<MeetingState>();

    let ws_state = use_signal(|| WebSocketState {
        ws: None,
        connected: false,
        error: None,
    });

    let room_id = use_signal(|| String::new());
    let peer_id = use_signal(|| String::new());

    // Connected signal for reactive access
    let connected = use_signal(|| false);
    let error = use_signal(|| Option::<String>::None);

    WebSocketHandle {
        ws_state: ws_state.clone(),
        room_id: room_id.clone(),
        peer_id: peer_id.clone(),
        signaling_state: signaling_state.clone(),
        meeting_state: meeting_state.clone(),
        connected: connected.clone(),
        error: error.clone(),
    }
}

#[derive(Clone)]
pub struct WebSocketHandle {
    ws_state: Signal<WebSocketState>,
    room_id: Signal<String>,
    peer_id: Signal<String>,
    signaling_state: SignalingState,
    meeting_state: MeetingState,
    connected: Signal<bool>,
    error: Signal<Option<String>>,
}

impl WebSocketHandle {
    pub fn connect(&self, room: String, display_name: String) {
        let mut ws_state = self.ws_state.clone();
        let signaling_state = self.signaling_state.clone();
        let meeting_state = self.meeting_state.clone();
        let mut connected = self.connected.clone();
        let mut error = self.error.clone();
        let mut room_id = self.room_id.clone();
        let peer_id = self.peer_id.clone();

        room_id.set(room.clone());

        spawn_local(async move {
            // Get the WebSocket URL
            let window = web_sys::window().unwrap();
            let location = window.location();
            let protocol = if location.protocol().unwrap() == "https:" {
                "wss:"
            } else {
                "ws:"
            };
            let host = location.host().unwrap();
            let ws_url = format!(
                "{}//{}/ws?room={}&display_name={}",
                protocol, host, room, display_name
            );

            tracing::info!("Connecting to WebSocket: {}", ws_url);

            match WebSocket::open(&ws_url) {
                Ok(ws) => {
                    ws_state.write().ws = Some(ws);
                    ws_state.write().connected = true;
                    ws_state.write().error = None;
                    connected.set(true);
                    error.set(None);

                    // Handle incoming messages - take ownership of the WebSocket
                    let mut ws = ws_state.write().ws.take().unwrap();

                    let signaling_state = signaling_state.clone();
                    let meeting_state = meeting_state.clone();
                    let ws_state = ws_state.clone();
                    let peer_id = peer_id.clone();
                    let connected = connected.clone();
                    let error = error.clone();

                    spawn_local(async move {
                        let mut ws_state = ws_state;
                        let mut connected = connected;
                        let mut error = error;
                        while let Some(msg) = ws.next().await {
                            match msg {
                                Ok(Message::Text(text)) => {
                                    let signaling_state = signaling_state.clone();
                                    let meeting_state = meeting_state.clone();
                                    handle_message(
                                        text,
                                        signaling_state,
                                        meeting_state,
                                        peer_id.clone(),
                                        ws_state.clone(),
                                        connected.clone(),
                                        error.clone(),
                                    )
                                    .await;
                                }
                                Ok(Message::Bytes(_)) => {
                                    // Handle binary messages if needed
                                }
                                Err(e) => {
                                    tracing::error!("WebSocket error: {:?}", e);
                                    ws_state.write().error =
                                        Some(format!("WebSocket error: {:?}", e));
                                    ws_state.write().connected = false;
                                    connected.set(false);
                                    error.set(Some(format!("WebSocket error: {:?}", e)));
                                    break;
                                }
                            }
                        }

                        // Connection closed
                        ws_state.write().connected = false;
                        connected.set(false);
                        tracing::info!("WebSocket connection closed");
                    });
                }
                Err(e) => {
                    tracing::error!("Failed to connect to WebSocket: {:?}", e);
                    ws_state.write().error = Some(format!("Failed to connect: {:?}", e));
                    ws_state.write().connected = false;
                    connected.set(false);
                    error.set(Some(format!("Failed to connect: {:?}", e)));
                }
            }
        });
    }

    pub fn send(&self, message: SignalMessage) {
        let ws_state = self.ws_state.clone();
        spawn_local(async move {
            let mut ws_state = ws_state;
            if let Some(ws) = ws_state.write().ws.as_mut() {
                let payload = serde_json::to_string(&message).unwrap_or_default();
                if let Err(e) = ws.send(Message::Text(payload)).await {
                    tracing::error!("Failed to send WebSocket message: {:?}", e);
                }
            }
        });
    }

    pub fn disconnect(&self) {
        let mut ws_state = self.ws_state.clone();
        let mut connected = self.connected.clone();
        spawn_local(async move {
            if let Some(ws) = ws_state.write().ws.take() {
                let _ = ws.close(Some(1000), Some(""));
            }
            ws_state.write().connected = false;
            connected.set(false);
        });
    }

    pub fn connected(&self) -> Signal<bool> {
        self.connected.clone()
    }

    pub fn is_connected(&self) -> bool {
        *self.connected.read()
    }

    pub fn error(&self) -> Signal<Option<String>> {
        self.error.clone()
    }
}

async fn handle_message(
    text: String,
    mut signaling_state: SignalingState,
    mut meeting_state: MeetingState,
    mut peer_id: Signal<String>,
    mut ws_state: Signal<WebSocketState>,
    mut connected: Signal<bool>,
    mut error: Signal<Option<String>>,
) {
    let Ok(signal) = serde_json::from_str::<SignalMessage>(&text) else {
        return;
    };

    let kind = signal.kind.as_str();

    if kind == "welcome" {
        peer_id.set(signal.peer_id.clone());
        signaling_state.peer_id.set(signal.peer_id.clone());
        signaling_state.room_id.set(signal.room.clone());
        signaling_state.role.set(signal.role.clone());

        // Update participants
        signaling_state
            .participants
            .set(signal.participants.clone());

        // Initialize meeting state
        meeting_state.room_id.set(signal.room.clone());
        meeting_state.peer_id.set(signal.peer_id.clone());
        meeting_state.role.set(signal.role.clone());
        meeting_state.participants.set(signal.participants);
    } else if kind == "peer-joined" {
        let mut participants = signaling_state.participants.read().clone();
        if !participants.iter().any(|p| p.peer_id == signal.peer_id) {
            let new_participant = ParticipantState {
                peer_id: signal.peer_id.clone(),
                display_name: signal.display_name.clone(),
                role: signal.role.clone(),
                muted: signal.muted,
                camera_on: signal.camera_on,
                screen_share: signal.screen_share,
                admitted: true,
                connected: true,
            };
            participants.push(new_participant);
            signaling_state.participants.set(participants.clone());
            meeting_state.participants.set(participants);
        }
    } else if kind == "peer-left" {
        let mut participants = signaling_state.participants.read().clone();
        participants.retain(|p| p.peer_id != signal.peer_id);
        signaling_state.participants.set(participants.clone());
        meeting_state.participants.set(participants);
    } else if kind == "roster" {
        signaling_state
            .participants
            .set(signal.participants.clone());
        meeting_state.participants.set(signal.participants);
    } else if kind == "offer" || kind == "answer" || kind == "candidate" {
        // These are handled by the WebRTC hook
        meeting_state.pending_signal.set(Some(signal));
    } else if kind == "chat-message" {
        let chat_msg = crate::shared::types::ChatMessage {
            id: format!("msg-{}", signal.chat_timestamp),
            sender_id: signal.from.clone(),
            sender_name: signal.chat_sender.clone(),
            sender_role: signal.chat_sender_role.clone(),
            content: signal.chat_message.clone(),
            timestamp: signal.chat_timestamp,
        };
        meeting_state.chat_messages.write().push(chat_msg);
    } else if kind == "server-shutdown" {
        error.set(Some(signal.chat_message));
        connected.set(false);
        ws_state.write().connected = false;
        // Navigation would be handled by the component reacting to error state
    } else {
        tracing::debug!("Unknown signal type: {}", signal.kind);
    }
}
