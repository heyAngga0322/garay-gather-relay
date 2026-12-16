# Garay (Gather Relay)

Garay (Gather Relay) is a small-group meeting prototype built with Rust, Axum, Tokio, and the `webrtc` crate. It serves a **Dioxus WASM** meeting UI (compiled to WebAssembly and served by the Rust binary), manages room membership and signaling over WebSockets, and relays encoded RTP through server-side WebRTC peer connections. Garay is not yet a production-ready meeting service.

Each browser establishes a WebRTC connection to the Rust server. The server forwards incoming RTP to the other participants in the room; media is not sent directly between browsers.

## Features

- Axum HTTP server with `/`, `/health`, `/ready`, `/live`, `/metrics`, `/api/meeting`, `/api/meeting/:room/ticket`, `/api/ice-config`, and room-scoped `/ws` endpoints
- **Single binary deployment**: `cargo run --features native` serves both the signaling server and the Dioxus WASM frontend
- Server-assigned peer identities and in-memory room membership
- Server-side SDP offer/answer handling, ICE exchange, and queued renegotiation
- RTP forwarding between participants through server-side peer connections (SFU relay)
- Late-join replay of existing publications
- **Dioxus WASM frontend** (`src/ui/`) compiled to WebAssembly, served as static files from the Rust binary — no Node.js/npm/Vite required
- Meeting creation and guest admission using short-lived join tickets with role (host/guest)
- Participant roster, local preview, remote media tiles, and mic/camera controls
- Grid and active-speaker presentation with pin controls
- **Chat messaging** with bounded history per room
- **Screen sharing** and device switching support
- **Reconnect recovery** and peer rebuild logic
- **Room lobby and lock** controls for host moderation
- Per-room peer limit, configurable with `MAX_PEERS_PER_ROOM` (default: 4)
- Maximum inbound WebSocket message size of 64 KiB
- **Structured JSON logging** via `tracing`/`tracing-subscriber` (configurable format: json/text, configurable level)
- **Prometheus metrics exporter** at `/metrics` with counters, gauges, histograms for:
  - WebSocket connections (active, total, errors)
  - Signaling messages (received/sent by type)
  - Room/peer lifecycle (created, joined, left, capacity rejections)
  - WebRTC negotiation duration, peer connection establishment
  - Media relay (tracks published, RTP packets forwarded, relay errors)
  - Resource usage (CPU time, RSS)
  - HTTP requests (latency, status codes)
  - Chat messages (sent/received, history size)
- **Health/readiness/liveness endpoints** (`/health`, `/ready`, `/live`) for Kubernetes deployments
- **Graceful shutdown** with connection draining via `tokio::signal::ctrl_c` and Axum's `with_graceful_shutdown`
- **Configuration management** via `config` crate (TOML + `GARAY__` env vars) in `src/config.rs`
- **TLS configuration infrastructure** (cert/key loading, self-signed generation for dev) — reverse proxy termination recommended for production
- **TURN/STUN configuration** via `/api/ice-config` endpoint
- **Origin allowlisting** for browser-facing WebSocket upgrades
- **Multi-stage Docker build** with single Rust binary (WASM frontend built into the binary)

## Requirements

- Rust toolchain with Cargo (edition 2024)
- `wasm32-unknown-unknown` target: `rustup target add wasm32-unknown-unknown`
- `wasm-bindgen-cli` for WASM JS glue: `cargo install wasm-bindgen-cli`
- A modern browser supporting:
  - `navigator.mediaDevices.getUserMedia`
  - `navigator.mediaDevices.getDisplayMedia` for screen sharing
  - `RTCPeerConnection`
  - WebSocket
- Internet access to reach the configured STUN server
- Camera and microphone permissions for full media; either device can be unavailable independently

## Run

### Development

```sh
# Install WASM target (one-time)
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli

# Build WASM frontend
cargo build --release --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir target/dx/garay/release/web/assets target/wasm32-unknown-unknown/release/garay.wasm

# Run server (serves WASM at /)
cargo run --features native
```

### Production Build

```sh
cargo build --release --features native --target wasm32-unknown-unknown
# WASM artifacts in target/dx/garay/release/web/
cargo run --features native --release
```

The server binds to `0.0.0.0:3000`; open the app locally at:

```text
http://127.0.0.1:3000
```

The configured room peer limit defaults to 4. It can be changed for local testing, for example:

```sh
MAX_PEERS_PER_ROOM=3 cargo run --features native
```

Open the app and enter a display name. Create a room to receive a host invite, or join with a room code or invite link. The host invite is copied without exposing the host credential; guest admission requests a short-lived ticket before opening the signaling socket. Open a second browser tab to join and test the two-participant media flow. The UI shows local and remote media, participant state, connection status, and meeting controls. Screen sharing, reconnect recovery, device selection, and chat are part of the current UI flow.

For signaling-level testing, connect to the WebSocket endpoint with a valid room ID and an issued ticket:

```text
ws://127.0.0.1:3000/ws?room=my-room&ticket=<issued-ticket>
```

