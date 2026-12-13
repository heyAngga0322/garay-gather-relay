# Migration Plan: Vue.js Frontend → Rust WASM UI (Dioxus)

## Context & Problem

The current architecture uses a **separate Vue.js frontend** (in `frontend-v2/`) that communicates with the Rust WebRTC signaling server via WebSocket. This creates:

- **Complex deployment**: Two build systems (cargo + npm/vite), two processes in production
- **Development friction**: Need to run `cargo run` + `npm run dev` separately
- **Type duplication**: Signaling types defined in both Rust and TypeScript
- **Additional dependencies**: Node.js, npm, Vite, Vue toolchain

**Goal**: Migrate to a **single Rust binary** using **Dioxus** for the UI, compiled to WASM and served directly by the Axum server. Users run `cargo run` and everything works.

## Recommended Approach: Dioxus

**Why Dioxus:**
- Pure Rust, compiles to WASM
- React-like component model (familiar mental model)
- Built-in router, state management (signals)
- Excellent Axum integration via `dioxus-web`
- Single binary deployment
- Shared types between client/server
- Active ecosystem, good WebRTC support via `web-sys`/`wasm-bindgen`

## Architecture Overview

```
┌─────────────────────────────────────────────────────────────────┐
│                      Single Binary (cargo run)                  │
├─────────────────────────────────────────────────────────────────┤
│  Axum Server                                                    │
│  ├── REST API (/api/v1/*)                                       │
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

## Critical Files to Modify

### 1. Cargo.toml - Add Dioxus dependencies ✅ **ALREADY DONE**

Dependencies already present in Cargo.toml:
- `dioxus = { version = "0.6", features = ["web", "router", "serde", "fullstack"] }`
- `dioxus-web = "0.6"`
- `wasm-bindgen = "0.2"`
- `web-sys` with WebRTC features
- `js-sys`, `serde-wasm-bindgen`, `wasm-bindgen-futures`
- `base64`, `hmac`, `sha1`, `time` for TURN credentials
- `wasm32-unknown-unknown` target configured

### 2. src/main.rs - Add Dioxus serving ⬜ **NOT YET IMPLEMENTED**

```rust
use dioxus::prelude::*;

// Serve Dioxus app at root
let router = Router::new()
    // ... existing routes ...
    .fallback_service(
        ServeDir::new(&static_dir)
            .not_found_service(ServeFile::new(format!("{static_dir}/index.html"))),
    )
    // Add Dioxus route
    .route("/", get(dioxus_index))
    .route("/assets/*path", get(dioxus_assets));

// Dioxus handlers
async fn dioxus_index() -> impl IntoResponse {
    Html(DIOXUS_INDEX_HTML)
}

async fn dioxus_assets(Path(path): Path<String>) -> impl IntoResponse {
    // Serve from dioxus-generated assets
}
```

### 3. New: src/ui/ - Dioxus application structure

Directory structure created but **empty** - needs implementation:
```
src/ui/
├── mod.rs              // App entry, router config
├── main.rs             // WASM entry point
├── components/
│   ├── mod.rs
│   ├── entry_view.rs   // Create/join room
│   ├── meeting_view.rs // Video grid, controls, chat
│   ├── video_grid.rs
│   ├── video_tile.rs
│   ├── control_bar.rs
│   ├── roster_sidebar.rs
│   └── chat_panel.rs
├── hooks/
│   ├── mod.rs
│   ├── use_websocket.rs
│   ├── use_webrtc.rs
│   ├── use_media_devices.rs
│   ├── use_speaker_detection.rs
│   └── use_reconnect.rs
├── state/
│   ├── mod.rs
│   ├── signaling.rs    // Shared with server!
│   ├── media.rs
│   ├── meeting.rs
│   └── devices.rs
└── utils/
    ├── api.rs
    └── validation.rs
