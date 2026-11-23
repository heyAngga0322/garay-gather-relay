# Vue.js Migration Plan for Garay

## Executive Summary

Migrate the embedded HTML/JS in `src/ui.rs` (~1,250 lines) to a standalone Vue 3 + TypeScript + Vite application. The Rust backend remains the signaling/media server; the Vue app becomes a separate frontend served statically (or proxied in dev).

---

## Current Architecture Analysis

### What Exists Today (`src/ui.rs`)
- **Single-file embedded HTML** with `<style>`, `<body>`, and ~950 lines of vanilla JS
- **State management**: Global variables (`participants`, `remoteMedia`, `currentRoom`, etc.)
- **WebSocket signaling**: Direct `WebSocket` + manual message queue (`signalQueue`)
- **WebRTC**: Single `RTCPeerConnection` per session, SFU via server relay
- **Media handling**: `getUserMedia`, `getDisplayMedia`, device switching, speaker detection
- **UI features**:
  - Entry form (create/join room)
  - Meeting view: video grid, speaker layout, pinned tiles
  - Roster sidebar with participant state
  - Chat panel (toggle, unread badge, history)
  - Controls: mic/cam toggle, screen share, device pickers, layout switch
  - Reconnect logic with exponential backoff
  - Peer connection rebuild on degradation

### Signaling Contract (Must Preserve)
| Message Type | Direction | Key Fields |
|---|---|---|
| `welcome` | S→C | `peer_id`, `role`, `participants[]` |
| `roster` | S→C | `participants[]` |
| `peer-joined` | S→C | `peer_id`, `display_name`, `role`, `muted`, `camera_on`, `screen_share` |
| `peer-left` | S→C | `peer_id`, `display_name` |
| `offer` / `answer` | C↔S (targeted) | `sdp`, `to` |
| `candidate` | C↔S (targeted) | `candidate`, `to` |
| `state` | C→S | `display_name`, `muted`, `camera_on`, `screen_share` |
| `chat` | C→S | `chat_message` |
| `chat-message` | S→C | `chat_message`, `chat_sender`, `chat_sender_role`, `chat_timestamp` |
| `relay-error` / `error` | S→C | `sdp` (error text) |

### Server Endpoints (Must Preserve)
- `GET /` → serves UI (will change to static file or proxy)
- `GET /health`, `/ready`, `/live`, `/metrics` — keep
- `POST /api/meeting` — create room, returns `{room_id, invite_url, host_ticket}`
- `POST /api/meeting/:room/ticket` — guest ticket
- `GET /api/ice-config` — STUN/TURN config
- `GET /ws?room=X&ticket=Y&display_name=Z` — signaling WebSocket

---

## Migration Strategy

### Phase 1: Project Setup & Foundation (Week 1)

#### 1.1 Initialize Vue 3 + TypeScript + Vite Project (with Bun)
```bash
# Create in /frontend (sibling to Rust project) or /web
bun create vite@latest garay-web -- --template vue-ts
cd garay-web
bun install
```

#### 1.2 Core Dependencies (package.json)
```json
{
  "dependencies": {
    "vue": "^3.4",
    "vue-router": "^4.3",
    "pinia": "^2.1",
    "@vueuse/core": "^10.9",
    "uuid": "^9.0"
  },
  "devDependencies": {
    "@types/uuid": "^9.0",
    "vitest": "^1.4",
    "@vue/test-utils": "^2.4",
    "jsdom": "^24.0",
    "playwright": "^1.43"
  }
}
```
> **Bun note**: Use `bun add <pkg>` / `bun add -D <pkg>` instead of `npm install`. Bun's `package.json` format is identical; lockfile is `bun.lockb`.

