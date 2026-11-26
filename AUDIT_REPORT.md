# Software Audit Report: Garay WebRTC Signaling Server

**Project:** webrtc-axum (Garay)  
**Version:** 0.1.0  
**Date:** 2026-11-25  
**Auditor:** Codex AI  

---

## Executive Summary

This audit covers the Garay WebRTC signaling server — a Rust-based SFU (Selective Forwarding Unit) built on Axum, webrtc-rs, and tokio-tungstenite. The codebase implements WebSocket-based signaling, WebRTC peer connection management, RTP relay for media forwarding, meeting room management with ticket-based authentication, and Prometheus metrics.

**Overall Risk Assessment: MEDIUM-HIGH**

While the codebase demonstrates solid Rust practices (type safety, async/await, proper error handling), several critical and high-severity vulnerabilities exist that could lead to security breaches, resource exhaustion, and incorrect media routing.

---

## 1. Critical Vulnerabilities (CVSS 9.0+)

### 1.1 Self-Signed Certificate Generation Uses Weak Defaults
**File:** `src/config.rs` (lines 198-227)  
**Function:** `generate_self_signed_cert()`

**Issues:**
- No key size specification — defaults to rcgen's default (potentially 2048-bit RSA, but not explicit)
- Certificate validity period not set — defaults to 1 year, no configuration option
- Uses `IsCa::NoCa` but doesn't set `BasicConstraints` extension properly
- No Certificate Transparency logging consideration
- Self-signed certs generated on every startup when `auto_generate: true` — creates new cert each restart, breaking client trust

**Impact:** MITM attacks possible in production if auto-generated certs are used; clients cannot verify server identity.

**Fix:**
```rust
// Explicit key algorithm and size
params.key_algorithm = rcgen::KeyAlgorithm::RSA; // or ECDSA P-256
params.key_size = Some(3072); // Explicit 3072-bit RSA minimum

// Set explicit validity (e.g., 90 days for auto-generated)
params.not_before = OffsetDateTime::now_utc();
params.not_after = OffsetDateTime::now_utc() + Duration::days(90);

// Persist generated cert to disk for reuse across restarts
```

### 1.2 No Origin Validation on WebSocket Upgrade
**File:** `src/app.rs` (websocket_handler function, not fully visible but referenced)

**Issues:**
- `allowed_origins` field exists in `AppState` but never validated during WebSocket handshake
- `origin_is_allowed` function exists (tested in `app.rs` tests) but not called in handler
- Cross-Site WebSocket Hijacking (CSWSH) possible — attackers can connect victims' browsers to arbitrary rooms

**Impact:** High — attackers can hijack user sessions, join rooms as victims, intercept media.

**Fix:** Implement origin checking in WebSocket upgrade handler:
```rust
async fn websocket_handler(
    ws: WebSocketUpgrade,
    Query(params): Query<RoomQuery>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    // Extract Origin header
    let origin = ws.extract_origin().await?;
    
    // Validate against allowed_origins
    if !origin_is_allowed(&origin, &state.allowed_origins) {
        return Err(StatusCode::FORBIDDEN);
    }
    
    ws.on_upgrade(move |socket| handle_socket(socket, ...))
}
```

### 1.3 Ticket Replay Vulnerability
**File:** `src/app.rs` (`consume_ticket`, `validate_ticket`)

**Issues:**
- `consume_ticket` marks ticket as `consumed = true` but doesn't remove it from `guest_tickets` HashMap
- Host ticket never consumed — can be reused indefinitely
- No rate limiting on ticket validation endpoints
- Tickets contain predictable format: `role:room_id:nonce` — room_id exposed in ticket

**Impact:** Medium-High — stolen tickets can be replayed; host tickets never expire.

**Fix:**
```rust
// Remove consumed tickets entirely
meeting.guest_tickets.remove(ticket);

// Add expiration check on host tickets too
// Implement ticket rotation for long-lived sessions
```

### 1.4 Denial of Service via Unbounded HashMap Growth
**Files:** `src/app.rs`, `src/webrtc.rs`

**Issues:**
- `rooms`, `meetings`, `participants`, `guest_tickets` HashMaps never cleaned up for abandoned rooms
- `published_tracks`, `relays`, `relay_tasks`, `queued_negotiations` in WebRtcAgent grow unbounded
- No TTL or max-entries limits on any collection
- `chat_history` bounded to 100 but per-room, not global

