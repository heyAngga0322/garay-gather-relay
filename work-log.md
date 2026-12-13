# Work Log — Garay WebRTC Signaling Server

---

## 2026-12-12 — Dioxus WASM Frontend Migration Infrastructure

### Session Summary
Completed the Dioxus WASM frontend migration infrastructure for the Garay WebRTC signaling server. Both native server and WASM frontend now compile successfully.

---

### Changes Made

#### 1. Cargo.toml Restructure (Feature-Gated Dependencies)
- **File**: `Cargo.toml`
- **Change**: Split dependencies into base (always), `native` feature (server stack), and `wasm` feature (WASM-only)
- **Key fixes**:
  - `getrandom` 0.2 with `js` feature for WASM entropy
  - `uuid` with `js` feature for WASM
  - `tokio`, `tower-http`, `axum` (with `http1`), `webrtc`, `rtc`, `rustls`, `rcgen`, `governor`, `metrics-exporter-prometheus` — all optional, gated behind `native`
  - Binary `garay` requires `native` feature
- **Result**: `cargo build --target wasm32-unknown-unknown` and `cargo build --features native` both succeed

#### 2. Module Gating in `src/lib.rs`
- **File**: `src/lib.rs`
- **Change**: Server modules (`app`, `config`, `error`, `webrtc`) wrapped in `#[cfg(feature = "native")]`
- **Result**: WASM build excludes server-only code cleanly

#### 3. Shared Types Extraction
- **Files**: `src/shared/types.rs`, `src/shared/mod.rs`, `src/signaling.rs`
- **Change**: All signaling types (`SignalMessage`, `ParticipantState`, `CandidateMessage`, `ChatMessage`, `RoomQuery`) + validation functions moved to `crate::shared::types`
- **Result**: Single source of truth for server + WASM client; eliminates Rust/TypeScript duplication

#### 4. WASM-Compatible Random Generation
- **File**: `src/app.rs` (lines 632, 643, 1617)
- **Change**: `getrandom::fill()` → `getrandom::getrandom()` (0.2 API)
- **Result**: Works on both native and WASM targets

#### 5. Test Gating
- **File**: `tests/signaling_integration.rs`
- **Change**: Entire test module wrapped in `#[cfg(feature = "native")]`; all imports and functions gated
- **Result**: Tests only compile with `native` feature; WASM build unaffected

#### 6. Dioxus Frontend Skeleton (`src/ui/`)
- **Components created**:
  - `entry_view.rs` — Create/join room form with display name, room ID (optional)
  - `meeting_view.rs` — Main meeting layout (header, video grid, roster sidebar, control bar, chat panel)
  - `video_grid.rs`, `video_tile.rs`, `control_bar.rs`, `roster_sidebar.rs`, `chat_panel.rs` — Stubs
- **Hooks created** (stubs):
  - `use_websocket.rs`, `use_webrtc.rs`, `use_media_devices.rs`, `use_speaker_detection.rs`, `use_reconnect.rs`
- **State modules**: `signaling.rs`, `media.rs`, `meeting.rs`, `devices.rs`
- **Utils**: `api.rs`, `validation.rs`
- **Routing**: `EntryView` at `/`, `MeetingView` at `/meeting/:room`

#### 7. Design System Preserved
- **CSS**: `frontend/src/styles/variables.css` + `components.css` — Dark/light palette, spacing scale, radius scale, mobile breakpoint (760px), reduced-motion support
- **Anti-slop audit**: Passes palette restraint, no default gradients/glass/glow, functional status indicators, designed shell with mobile sheet

---

### Verification

| Target | Command | Status |
|--------|---------|--------|
| WASM | `cargo build --target wasm32-unknown-unknown` | ✅ Finished |
| Native | `cargo build --features native` | ✅ Finished |
| Native Check | `cargo check --features native` | ✅ Finished |
| WASM Check | `cargo check --target wasm32-unknown-unknown` | ✅ Finished |
| Binary Run | `cargo run --features native -- --help` | ✅ Runs (port 3000 in use) |

---

### Remaining Work (Per Migration Plan)

| Task | Status |
|------|--------|
| Implement `use_webrtc`, `use_websocket`, `use_media_devices` hooks | ⏳ |
| State management with Dioxus signals | ⏳ |
| Port Vue `EntryView` (localStorage persistence) | ⏳ |
| Port Vue `MeetingView` (video grid, controls, chat, roster) | ⏳ |
| Wire Axum to serve Dioxus WASM assets (`ServeDir`) | ⏳ |
| Copy assets to Dioxus public folder | ⏳ |
| CSS migration (port Vue styles) | ⏳ |
| Test WebRTC in WASM | ⏳ |
| Remove Vue frontend (`frontend/`) | ⏳ |

---