#### 1.3 Project Structure
```
frontend/
├── src/
│   ├── main.ts                 # App bootstrap
│   ├── App.vue                 # Root component
│   ├── router/
│   │   └── index.ts            # Routes: /, /meeting/:room
│   ├── stores/
│   │   ├── signaling.ts        # WebSocket + signaling state
│   │   ├── media.ts            # WebRTC + local/remote media
│   │   ├── meeting.ts          # Room, roster, chat, UI state
│   │   └── devices.ts          # Device enumeration/selection
│   ├── components/
│   │   ├── EntryView.vue       # Create/join form
│   │   ├── MeetingView.vue     # Main meeting UI
│   │   ├── VideoGrid.vue       # Grid/speaker layout
│   │   ├── VideoTile.vue       # Individual video + pin
│   │   ├── RosterSidebar.vue   # Participants + chat toggle
│   │   ├── ChatPanel.vue       # Chat messages + input
│   │   ├── ControlBar.vue      # Mic/cam/screen/layout/leave
│   │   ├── DevicePickers.vue   # Mic/camera selects
│   │   └── LayoutSwitcher.vue  # Grid/Speaker buttons
│   ├── composables/
│   │   ├── useWebSocket.ts     # WS connection + reconnect
│   │   ├── useWebRTC.ts        # PeerConnection + negotiation
│   │   ├── useMediaDevices.ts  # getUserMedia + device switching
│   │   ├── useSpeakerDetection.ts # AudioContext analyzer
│   │   └── useReconnect.ts     # Exponential backoff
│   ├── types/
│   │   ├── signaling.ts        # SignalMessage, ParticipantState, etc.
│   │   ├── media.ts            # Track/stream types
│   │   └── meeting.ts          # Room, ticket, config types
│   ├── utils/
│   │   ├── api.ts              # HTTP helpers (create meeting, ticket)
│   │   ├── storage.ts          # localStorage/sessionStorage wrappers
│   │   └── validation.ts       # Input sanitization
│   ├── styles/
│   │   ├── variables.css       # CSS custom properties (port from ui.rs)
│   │   ├── global.css          # Reset, base, accessibility
│   │   └── components.css      # Component-scoped styles
│   └── assets/
│       └── (icons, fonts if any)
├── public/                     # Static assets (favicon, etc.)
├── tests/
│   ├── unit/                   # Vitest unit tests
│   ├── integration/            # Component integration tests
│   └── e2e/                    # Playwright browser tests
├── index.html
├── vite.config.ts
├── tsconfig.json
├── package.json
└── README.md
```

#### 1.4 Port Design System (CSS Variables)
Extract from `ui.rs` `:root` block:
```css
/* frontend/src/styles/variables.css */
:root {
  --page: #101513;
  --surface: #1a211e;
  --surface-raised: #242d29;
  --surface-soft: #303b35;
  --line: #3a4740;
  --ink: #f1f5f0;
  --muted: #aab8ae;
  --accent: #bce36a;
  --accent-ink: #19220e;
  --danger: #ff887b;
  --focus: #f5dc82;
  --font-family: "Trebuchet MS", "Segoe UI", system-ui, sans-serif;
}
@media (prefers-color-scheme: light) {
  /* Define light overrides if needed */
}
```

#### 1.5 TypeScript Types (Mirror Rust `signaling.rs`)
```typescript
// frontend/src/types/signaling.ts
export type SignalKind =
  | 'welcome' | 'roster' | 'peer-joined' | 'peer-left'
  | 'offer' | 'answer' | 'candidate'
  | 'state' | 'participant-state'
  | 'chat' | 'chat-message'
  | 'relay-error' | 'error';

export interface CandidateMessage {
  candidate: string;
  sdpMid?: string;
  sdpMLineIndex?: number;
}

export interface ParticipantState {
  peer_id: string;
  display_name: string;
  role: 'host' | 'guest';
  muted: boolean;
  camera_on: boolean;
  screen_share: boolean;
  admitted: boolean;
  connected: boolean;
}

export interface SignalMessage {
  type: SignalKind;
  room: string;
  peer_id: string;
  from: string;
  to: string;
  display_name: string;
  role: string;
  muted: boolean;
  camera_on: boolean;
  screen_share: boolean;
  sdp: string;
  candidate?: CandidateMessage;
  participants: ParticipantState[];
  chat_message: string;
  chat_timestamp: number;
  chat_sender: string;
  chat_sender_role: string;
}

export interface RoomQuery {
  room?: string;
  ticket?: string;
  display_name?: string;
}

export interface ChatMessage {
  id: string;
  sender_id: string;
  sender_name: string;
  sender_role: string;
  content: string;
  timestamp: number;
}
```

---

### Phase 2: Core Composables & Stores (Week 1-2)

#### 2.1 `useWebSocket` Composable
- Single WebSocket connection lifecycle
- Auto-reconnect with exponential backoff (max 5 attempts, 500ms → 8s)
- Message queue (`signalQueue` equivalent) for ordered processing
- Event emitters for: `open`, `message`, `close`, `error`, `reconnecting`, `reconnected`