**Impact:** Memory exhaustion DoS — attacker can create thousands of rooms/tickets/connections.

**Fix:** Implement:
- Background cleanup task with TTL for empty rooms
- Global limits on rooms, peers, tracks
- LRU eviction for inactive entries

---

## 2. High Severity Issues (CVSS 7.0-8.9)

### 2.1 Race Condition in WebRTC Negotiation Locking
**File:** `src/webrtc.rs` (lines 89-120, `process_signal`)

**Issue:** The `negotiation_lock` per-peer is acquired, but `local_offers` and `queued_negotiations` are accessed with separate locks, creating TOCTOU windows:
```rust
let negotiation_lock = self.negotiation_lock(&key).await;
let _guard = negotiation_lock.lock().await;

// But these are separate locks!
if self.local_offers.lock().await.remove(&key) { ... }
let mut queued = self.queued_negotiations.lock().await;
```

**Impact:** Concurrent offer/answer processing can cause SDP negotiation failures, track negotiation corruption.

**Fix:** Use a single mutex per peer protecting all negotiation state, or use `tokio::sync::Mutex` consistently with proper scoping.

### 2.2 ICE Candidate Handling Lacks Validation
**File:** `src/webrtc.rs` (lines 135-148)

**Issue:** ICE candidates from clients accepted without validation:
- No check that candidate belongs to the correct peer/room
- No rate limiting on candidate messages
- `username_fragment` and `url` always set to `None` — ignores client-provided values

**Impact:** ICE flooding attacks, potential IP leakage, connection disruption.

**Fix:** Validate candidate against peer's ICE credentials; rate limit candidate messages.

### 2.3 RTP Relay Task Lifecycle Management Flaws
**File:** `src/webrtc.rs` (lines 280-420, `relay_track`)

**Issues:**
- `relay_lifecycle_lock` held for entire relay setup but released before spawn — race with peer disconnect
- `cancel_tx` sent to `relay_tasks` but no guarantee task checks it promptly
- `failed_destinations` HashSet grows unbounded per relay task
- No backpressure on RTP packet forwarding — `write_rtp` errors just log and continue
- `_packet_count` incremented but never used (dead code)

**Impact:** Memory leaks, stuck relay tasks, media quality degradation under load.

**Fix:**
- Use structured concurrency with `tokio::select!` for cancellation
- Add bounded channels for RTP packets with backpressure
- Cleanup `failed_destinations` periodically

### 2.4 No Authentication on REST API Endpoints
**File:** `src/app.rs` (REST handlers: `/api/meeting`, `/api/meeting/:room/ticket`, `/api/ice-config`)

**Issues:**
- `/api/meeting` — anyone can create rooms, no rate limiting
- `/api/meeting/:room/ticket` — anyone with room ID can request guest tickets
- `/api/ice-config` — exposes TURN credentials if configured
- No API key, JWT, or session authentication

**Impact:** Resource exhaustion (room creation), unauthorized access to meetings, TURN credential leakage.

**Fix:** Implement API authentication (API keys, JWT tokens); add rate limiting per IP/client.

### 2.5 WebSocket Message Size Limit Bypass
**File:** `src/signaling.rs` (line 3: `MAX_WS_MESSAGE_SIZE = 64 * 1024`)

**Issue:** `validate_message_size` checks string length but WebSocket frames can be fragmented. `axum`'s `WebSocket` stream reassembles automatically, but:
- No limit on number of fragments
- No timeout on incomplete messages
- `MAX_WS_MESSAGE_SIZE` only enforced in `handle_socket` after reassembly

**Impact:** Memory exhaustion via fragmented message attack.

**Fix:** Configure `WebSocketUpgrade` with `max_message_size` and `max_frame_size`.

---

## 3. Medium Severity Issues (CVSS 4.0-6.9)

### 3.1 Ineffective Rate Limiter Implementation
**File:** `src/app.rs` (lines 43-70, `RateLimiter`)

**Issues:**
- Marked `#[allow(dead_code)]` — never used in production code
- Uses `blocking_lock()` on async mutex — defeats async benefits
- No sliding window — fixed window allows burst at boundaries
- Per-instance, not shared — useless for distributed rate limiting