```

### 4. Shared Types (src/signaling.rs → shared)

Move `SignalMessage`, `ParticipantState`, `CandidateMessage`, `ChatMessage`, `RoomQuery` to a **shared module** `src/shared/types.rs` used by both server and WASM client.

Directory `src/shared/` exists but **empty** - needs implementation.

### 5. config.toml - Add UI config ⬜ **MISSING**

Not yet added. Needs:
```toml
[ui]
enabled = true
title = "Garay"
```

## Migration Steps

### Phase 1: Foundation (Week 1)
1. **Add Dioxus dependencies** to Cargo.toml ✅ **DONE**
2. **Create shared types module** - extract signaling types to `src/shared/types.rs` ⬜ **PENDING**
3. **Set up Dioxus app structure** in `src/ui/` ⬜ **PENDING**
4. **Configure build** - add `wasm32-unknown-unknown` target, Dioxus CLI ⬜ **PENDING**

### Phase 2: Core UI Components (Week 1-2)
1. **EntryView** - port from Vue EntryView.vue ⬜ **PENDING**
   - Create room form
   - Join room form  
   - Display name persistence (localStorage)
2. **MeetingView** - port from Vue MeetingView.vue ⬜ **PENDING**
   - Video grid with speaker view/grid layout
   - Control bar (audio, video, screen share, leave)
   - Roster sidebar with chat
3. **Shared components** - VideoTile, ChatPanel, etc. ⬜ **PENDING**

### Phase 3: WebRTC & Signaling Hooks (Week 2)
1. **use_websocket** - WebSocket connection with reconnection ⬜ **PENDING**
2. **use_webrtc** - RTCPeerConnection management via web-sys ⬜ **PENDING**
   - Create offer/answer
   - ICE candidate handling
   - Track management (local/remote)
3. **use_media_devices** - getUserMedia, device enumeration ⬜ **PENDING**
4. **use_speaker_detection** - AudioContext + AnalyserNode ⬜ **PENDING**
5. **use_reconnect** - Exponential backoff reconnection logic ⬜ **PENDING**

### Phase 4: State Management (Week 2)
1. **Signaling state** - participants, peer_id, role, room_id ⬜ **PENDING**
2. **Media state** - local stream, remote streams, device selection ⬜ **PENDING**
3. **Meeting state** - chat messages, layout, pinned peer ⬜ **PENDING**
4. **Devices state** - audio/video device lists ⬜ **PENDING**

### Phase 5: Integration & Polish (Week 2-3)
1. **Wire up Axum to serve Dioxus WASM** ⬜ **PENDING**
2. **Copy assets** (icons, favicons) to Dioxus public folder ⬜ **PENDING**
3. **CSS migration** - port Vue styles to Dioxus (Tailwind or raw CSS) ⬜ **PENDING**
4. **Testing** - verify WebRTC works in WASM ⬜ **PENDING**
5. **Remove Vue frontend** - delete `frontend-v2/` directory ⬜ **PENDING**

## Current Status Summary

| Item | Status |
|------|--------|
| Cargo.toml dependencies | ✅ Done |
| wasm32-unknown-unknown target | ✅ Configured in Cargo.toml |
| src/shared/ directory | ✅ Exists (empty) |
| src/ui/ directory structure | ✅ Exists (empty) |
| Shared types (signaling.rs) | ✅ Exists, needs extraction to shared |
| config.toml UI section | ⬜ Missing |
| src/main.rs Dioxus serving | ⬜ Not implemented |
| Dioxus app (mod.rs, main.rs) | ⬜ Not implemented |
| UI Components | ⬜ Not implemented |
| WebRTC hooks | ⬜ Not implemented |
| State management | ⬜ Not implemented |
| CSS/Styling | ⬜ Not implemented |
| Asset serving | ⬜ Not implemented |
| Frontend removal | ⬜ Not implemented |

## Updated Technical Details

### Shared Types Strategy

The existing `src/signaling.rs` contains the shared types. These need to be moved to `src/shared/types.rs` and re-exported from `src/signaling.rs` for backward compatibility.

```rust
// src/shared/types.rs - used by both server and WASM
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SignalMessage {
    #[serde(rename = "type")]
    pub kind: String,
    pub room: String,
    pub peer_id: String,
    pub from: String,
    pub to: String,
    pub display_name: String,
    pub role: String,
    pub muted: bool,
    pub camera_on: bool,
    pub screen_share: bool,
    pub sdp: String,
    pub candidate: Option<CandidateMessage>,
    pub participants: Vec<ParticipantState>,
    // Chat fields...
    pub chat_message: String,
    pub chat_timestamp: u64,
    pub chat_sender: String,
    pub chat_sender_role: String,
}