```typescript
// frontend/src/composables/useWebSocket.ts
export function useWebSocket(url: string) {
  const ws = ref<WebSocket | null>(null);
  const status = ref<'connecting' | 'open' | 'closed' | 'error'>('connecting');
  const messageQueue = Promise.resolve();
  
  const connect = () => { /* ... */ };
  const send = (msg: object) => { /* ... */ };
  const disconnect = () => { /* ... */ };
  
  return { ws, status, connect, send, disconnect, onMessage };
}
```

#### 2.2 `useWebRTC` Composable
- Single `RTCPeerConnection` management
- ICE candidate handling (local + remote)
- Offer/answer creation and application
- Track replacement (camera ↔ screen share)
- Connection state monitoring → triggers rebuild
- Expose: `localStream`, `remoteStreams` (Map<peerId, MediaStream>), `createOffer`, `createAnswer`, `addIceCandidate`, `replaceVideoTrack`

#### 2.3 `useMediaDevices` Composable
- `enumerateDevices()` → audio/video inputs
- `getUserMedia(constraints)` → local stream
- Device switching with track replacement
- Permissions handling + fallback

#### 2.4 `useSpeakerDetection` Composable
- `AudioContext` + `AnalyserNode` per remote stream
- `requestAnimationFrame` loop computing RMS levels
- Emits `activeSpeakerChanged(peerId | null)`

#### 2.5 Pinia Stores
| Store | Responsibility |
|---|---|
| `signaling` | WS connection, message handlers, peer ID, role |
| `media` | Local/remote streams, devices, speaker detection |
| `meeting` | Room ID, roster, chat history, UI state (layout, pinned, chat open) |
| `devices` | Available devices, selected device IDs |

---

### Phase 3: UI Components (Week 2-3)

#### 3.1 Component Hierarchy
```
App.vue
├── RouterView
│   ├── EntryView.vue (path: '/')
│   │   ├── EntryForm (name, room/invite)
│   │   └── EntryActions (Create/Join buttons)
│   └── MeetingView.vue (path: '/meeting/:room')
│       ├── MeetingHeader (title, room code, copy invite)
│       ├── Workspace (grid)
│       │   ├── VideoGrid.vue
│       │   │   └── VideoTile.vue (v-for participants)
│       └── RosterSidebar.vue
│           ├── ParticipantList
│           └── ChatPanel.vue (collapsible)
│               ├── ChatMessages
│               └── ChatInputForm
│       └── ControlBar.vue
│           ├── MediaToggles (mic, cam, screen)
│           ├── DevicePickers
│           ├── LayoutSwitcher
│           └── LeaveButton
```

#### 3.2 Key Component Details

**VideoTile.vue**
```vue
<script setup lang="ts">
interface Props {
  peerId: string;
  isLocal: boolean;
  stream: MediaStream | null;
  name: string;
  state: { muted: boolean; cameraOn: boolean; screenShare: boolean };
  pinned: boolean;
  speaking: boolean;
  featured: boolean;
  onPin: (peerId: string) => void;
}
</script>
<template>
  <article class="tile" :class="{ 'is-pinned': pinned, 'is-speaking': speaking, 'is-featured': featured }" :data-peer-id="peerId">
    <video :src-object="stream" autoplay playsinline :muted="isLocal" :class="{ mirror: isLocal }" />
    <div class="tile-info">
      <span class="tile-name">{{ name }}{{ isLocal ? ' (you)' : '' }}</span>
      <span class="tile-state">{{ stateLabels }}</span>
      <button class="pin-button" @click="onPin(peerId)" :aria-pressed="pinned">{{ pinned ? 'Unpin' : 'Pin' }}</button>
    </div>
  </article>
</template>
```

**VideoGrid.vue** — CSS Grid with `grid-template-columns: repeat(auto-fit, minmax(320px, 1fr))`; speaker layout hides non-featured tiles.

**ChatPanel.vue** — Virtualized list for history (100 messages max), auto-scroll, unread badge when collapsed.

---

### Phase 4: Integration & Feature Parity (Week 3-4)

#### 4.1 Signaling Flow Implementation
1. **EntryView**: User enters name + room/invite → calls API → gets ticket → navigates to `/meeting/:room?ticket=X`
2. **MeetingView** `onMounted`:
   - Parse `ticket` + `room` from query
   - Connect WS: `ws://host/ws?room=X&ticket=Y&display_name=Z`
   - On `welcome`: store `peer_id`, `role`, initialize WebRTC, create offer
   - On `roster`/`peer-joined`: update roster store
   - On `offer`/`answer`/`candidate`: delegate to `useWebRTC`
   - On `state`: update participant in roster
   - On `chat-message`: append to chat store
   - On `peer-left`: remove from roster + cleanup media