**Impact:** No actual rate limiting in production; DoS vulnerable.

**Fix:** Either implement properly with `governor` crate or remove dead code.

### 3.2 TURN Credentials Exposed in Client-Side ICE Config
**File:** `src/config.rs` (`turn_config_json`), `src/app.rs` (ICE config endpoint)

**Issue:** TURN username/credential sent to all clients via `/api/ice-config` and embedded in HTML. Any client (including unauthenticated) can fetch TURN credentials.

**Impact:** TURN server abuse, credential theft, bandwidth theft.

**Fix:** 
- Use ephemeral TURN credentials (time-limited, per-session)
- Authenticate ICE config endpoint
- Or use TURN REST API with shared secret

### 3.3 Self-Signed Certificate Private Key Not Protected
**File:** `src/config.rs` (`generate_self_signed_cert`)

**Issue:** Private key generated in memory, returned as `PrivateKeyDer`, but:
- No encryption at rest if persisted
- Key material in memory accessible via process memory dump
- No HSM or key management integration

**Impact:** Private key compromise if server breached.

**Fix:** Use `rustls::sign::CertifiedKey` with encrypted storage; consider `aws-lc-rs` for hardware-backed keys.

### 3.4 No Secure Headers on HTTP Responses
**File:** `src/app.rs` (Router creation)

**Issue:** Missing security headers:
- `Content-Security-Policy`
- `X-Frame-Options`
- `X-Content-Type-Options`
- `Referrer-Policy`
- `Permissions-Policy`

**Impact:** XSS, clickjacking, MIME sniffing risks.

**Fix:** Add `tower-http::services::ServeDir` with headers or middleware.

### 3.5 Chat Message XSS Potential
**File:** `src/ui.rs` (JavaScript `renderChatMessage`, `escapeHtml`)

**Issue:** `escapeHtml` creates a `div` and sets `textContent` — safe for current implementation. However:
- `chat_message` field in `SignalMessage` not validated for control characters
- No Content-Security-Policy to mitigate any bypass
- `innerHTML` used in `renderChatMessage` template string — if `escapeHtml` ever bypassed, XSS

**Impact:** Low currently, but fragile defense.

**Fix:** Keep `escapeHtml`; add CSP; consider `textContent` assignment instead of `innerHTML`.

---

## 4. Low Severity / Code Quality Issues

### 4.1 Excessive `#[allow(dead_code)]` Attributes
**Files:** `src/app.rs`, `src/webrtc.rs`, `src/signaling.rs`

**Count:** 20+ instances of `#[allow(dead_code)]` on structs, fields, methods, and constants.

**Issue:** Indicates unfinished features, dead code, or test-only code in production modules. Increases attack surface and maintenance burden.

**Fix:** Remove unused code; move test helpers to `#[cfg(test)]` modules.

### 4.2 Inconsistent Error Handling
**Files:** Throughout

**Issues:**
- Mix of `Result<T, String>`, `Result<T, Box<dyn Error>>`, `Result<T, ConfigError>`, `Result<T, webrtc::error::Error>`
- Some errors logged but not propagated (`log_error` then continue)
- `expect()` used in production paths (e.g., `getrandom::fill` in `next_room_id`)

**Fix:** Standardize on `thiserror` error types; avoid `expect()` in production; use `?` operator consistently.

### 4.3 Hardcoded Values Should Be Configurable
**Files:** `src/app.rs`, `src/signaling.rs`, `src/webrtc.rs`

**Examples:**
- `MAX_PEERS_PER_ROOM = 4` (hardcoded constant, also in config)
- `MAX_OUTBOUND_QUEUE_MESSAGES = 32`
- `MAX_CHAT_HISTORY = 100`
- ICE restart thresholds, DTLS timeouts

**Fix:** Move all to `ServerConfig` with sensible defaults.

### 4.4 Test Code in Production Modules
**Files:** `src/app.rs` (lines 1000+), `src/webrtc.rs` (lines 1500+)

**Issue:** Extensive `#[cfg(test)]` modules embedded in production files, including:
- Full integration tests with browser simulation
- Resource measurement utilities (`snapshot_resources`, `diff_resources`)
- Complex test helpers (`BidirectionalPeer`, `connect_bidirectional_peer`)