Meetings and tickets are held in memory and disappear when the server exits. The default configured room capacity is 4, and it has been **functionally validated** with a four-participant all-publishers acceptance workload (3 debug + 3 release runs passing). Release profile: ~7.2s total CPU, ~87 MB peak RSS. Delivery: ~21k packets per media type over 10s (0% loss vs 6k expected per peer).

## Room and WebSocket Limits

The server enforces room ID, room capacity, and inbound WebSocket message limits:

- Room IDs must be 1-64 characters long.
- Allowed characters are ASCII letters, numbers, `-`, and `_`.
- Whitespace and separators like `/` are rejected.
- Each room admits at most `MAX_PEERS_PER_ROOM` peers; the configured default is 4.
- Inbound WebSocket messages larger than 64 KiB are rejected before signal parsing.

Room IDs are validated before the WebSocket upgrade. Capacity is enforced during room admission, and message size is enforced by Axum on the upgraded WebSocket.

## Verify the Server

Health check:

```sh
curl -s http://127.0.0.1:3000/health
```

Expected response:

```json
{"status":"ok","service":"webrtc-signal-server"}
```

Readiness check:

```sh
curl -s http://127.0.0.1:3000/ready
```

Liveness check:

```sh
curl -s http://127.0.0.1:3000/live
```

Prometheus metrics:

```sh
curl -s http://127.0.0.1:3000/metrics
```

ICE config (TURN/STUN):

```sh
curl -s http://127.0.0.1:3000/api/ice-config
```

## Development Commands

```sh
cargo fmt --check
cargo check --features native
cargo check --target wasm32-unknown-unknown
cargo test --features native
```

The automated Rust tests cover room and message limits, signaling serialization, WebSocket membership events, offer/answer handling, renegotiation, RTP relay, late-join replay, and relay cleanup.

The **four-participant all-publishers acceptance test** is in `src/webrtc.rs` (`four_peer_all_publishers_acceptance`). Run it with:

```sh
cargo test --features native four_peer_all_publishers_acceptance -- --nocapture
```

**Note**: Playwright browser tests are currently being updated for the Dioxus frontend. The previous Vue.js test suite (`frontend/`) has been removed. New Dioxus-compatible browser tests are a future work item.

## Architecture

```text
Browser A                    Rust Axum / WebRTC relay                    Browser B
   |                                  |                                      |
   |---------- WebSocket ------------>|<------------- WebSocket ------------|
   |<--- welcome / peer events ------>|------ welcome / peer events ------->|
   |                                  |                                      |
   |------ SDP offer / ICE ---------->|<--------- SDP offer / ICE ----------|
   |<----- SDP answer / ICE ----------|---------- SDP answer / ICE -------->|
   |                                  |                                      |
   |---------- RTP media ------------>|------------ RTP media ------------->|
   |<--------- relayed RTP -----------|<----------- relayed RTP -------------|
```

Each browser negotiates with its own server-side peer connection. The server routes signaling and forwards encoded RTP between room participants; it does not decode or transcode media.

### Single Binary Structure

```
┌─────────────────────────────────────────────────────────────────┐
│                      Single Binary (cargo run)                  │
├─────────────────────────────────────────────────────────────────┤
│  Axum Server                                                    │
│  ├── REST API (/api/*)                                          │
│  ├── WebSocket Signaling (/ws)                                  │
│  ├── Metrics (/metrics)                                         │
│  ├── Health/Ready/Live                                          │
│  └── Static File Serving (Dioxus WASM + assets)                │
│                                                                  │
│  Dioxus WASM App (served at /)                                  │
│  ├── EntryView (create/join room)                               │
│  ├── MeetingView (video grid, controls, chat)                   │
│  ├── Shared Types (SignalMessage, ParticipantState, etc.)       │
│  └── WebRTC Logic (via web-sys RTCPeerConnection)               │
└─────────────────────────────────────────────────────────────────┘
```

### Rust modules

- `src/main.rs`: Tokio application entrypoint; logging, metrics, graceful shutdown, TLS config loading
- `src/config.rs`: Configuration management (TOML + `GARAY__` env vars), TLS cert loading/generation, TURN config
- `src/app.rs`: Axum routes, shared state, room admission, WebSocket handling, membership notifications, cleanup, **Dioxus WASM static file serving**
- `src/error_logging.rs`: Structured logging helpers with tracing and metrics integration
- `src/metrics.rs`: Prometheus metrics recorder with counters, gauges, histograms
- `src/signaling.rs`: Serde models for signaling messages, ICE candidates, chat, and participant state
- `src/shared/types.rs`: **Shared types** used by both server and WASM client (`SignalMessage`, `ParticipantState`, `CandidateMessage`, `ChatMessage`, `RoomQuery`)
- `src/webrtc.rs`: Server-side `webrtc` crate peer connections, SDP negotiation, RTP publication and relay (SFU), track cleanup, and resource-baseline acceptance tests

### Frontend (Dioxus WASM)