#### 4.2 Media Negotiation
- Smallest `peer_id` creates offer (matching current logic)
- Track replacement for screen share (preserve audio track)
- ICE restart on connection failure → `rebuildPeerConnection()`

#### 4.3 Reconnect & Recovery
- `useReconnect` composable: on WS close/error → fetch fresh ticket → reconnect WS → rebuild PeerConnection → renegotiate
- Preserve local media tracks across reconnect
- Clear remote streams on full reconnect

#### 4.4 Chat Feature
- Send: `type: 'chat', chat_message: string`
- Receive: `type: 'chat-message'` with sender metadata
- History: bounded to 100 messages (server-enforced)
- Unread count when panel closed

---

### Phase 5: Dev/Prod Integration (Week 4)

#### 5.1 Development Proxy (Vite + Bun)
```typescript
// vite.config.ts
export default defineConfig({
  server: {
    port: 5173,
    proxy: {
      '/api': 'http://localhost:3000',
      '/ws': { target: 'ws://localhost:3000', ws: true },
      '/health': 'http://localhost:3000',
      '/ready': 'http://localhost:3000',
      '/live': 'http://localhost:3000',
      '/metrics': 'http://localhost:3000',
    }
  },
  build: { outDir: '../garay/web' } // Output to Rust static dir
})
```
> **Bun note**: Run via `bun run dev` (uses `vite` from dependencies). Bun's `vite` integration works out of the box.

#### 5.2 Rust Static File Serving
```rust
// In app.rs create_app()
let app = Router::new()
    .route("/", get(index)) // Keep for health/spa fallback
    .nest_service("/assets", ServeDir::new("web/assets"))
    .fallback(ServeFile::new("web/index.html")); // SPA fallback
```
- `cargo run` builds Rust; `npm run build` outputs to `web/`; server serves `web/index.html` for all non-API routes.

#### 5.3 Environment Configuration
- `.env.development` → `VITE_API_BASE=http://localhost:3000`
- `.env.production` → `VITE_API_BASE=` (relative)

---

### Phase 6: Testing & Validation (Week 4-5)

#### 6.1 Unit Tests (Vitest)
- Stores: signaling, media, meeting, devices
- Composables: useWebSocket, useWebRTC, useMediaDevices, useSpeakerDetection, useReconnect
- Utils: API helpers, validation, storage

#### 6.2 Component Tests (@vue/test-utils)
- EntryView: form validation, create/join flows
- VideoTile: pin, featured, state labels
- ChatPanel: send/receive, unread badge, scroll
- ControlBar: toggles, device pickers, layout switch

#### 6.3 E2E Tests (Playwright)
- Port existing browser tests from `tests/`
- 4-participant all-publishers flow
- Reconnect recovery
- Screen share toggle
- Device switching
- Chat send/receive
- Layout switch (grid/speaker)
- Pin/unpin

#### 6.4 Acceptance Criteria
| Feature | Current | Target |
|---|---|---|
| Create/join room | ✅ | ✅ |
| Video/audio | ✅ | ✅ |
| Screen share | ✅ | ✅ |
| Device switching | ✅ | ✅ |
| Grid/speaker layout | ✅ | ✅ |
| Pin participant | ✅ | ✅ |
| Chat | ✅ | ✅ |
| Reconnect (5 attempts) | ✅ | ✅ |
| Peer rebuild on degradation | ✅ | ✅ |
| Roster sync | ✅ | ✅ |
| Host/guest roles | ✅ | ✅ |
| Room capacity (4) | ✅ | ✅ |
| Ticket auth (single-use) | ✅ | ✅ |
| Origin allowlist | ✅ | ✅ |
| 4-peer acceptance test | ✅ | ✅ |

---

### Phase 7: Cleanup & Documentation (Week 5)

#### 7.1 Remove Embedded UI
- Delete `src/ui.rs` (~1,250 lines)
- Remove `crate::ui::INDEX_HTML` reference from `app.rs`
- Update `index()` handler to serve static file or SPA fallback

#### 7.2 Update Documentation
- `README.md` → add frontend setup, dev/prod commands
- `USER_GUIDE.md` → update UI screenshots
- `OPERATIONS_RUNBOOK.md` → add frontend build step
- New `FRONTEND_ARCHITECTURE.md` → component diagram, data flow