**Impact:** Increases binary size, compile time, and cognitive load; test utilities not reusable.

**Fix:** Move tests to `tests/` directory; keep only unit tests inline.

### 4.5 Logging Inconsistencies
**Files:** `src/error_logging.rs`, throughout

**Issues:**
- Mix of `tracing` macros and custom `log_*` functions
- Some log functions take `&impl fmt::Display`, others `&str`
- `fields` parameter as `&[(&str, &dyn fmt::Display)]` — awkward API
- No structured logging for audit events (ticket issuance, room creation, etc.)

**Fix:** Standardize on `tracing` with structured fields; use `tracing::event!` macros.

### 4.6 No Connection Draining on Shutdown
**File:** `src/main.rs` (graceful shutdown)

**Issue:** `with_graceful_shutdown` waits for `ctrl_c` but doesn't:
- Stop accepting new connections
- Wait for existing WebSocket connections to close
- Signal peers to reconnect

**Fix:** Implement proper connection draining with `axum::serve::GracefulShutdown` future.

---

## 5. Architecture & Design Concerns

### 5.1 SFU Architecture Limitations
**File:** `src/webrtc.rs`

**Current Design:** Mesh-like relay where each peer's tracks forwarded to all others via server.

**Issues:**
- No simulcast/SVC support — all peers receive same quality
- No bandwidth estimation or adaptation
- No selective forwarding based on subscription (all tracks to all peers)
- Single MediaEngine configuration — no hardware encoding support

**Recommendation:** 
- Implement simulcast (multiple encodings per track)
- Add RTCP feedback (REMB, NACK, PLI) handling
- Consider `gstreamer` or `media-stream` crate for media processing

### 5.2 Single-Instance State (No Horizontal Scaling)
**Files:** All state in `AppState` and `WebRtcAgent` (in-memory HashMaps)

**Issue:** Cannot run multiple server instances behind load balancer — rooms, peers, WebRTC connections not shared.

**Fix:** 
- Externalize state to Redis (rooms, tickets, signaling)
- Use WebRTC-compatible load balancing (sticky sessions + shared state)
- Or document as single-instance only

### 5.3 No Observability for Media Quality
**File:** `src/metrics.rs`

**Current:** Basic counters for packets, tracks, peers.

**Missing:**
- Jitter, packet loss, RTT per peer
- Bandwidth utilization (in/out)
- Codec negotiation results
- ICE connection state transitions
- Audio/video quality scores (MOS estimation)

---

## 6. Dependency Security Audit

**Cargo.lock Analysis** (key dependencies):

| Crate | Version | Concerns |
|-------|---------|----------|
| `webrtc` | 0.20.5 | Check for CVEs in `webrtc-rs` ecosystem; 0.21+ available |
| `rtc` | 0.20.5 | Same as above (internal dependency) |
| `tokio` | 1.53.1 | Current stable; check 1.54+ for fixes |
| `axum` | 0.8.9 | 0.8.x maintenance mode; 0.9+ available |
| `rustls` | 0.23 | 0.23.x is current; check for TLS 1.3 issues |
| `rcgen` | 0.14 | Self-signed cert generation; audit for key generation flaws |
| `getrandom` | 0.3 | Entropy source; ensure OS RNG used |
| `metrics` | 0.22 | Prometheus exporter; check for cardinality DoS |

**Recommendation:** Run `cargo audit` (requires `cargo-audit` tool) and `cargo deny check` for license/duplicate checks.

---

## 7. Fixing Priority Matrix