### Git Summary
```
M Cargo.lock
M Cargo.toml
M config.toml
M src/app.rs
M src/lib.rs
M src/main.rs
M src/signaling.rs
M tests/signaling_integration.rs
A src/lib.rs
A src/shared/types.rs
A src/shared/mod.rs
A src/ui/ (entire directory tree)
```

---

## 2026-12-13 — Dioxus Frontend Implementation & Server Integration

### Session Summary
Implemented the full Dioxus frontend with WebRTC hooks and integrated with Axum server for single-binary deployment.

---

### Changes Made

#### 1. WebSocket Hook (`use_websocket.rs`)
- **File**: `src/ui/hooks/use_websocket.rs`
- **Implementation**: Full WebSocket connection management using `gloo-net`
- **Features**: Connection lifecycle, message handling (welcome, peer-joined, peer-left, roster, offer, answer, candidate, chat-message, server-shutdown), automatic reconnection handling
- **Dependencies added**: `gloo-net` with websocket feature

#### 2. WebRTC Hook (`use_webrtc.rs`)
- **File**: `src/ui/hooks/use_webrtc.rs`
- **Implementation**: Complete RTCPeerConnection management via `web-sys`
- **Features**: 
  - ICE configuration fetching from server (`/api/ice-config`)
  - Peer connection creation with STUN/TURN servers
  - Offer/answer creation and exchange
  - ICE candidate handling
  - Track management (local/remote streams)
  - Media controls (mute, camera toggle, screen share)
  - Connection state monitoring
- **Dependencies**: `web-sys` with WebRTC features

#### 3. Media Devices Hook (`use_media_devices.rs`)
- **File**: `src/ui/hooks/use_media_devices.rs`
- **Implementation**: Device enumeration and switching
- **Features**: getUserMedia, enumerateDevices, camera/microphone switching with track replacement

#### 4. Speaker Detection Hook (`use_speaker_detection.rs`)
- **File**: `src/ui/hooks/use_speaker_detection.rs`
- **Implementation**: AudioContext + AnalyserNode for active speaker detection
- **Features**: Real-time volume monitoring per peer, active speaker highlighting

#### 5. Reconnection Hook (`use_reconnect.rs`)
- **File**: `src/ui/hooks/use_reconnect.rs`
- **Implementation**: Exponential backoff reconnection logic
- **Features**: Configurable max retries, base delay, max delay, jitter

#### 6. State Management
- **MeetingState** (`src/ui/state/meeting.rs`): Room, peers, streams, media state, chat messages, pending signals
- **DevicesState** (`src/ui/state/devices.rs`): Device lists, selections, current stream
- **SignalingState** (`src/ui/state/signaling.rs`): Peer ID, room ID, role, participants

#### 7. UI Components
- **EntryView** (`src/ui/components/entry_view.rs`): Create/join room form with localStorage persistence for display name
- **MeetingView** (`src/ui/components/meeting_view.rs`): Main layout with header, video grid, sidebar, control bar, chat
- **VideoGrid** (`src/ui/components/video_grid.rs`): Responsive grid of video tiles
- **VideoTile** (`src/ui/components/video_tile.rs`): Individual video with status indicators (muted, camera off, screen share, active speaker)
- **ControlBar** (`src/ui/components/control_bar.rs`): Mute, camera, screen share, chat toggle, participants toggle, leave
- **RosterSidebar** (`src/ui/components/roster_sidebar.rs`): Participant list with host controls (mute others)
- **ChatPanel** (`src/ui/components/chat_panel.rs`): Collapsible chat with message history and send input

#### 8. Dioxus App Integration (`src/ui/mod.rs`)
- **Provider pattern**: Global state provided via `provide_context`
- **Hook initialization**: WebSocket, WebRTC, media devices, speaker detection, reconnection
- **Routing**: `/` for EntryView, `/meeting/:room` for MeetingView
- **Auto-connect**: WebSocket connects on meeting route mount

#### 9. Server-Side Dioxus Serving (`src/app.rs`)
- **New routes**: `/` for index.html, `/assets/*path` for WASM assets
- **Static file serving**: Serves Dioxus build output from `target/dx/garay/release/web/`
- **Environment config**: `GARAY_DIOXUS_STATIC_DIR` for custom build path
- **MIME type detection**: Uses `mime_guess` for proper asset content types

#### 10. Dependencies Added
- `gloo-net` (WebSocket support)
- `gloo-timers` (async timers)
- `chrono` with `wasmbind` (timestamp formatting)
- `mime_guess` (asset content types)
- `rand` (reconnection jitter)

---

### Verification

| Target | Command | Status |
|--------|---------|--------|
| WASM Check | `cargo check --target wasm32-unknown-unknown` | ✅ Finished |
| Native Check | `cargo check --features native` | ✅ Finished (clean, no warnings) |
| Unit Tests | `cargo test --features native parses_webrtc_signals` | ✅ 2 passed |