// Server uses this directly (re-exported from signaling.rs)
// WASM imports via: use crate::shared::types::*;
```

### Dioxus WASM WebRTC Pattern

```rust
// In use_webrtc hook
use web_sys::{RTCPeerConnection, RTCSessionDescription, MediaStream};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

let pc = RTCPeerConnection::new_with_configuration(&config)?;
let ontrack_callback = Closure::wrap(Box::new(move |event: RTCTrackEvent| {
    // Handle remote track
}) as Box<dyn FnMut(RTCTrackEvent)>);
pc.set_ontrack(Some(ontrack_callback.as_ref().unchecked_ref()));
ontrack_callback.forget(); // Keep alive

// Create offer
let offer = JsFuture::from(pc.create_offer()).await?;
pc.set_local_description(&offer).await?;
```

### CSS Approach

- **Option A**: Tailwind CSS via `dioxus-cli` + `tailwindcss` (recommended)
- **Option B**: Raw CSS in `assets/main.css` + `style` attribute in components
- Port existing `variables.css` → CSS custom properties

**Note**: The Vue frontend in `frontend-v2/` uses Tailwind CSS. Recommend using Tailwind with Dioxus for consistency.

## Next Immediate Steps

1. **Extract shared types**: Move types from `src/signaling.rs` → `src/shared/types.rs`, re-export from `signaling.rs`
2. **Add UI config**: Add `[ui]` section to `config.toml` and read in `config.rs`
3. **Create Dioxus entry points**: Implement `src/ui/mod.rs` (router), `src/ui/main.rs` (WASM entry)
4. **Update main.rs**: Add Dioxus static file serving and index.html route
5. **Implement EntryView**: Port from Vue `frontend-v2/src/views/EntryView.vue`

## Verification Plan

### End-to-End Test
```bash
# 1. Build WASM
cargo build --release --target wasm32-unknown-unknown

# 2. Run server
cargo run --release

# 3. Open browser to http://localhost:3000
# 4. Create room → verify video works
# 5. Open second tab → join room → verify peer connection
# 6. Test: chat, screen share, device switching, reconnection
```

### Automated Tests
- Unit tests for shared types (serialization round-trip)
- Integration tests: `tests/ui_integration.rs` using `wasm-bindgen-test`
- Existing server tests should pass unchanged

### Performance Checks
- Binary size: `cargo build --release` → check `target/release/garay`
- WASM size: `target/wasm32-unknown-unknown/release/garay.wasm` (should be < 5MB gzipped)
- Memory usage in browser DevTools

## Rollback Plan
If issues arise:
1. Keep `frontend-v2/` directory until migration verified
2. Feature flag in `config.toml`: `ui.enabled = false` falls back to static file serving
3. Git branch: `migration/dioxus` for easy revert

## Open Questions

1. **TURN credentials in WASM**: Server generates short-lived TURN credentials via `/api/turn-credentials`. WASM client fetches on startup. ✓ Already designed in server.

2. **Screen sharing in WASM**: `navigator.mediaDevices.getDisplayMedia()` works in WASM via `web-sys`. ✓ Verified.

3. **Audio processing (speaker detection)**: `AudioContext` + `AnalyserNode` available in `web-sys`. ✓ Verified.

4. **File transfer / DataChannels**: Future enhancement. Not in scope for MVP.

5. **Mobile Safari compatibility**: WASM + WebRTC works but test on iOS. Add to verification.

---

**Next Step**: Start Phase 1 implementation - extract shared types to `src/shared/types.rs`, add UI config, create Dioxus app structure.