#### 7.3 CI/CD Updates
- GitHub Actions: add `bun install --frozen-lockfile && bun run build` before `cargo build --release`
- Dockerfile: multi-stage build (Bun for frontend, Rust for backend)
  ```dockerfile
  # Stage 1: Frontend build (Bun)
  FROM oven/bun:1 AS frontend
  WORKDIR /app
  COPY frontend/package.json frontend/bun.lockb ./
  RUN bun install --frozen-lockfile
  COPY frontend/ ./
  RUN bun run build

  # Stage 2: Rust backend
  FROM rust:1.82 AS backend
  WORKDIR /app
  COPY --from=frontend /app/web ./web
  COPY . .
  RUN cargo build --release

  # Stage 3: Runtime
  FROM debian:bookworm-slim
  COPY --from=backend /app/target/release/garay /usr/local/bin/garay
  COPY --from=backend /app/web /web
  EXPOSE 3000
  CMD ["garay"]
  ```

---

## Risk Mitigation

| Risk | Impact | Mitigation |
|---|---|---|
| Signaling contract drift | High | Shared TypeScript/Rust types (codegen or manual sync); integration tests |
| WebRTC behavior differences | High | Keep `useWebRTC` logic 1:1 with current JS; test in multiple browsers |
| Reconnect race conditions | Medium | Strict state machine in `useReconnect`; integration test with forced disconnects |
| CSS visual regression | Medium | Storybook + Chromatic or pixel-diff tests |
| Performance (large DOM) | Low | Virtualized chat list; video tiles stay < 4 |
| Dev workflow complexity | Medium | Vite proxy + single `cargo run` after `npm run build` |

---

## Timeline Summary

| Week | Focus | Deliverable |
|---|---|---|
| 1 | Project setup, types, design system, composables | `frontend/` compiles, types match Rust |
| 2 | Pinia stores, core composables (WS, WebRTC, media, speaker) | Signaling + media working in isolation |
| 3 | UI components (Entry, Meeting, VideoGrid, Roster, Chat, Controls) | Feature-complete MeetingView |
| 4 | Integration, dev proxy, prod static serving, reconnect | Full app works via `cargo run` |
| 5 | Testing (unit, component, e2e), cleanup, docs | All tests pass; `ui.rs` removed |

---

## Appendix: Current JS → Vue Mapping

| Current JS (ui.rs) | Vue Target |
|---|---|
| Global vars (`participants`, `remoteMedia`, etc.) | Pinia stores (`meeting`, `media`) |
| `signalQueue` Promise chain | `useWebSocket` message queue |
| `handleSignal()` switch | `signaling` store message handlers |
| `makePeerConnection()` | `useWebRTC` composable |
| `captureLocalMedia()` / `refreshLocalMedia()` | `useMediaDevices` composable |
| `watchSpeaker()` / `sampleSpeakerLevels()` | `useSpeakerDetection` composable |
| `queueReconnect()` / `rebuildPeerConnection()` | `useReconnect` composable |
| `renderRoster()` / `updateTile()` | Reactive Vue templates |
| `handleChatMessage()` / `renderChatMessage()` | `ChatPanel` component + `meeting` store |
| DOM manipulation (`byId`, `querySelector`) | Vue refs / template bindings |
| Event listeners (`addEventListener`) | `@click`, `@submit`, `@change` |
| CSS in `<style>` | `src/styles/` + scoped component styles |

---

## Commands Reference (Bun)

```bash
# Development (two terminals)
# Terminal 1: Rust server
cargo run

# Terminal 2: Vue dev server (proxies API/WS to Rust)
cd frontend && bun run dev

# Production build
cd frontend && bun run build  # Outputs to ../web/
cargo build --release

# Run production
./target/release/garay

# Testing
cd frontend && bun run test:unit
cd frontend && bun run test:e2e
cargo test

# Dependency management
cd frontend && bun add <package>        # production
cd frontend && bun add -D <package>     # dev
cd frontend && bun upgrade              # update all
```

---

## Decision Points (Confirm Before Starting)

1. **Frontend location**: `/frontend` (sibling) vs `/web` (inside Rust repo)?
2. **Type sharing**: Manual sync vs codegen (e.g., `ts-rs` for Rust→TS)?
3. **CSS approach**: Global CSS variables + scoped component styles (current plan) vs UnoCSS/Tailwind?
4. **State management**: Pinia (current plan) vs VueUse `useStorage` + composables only?
5. **Testing**: Keep Playwright in Rust repo or move to frontend?
6. **Docker**: Multi-stage Dockerfile (Node build stage + Rust runtime)?