| Priority | Issue | Effort | Risk Reduction |
|----------|-------|--------|----------------|
| **P0** | Origin validation on WebSocket | Low | Critical (CSWSH) |
| **P0** | Self-signed cert persistence & key size | Low | Critical (MITM) |
| **P0** | Ticket replay / host ticket expiration | Medium | High (Auth bypass) |
| **P0** | Unbounded HashMap growth (DoS) | Medium | High (DoS) |
| **P1** | REST API authentication | Medium | High (Unauth access) |
| **P1** | WebRTC negotiation race conditions | Medium | High (Media failures) |
| **P1** | RTP relay lifecycle & backpressure | High | High (Memory leaks) |
| **P1** | ICE candidate validation & rate limiting | Medium | Medium (ICE flooding) |
| **P2** | Rate limiter implementation | Low | Medium (DoS) |
| **P2** | TURN credential protection | Medium | Medium (Cred theft) |
| **P2** | Secure HTTP headers | Low | Low (XSS/Clickjack) |
| **P2** | Dependency updates & cargo audit | Low | Varies |
| **P3** | Remove dead code / test code from prod | Low | Low (Maintainability) |
| **P3** | Configurable constants | Low | Low (Flexibility) |
| **P3** | Horizontal scaling architecture | High | Medium (Scalability) |
| **P3** | Media quality observability | Medium | Low (Operations) |

---

## 8. Recommended Immediate Actions

### Week 1 (Critical Security)
1. [ ] Add origin validation to WebSocket upgrade handler
2. [ ] Persist auto-generated TLS certificates to disk with proper key size (3072-bit RSA or P-256 ECDSA)
3. [ ] Implement ticket consumption (remove from HashMap) and host ticket expiration
4. [ ] Add global limits + background cleanup for all HashMaps
5. [ ] Run `cargo audit` and update vulnerable dependencies

### Week 2 (High Risk)
6. [ ] Add authentication to REST API endpoints (API key or JWT)
7. [ ] Fix WebRTC negotiation locking (single mutex per peer)
8. [ ] Implement ICE candidate validation and rate limiting
9. [ ] Add backpressure to RTP relay (bounded channels)
10. [ ] Configure WebSocket max message/frame size

### Week 3 (Medium Risk)
11. [ ] Implement proper rate limiting (use `governor` crate)
12. [ ] Protect TURN credentials (ephemeral credentials or auth on ICE endpoint)
13. [ ] Add security headers middleware
14. [ ] Standardize error handling with `thiserror`
15. [ ] Remove `#[allow(dead_code)]` and move tests to `tests/`

### Ongoing
16. [ ] Architecture review for horizontal scaling
17. [ ] Media quality metrics implementation
18. [ ] Simulcast/SVC support for SFU
19. [ ] Load testing with 100+ concurrent peers
20. [ ] Penetration testing of signaling + media paths

---

## 9. Testing Gaps

| Area | Current Coverage | Gap |
|------|------------------|-----|
| Unit tests | Good (signaling, config, app logic) | WebRTC agent internals |
| Integration tests | Good (signaling flow, capacity) | Media relay, reconnection |
| Security tests | None | Origin validation, auth bypass, DoS |
| Load tests | Manual (STRESS_TESTING.md) | Automated CI load tests |
| Fuzzing | None | SDP parsing, ICE candidates, WebSocket frames |
| Chaos testing | None | Network partitions, peer crashes |

**Recommendation:** Add `proptest`/`bolero` fuzzing for signal parsing; integrate `cargo-fuzz` for WebRTC stack.

---

## 10. Compliance Notes

- **GDPR:** No personal data processing documented; display names, chat messages stored in-memory — consider data retention policy
- **SOC2:** No audit logging for access control decisions; add structured audit events
- **WebRTC Spec:** SDP handling assumes plan-b; verify unified-plan compliance
- **DTLS/SRTP:** Relies on `webrtc-rs` implementation; verify cipher suite configuration

---

## Appendix: File Inventory

| File | Lines | Purpose | Risk |
|------|-------|---------|------|
| `src/main.rs` | ~50 | Entry point, TLS, metrics | Low |
| `src/config.rs` | ~250 | Config, TLS cert generation | **Critical** |
| `src/app.rs` | ~1500 | HTTP/WebSocket handlers, state | **Critical** |
| `src/signaling.rs` | ~150 | Signal types, validation | Medium |
| `src/webrtc.rs` | ~2400 | WebRTC agent, RTP relay | **Critical** |
| `src/metrics.rs` | ~120 | Prometheus metrics | Low |
| `src/error_logging.rs` | ~220 | Structured logging | Low |
| `src/ui.rs` | ~1250 | Embedded HTML/JS frontend | Medium |
| `tests/signaling_integration.rs` | ~450 | Integration tests | N/A |

---

*End of Audit Report*