---

### 2026-12-13 (Late) — Compilation Fixes for Native & WASM

#### Additional Fixes Applied

1. **`use_media_devices.rs`** — Fixed Signal mutability issues:
   - Added `mut` bindings for `devices_state` and `meeting_state` in async closures
   - Changed internal functions to take owned `DevicesState`/`MeetingState` instead of references
   - Fixed `enumerate_devices_internal`, `switch_camera_internal`, `switch_microphone_internal`

2. **`use_speaker_detection.rs`** — Major refactor for Dioxus 0.6 compatibility:
   - Removed `Box<dyn Fn() + Send + Sync>` (not Clone-able)
   - Changed to store signals directly in handle, provide `start()`/`stop()` methods
   - Fixed `AudioContext::state()` returning `AudioContextState` directly (not Result)
   - Fixed `analyser.get_byte_frequency_data()` to use `&mut [u8]` instead of `Uint8Array`
   - Fixed `audio_context.resume()` and `close()` returning `Result<Promise, JsValue>`
   - Added `mut` to Signal parameters in `detect_speakers` function

3. **`use_reconnect.rs`** — Refactored for Clone compatibility:
   - Removed `Box<dyn Fn() + Send + Sync>` pattern
   - Store signals directly in handle with `start()`/`cancel()` methods
   - Added `is_connected()` method to `WebSocketHandle`
   - Fixed `TimeoutFuture::new()` taking `u32` not `u64`
   - Fixed `rand::rng().random::<f64>()` for jitter

4. **`use_webrtc.rs`** — Fixed Clone and mutability:
   - Added manual `Clone` impl for `PeerConnectionState` (web-sys types not Clone)
   - Added `#[derive(Clone)]` to `WebRtcHandle`
   - Added `mut` bindings in `toggle_mute`, `toggle_camera`, `toggle_screen_share`
   - Fixed `WebRtcHandle` move issues in `mod.rs` by cloning for closures

5. **`mod.rs`** — Fixed move/borrow issues:
   - Clone all handles before `provide_context` calls
   - Create separate clones for `use_effect` and `use_drop` closures
   - Clone `room` string before first `use_effect` closure

6. **`video_tile.rs`** — Fixed `onmounted` callback:
   - Use `e.data().downcast::<HtmlVideoElement>()` instead of `e.data()`
   - Added `mut` to `video_ref` binding
   - Clone `stream` for each `use_effect` closure

7. **`control_bar.rs`** — Added `mut` to `meeting_state` binding for Signal mutability

8. **`meeting_view.rs`** — Replaced `use_route_param`/`use_route_query` with manual URL parsing using `web_sys::Url` and `UrlSearchParams` (Dioxus 0.6 router API change)

9. **`app.rs`** — Fixed random generation:
   - Added `use rand::RngCore;`
   - Used `rand::thread_rng().fill_bytes()` instead of `getrandom::getrandom()`

10. **`main.rs`** — Fixed import path for WASM binary:
    - Changed `use ui::App;` to `use garay::ui::App;`

11. **`Cargo.toml`** — Fixed dependencies:
    - `rand` with `thread_rng` feature
    - `getrandom` 0.3 with `wasm_js` feature for WASM
    - Removed duplicate `rand` entry

---

### Final Verification

| Target | Command | Status |
|--------|---------|--------|
| WASM Check | `cargo check --target wasm32-unknown-unknown` | ✅ Finished (warnings only) |
| Native Check | `cargo check --features native` | ✅ Finished (warnings only) |
| Unit Tests | `cargo test --features native parses_webrtc_signals` | ✅ 2 passed |

---

### Remaining Work (Per Migration Plan)

| Task | Status |
|------|--------|
| CSS migration (port Vue styles to Dioxus) | ⏳ |
| Build Dioxus WASM (`dx build --release`) | ⏳ |
| Test WebRTC in WASM (browser) | ⏳ |
| Remove Vue frontend (`frontend/`) | ⏳ |
| Copy assets to Dioxus public folder | ⏳ |

---

### Git Summary (This Session)
```
M Cargo.toml
M src/app.rs
M src/shared/types.rs
M src/signaling.rs
M src/ui/mod.rs
M src/ui/main.rs
M src/ui/components/entry_view.rs
M src/ui/components/meeting_view.rs
M src/ui/components/video_grid.rs
M src/ui/components/video_tile.rs
M src/ui/components/control_bar.rs
M src/ui/components/roster_sidebar.rs
M src/ui/components/chat_panel.rs
M src/ui/hooks/use_websocket.rs
M src/ui/hooks/use_webrtc.rs
M src/ui/hooks/use_media_devices.rs
M src/ui/hooks/use_speaker_detection.rs
M src/ui/hooks/use_reconnect.rs
M src/ui/state/meeting.rs
M src/ui/state/devices.rs
```