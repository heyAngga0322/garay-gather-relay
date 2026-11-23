# Live Chat Feature Design for Garay

## Overview

Add a real-time text chat feature to the Garay WebRTC meeting application. The chat will be integrated into the existing signaling infrastructure, allowing meeting participants to send text messages to everyone in the room.

## Architecture Decisions

### 1. Transport Layer
- **Use existing WebSocket connection** - No new connections needed
- **Piggyback on signaling channel** - Chat messages travel over the same `/ws` WebSocket used for SDP/ICE/state
- **Server-authoritative** - Server validates, timestamps, and broadcasts messages

### 2. Message Types (Add to `SignalMessage.kind`)
```
"chat"           - Client → Server: send a chat message
"chat-message"   - Server → Clients: broadcast chat message to room
"chat-history"   - Server → Client: recent messages on join (welcome payload)
```

### 3. Data Model

#### New SignalMessage fields:
```rust
// In signaling.rs - extend SignalMessage
#[serde(default)]
pub chat_message: String,      // For "chat" type: message content
#[serde(default)]
pub chat_timestamp: u64,       // Server-set timestamp (millis since epoch)
#[serde(default)]
pub chat_sender: String,       // Server-set sender display name
#[serde(default)]
pub chat_sender_role: String,  // Server-set sender role ("host" | "guest")
```

#### Chat Message structure (for history):
```rust
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ChatMessage {
    pub id: String,           // Unique message ID
    pub sender_id: String,    // peer_id of sender
    pub sender_name: String,  // Display name
    pub sender_role: String,  // "host" | "guest"
    pub content: String,      // Message text
    pub timestamp: u64,       // Milliseconds since epoch
}
```

### 4. Server-Side Storage
- **In-memory per-room message history** (bounded, e.g., last 100 messages)
- Stored in `MeetingState` alongside participants
- Cleaned up when room is deleted

### 5. Client-Side UI
- **Collapsible chat panel** in the roster sidebar (right side)
- **Message list** with sender name, timestamp, content
- **Input field** at bottom with send button/Enter key
- **Unread indicator** when panel is collapsed
- **Responsive**: stacks below video on mobile, side-by-side on desktop

---

## Implementation Plan

### Phase 1: Server Core (Rust)

#### 1.1 Extend `signaling.rs`
- Add chat-related fields to `SignalMessage`
- Add `ChatMessage` struct for history
- Add validation constants (max message length, history limit)

#### 1.2 Extend `app.rs` - `MeetingState`
- Add `chat_history: VecDeque<ChatMessage>` field
- Add `MAX_CHAT_HISTORY: usize = 100` constant
- Add `MAX_CHAT_MESSAGE_LENGTH: usize = 1000` constant

#### 1.3 Extend `app.rs` - WebSocket handler (`handle_socket`)
- Handle incoming `"chat"` message type:
  - Validate message length
  - Create `ChatMessage` with server-generated ID, timestamp, sender info
  - Append to room's `chat_history` (bounded)
  - Broadcast as `"chat-message"` to all peers in room
- On welcome: include recent chat history in welcome payload (as `participants` alternative or new field)

#### 1.4 Add metrics in `metrics.rs`
- `chat_messages_sent_total` counter
- `chat_messages_received_total` counter
- `chat_history_entries` gauge

### Phase 2: Client UI (JavaScript in `ui.rs`)

#### 2.1 HTML Structure
Add to meeting section:
```html
<div class="chat-panel" id="chatPanel" aria-label="Meeting chat">
    <div class="chat-header">
        <h3>Chat</h3>
        <button id="chatToggle" class="chat-toggle" aria-label="Toggle chat" aria-expanded="true">
            <svg>...</svg>
        </button>
    </div>
    <div class="chat-messages" id="chatMessages" role="log" aria-live="polite"></div>
    <form class="chat-input-form" id="chatForm">
        <input type="text" id="chatInput" placeholder="Type a message..." maxlength="1000" aria-label="Chat message" />
        <button type="submit" class="button" id="chatSend">Send</button>
    </form>
    <span id="chatUnread" class="chat-unread hidden" aria-live="polite"></span>
</div>
```

#### 2.2 CSS Styles
- Collapsible panel with smooth animation
- Message bubbles with sender name + timestamp
- Own messages right-aligned, others left-aligned
- Host messages with subtle indicator
- Unread badge on toggle button when collapsed
- Mobile: full-width bottom sheet; Desktop: sidebar

#### 2.3 JavaScript Logic
- `chatMessages` Map/DOM management
- `sendChatMessage(content)` → sends `{type: "chat", chat_message: content}`
- `handleSignal` cases for `"chat-message"` and `"chat-history"` (in welcome)
- Render messages with proper escaping (XSS prevention)
- Auto-scroll to bottom on new message (unless user scrolled up)
- Unread counter when panel collapsed
- Keyboard: Enter to send, Shift+Enter for newline

### Phase 3: Integration & Polish

#### 3.1 Testing
- Unit tests for chat message validation
- Integration test: send/receive chat in multi-peer scenario
- Browser test: chat UI renders, sends, receives

#### 3.2 Edge Cases
- Message size limits enforced both sides
- History bounded, old messages dropped
- Rejoin loads recent history
- Empty messages rejected
- Special characters handled (XSS safe)
- Disconnected users: messages queued? (No - only live)

---

## File Changes Summary

| File | Changes |
|------|---------|
| `src/signaling.rs` | Add chat fields to `SignalMessage`, add `ChatMessage` struct, validation constants |
| `src/app.rs` | Add `chat_history` to `MeetingState`, handle chat in `handle_socket`, broadcast logic |
| `src/metrics.rs` | Add chat metrics counters |
| `src/ui.rs` | Add chat HTML, CSS, JavaScript |

---

## API Examples

### Client → Server (Send Chat)
```json
{
  "type": "chat",
  "chat_message": "Hello everyone!"
}
```

### Server → Client (Broadcast)
```json
{
  "type": "chat-message",
  "room": "abc123",
  "peer_id": "peer-xyz",
  "from": "peer-xyz",
  "to": "",
  "chat_sender": "Alex",
  "chat_sender_role": "guest",
  "chat_message": "Hello everyone!",
  "chat_timestamp": 1700000000000
}
```

### Welcome Payload (includes history)
```json
{
  "type": "welcome",
  "room": "abc123",
  "peer_id": "peer-new",
  "from": "",
  "to": "peer-new",
  "display_name": "Alex",
  "role": "guest",
  "participants": [...],
  "chat_history": [
    {"id": "msg1", "sender_id": "peer-xyz", "sender_name": "Alex", "sender_role": "guest", "content": "Hello!", "timestamp": 1700000000000}
  ]
}
```

---

## Security Considerations

1. **Message size limit**: 1000 chars (configurable constant)
2. **History limit**: 100 messages per room (bounded memory)
3. **No persistence**: In-memory only, lost on server restart
4. **Server-authoritative timestamps**: Clients cannot spoof time
5. **Server-authoritative sender identity**: Uses socket-bound `peer_id` and `display_name`
6. **XSS prevention**: Client must escape HTML when rendering
7. **Rate limiting**: Could add per-peer message rate limit (future)

---

## Future Enhancements (Out of Scope)

- Private messages (DMs)
- Message reactions/emoji
- File/image sharing
- Message editing/deletion
- Persistent history (database)
- Search/filter
- Mentions (@username)
- Code blocks/markdown rendering
- Chat export
- Moderation tools (host can delete messages)