- `src/ui/`: **Dioxus 0.6 + WASM** single-page application
  - Dioxus signals for state management
  - Dioxus Router for navigation (`/` → EntryView, `/meeting/:room` → MeetingView)
  - Hooks for WebSocket, WebRTC, media devices, speaker detection, reconnect
  - Components: EntryView, MeetingView, VideoGrid, VideoTile, ControlBar, RosterSidebar, ChatPanel
  - Compiled to WASM via `cargo build --target wasm32-unknown-unknown`
  - JS glue generated via `wasm-bindgen --target web`
  - Served as static files by the Rust binary from `target/dx/garay/release/web/`

## Configuration

The server can be configured via `config.toml` or `GARAY__` environment variables:

```toml
# config.toml
bind_address = "0.0.0.0:3000"
tls_enabled = false
tls = { cert_path = "certs/server.crt", key_path = "certs/server.key", auto_generate = true }
turn = { urls = ["turn:turn.example.com:3478"], username = "user", credential = "pass" }
max_peers_per_room = 4
log_format = "json"  # or "text"
log_level = "info"   # or "debug", "warn", "error"
```

Environment variable equivalents (double underscore separator):
- `GARAY__BIND_ADDRESS`
- `GARAY__TLS_ENABLED`
- `GARAY__TLS__CERT_PATH`
- `GARAY__TLS__KEY_PATH`
- `GARAY__TLS__AUTO_GENERATE`
- `GARAY__TURN__URLS`
- `GARAY__TURN__USERNAME`
- `GARAY__TURN__CREDENTIAL`
- `GARAY__MAX_PEERS_PER_ROOM`
- `GARAY__LOG_FORMAT`
- `GARAY__LOG_LEVEL`

Additional required env vars for production:
- `WEBRTC_ALLOWED_ORIGINS` (comma-separated, e.g., `https://meet.example.com,https://app.example.com`)
- `APP_ENV=production` (enforces `WEBRTC_ALLOWED_ORIGINS`)

TLS is disabled by default; for development, `auto_generate = true` creates a self-signed cert for `localhost`. For production, terminate TLS at a reverse proxy (nginx, Caddy, Traefik) and run Garay behind it on HTTP.

## Signaling Messages

Messages use the following structure:

```json
{
  "type": "offer",
  "room": "sample-room",
  "peer_id": "peer-123",
  "from": "peer-123",
  "to": "peer-456",
  "sdp": "v=0...",
  "candidate": null
}
```

Supported message types include:

- `welcome`: assigns the canonical peer ID to a WebSocket client.
- `peer-joined`: informs room peers about membership changes.
- `peer-left`: informs remaining room peers when a participant disconnects.
- `offer`: carries an SDP offer.
- `answer`: carries an SDP answer.
- `candidate`: carries an ICE candidate.
- `state` / `participant-state`: carries mute/camera/screen-share/display-name updates.
- `chat`: client-to-server chat message.
- `chat-message`: server-to-clients broadcast chat message.
- `roster`: full room participant roster snapshot.
- `relay-error`: reports a relay failure to affected participants.

The server overwrites incoming `room`, `peer_id`, and `from` values with the values associated with the WebSocket connection. Browser SDP and ICE messages terminate at the server. Server-generated SDP and ICE messages are sent back to the browser that owns the corresponding server-side peer connection.

## Browser Call Flow

1. A host creates a meeting or a guest requests admission to an existing meeting.
2. The browser opens `/ws` using the room ID and its host or guest ticket, then receives a `welcome` message with a server-generated peer ID.
3. Browser and server exchange SDP and ICE candidates over the WebSocket to establish the browser-to-server peer connection.
4. The server receives the browser's RTP tracks, creates relay tracks for other room participants, and renegotiates their server-side peer connections.
5. The server forwards encoded audio/video RTP to the other participants. Existing publications are replayed to a participant who joins later.

Microphone and camera controls appear in the meeting control bar. Roster labels and media tiles update from participant state and remote tracks; layout and pin controls do not modify media tracks. Chat, screen sharing, device selection, and reconnect recovery are available in the UI.

## Current Limitations and Security Status

- Room membership is in memory and is lost when the process exits. There are no persistent accounts or meeting history.
- Room capacity defaults to 4 by product decision and is configurable; it has been **functionally validated** with a four-participant all-publishers acceptance workload. Stress testing under packet loss, jitter, and sustained load has not been performed.
- Guest tickets and host roles are implemented, but this prototype is not a substitute for account authentication or production security review. Do not expose this service publicly as-is.
- The server binds to `0.0.0.0:3000`; TLS termination, graceful shutdown, and deployment configuration are included as infrastructure but not production-hardened.
- RTP is forwarded without decoding or transcoding. RTCP feedback, simulcast/selective forwarding, and production media-quality metrics are not implemented.
- The browser currently uses Google's public STUN server. TURN configuration is available via `/api/ice-config` but requires a deployed TURN server (e.g., coturn) for restrictive networks.
- The Chromium suite covers participant media and controls, but full sprint acceptance for moderation, reconnect recovery, device selection, and screen sharing remains outstanding.
- Browser automation environment has a `libsimdjson` version mismatch (node linked against .36, system has .37) requiring manual symlink fix.

## Acknowledgements

This project builds on the work of the WebRTC.rs team and the Rust and browser API communities. Their open-source contributions and tooling made the signaling and media layers practical and approachable.

## License

ISC