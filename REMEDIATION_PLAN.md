# Remediation Action Plan: Garay WebRTC Signaling Server

**Based on:** AUDIT_REPORT.md  
**Date:** 2026-11-25  
**Status:** PLANNING PHASE  

---

## Plan Overview

| Phase | Timeline | Focus | Deliverables |
|-------|----------|-------|--------------|
| **Phase 0** | Week 0 | Preparation | Tooling, baseline, branch strategy |
| **Phase 1** | Week 1 | Critical Security (P0) | Origin validation, TLS certs, ticket fixes, DoS protection |
| **Phase 2** | Week 2 | High Risk (P1) | REST auth, negotiation locks, ICE validation, RTP backpressure |
| **Phase 3** | Week 3 | Medium Risk (P2) | Rate limiting, TURN protection, security headers, code cleanup |
| **Phase 4** | Week 4+ | Architecture (P3) | Scaling design, media observability, load testing |

---

## Phase 0: Preparation (Week 0)

### Tasks
- [ ] **0.1** Install security tooling
  ```bash
  cargo install cargo-audit cargo-deny cargo-outdated
  ```
- [ ] **0.2** Run baseline security scan
  ```bash
  cargo audit
  cargo deny check
  ```
- [ ] **0.3** Create `security-fixes` branch from `main`
- [ ] **0.4** Document current test baseline (run all tests, capture metrics)
  ```bash
  cargo test --all 2>&1 | tee test-baseline.log
  ```
- [ ] **0.5** Set up CI pipeline for security checks (if not exists)

### Acceptance Criteria
- [ ] `cargo audit` runs with 0 vulnerabilities (or documented exceptions)
- [ ] All existing tests pass
- [ ] Branch protection rules configured for `security-fixes`

---

## Phase 1: Critical Security Fixes (Week 1) — P0

### 1.1 WebSocket Origin Validation (CSWSH Prevention)
**File:** `src/app.rs`  
**Estimate:** 4 hours  

| Subtask | Description |
|---------|-------------|
| 1.1.1 | Add `extract_origin` helper to read `Origin` header from WebSocket upgrade request |
| 1.1.2 | Call `origin_is_allowed` in `websocket_handler` before `on_upgrade` |
| 1.1.3 | Return `403 Forbidden` if origin not in `allowed_origins` |
| 1.1.4 | Add integration test for origin rejection (malicious origin) |
| 1.1.5 | Add integration test for allowed origin |

**Code Changes:**
```rust
// In websocket_handler
let origin = headers.get("origin").and_then(|v| v.to_str().ok()).unwrap_or("");
if !origin_is_allowed(origin, &state.allowed_origins) {
    log_origin_rejected(origin, &state.allowed_origins);
    return Err(StatusCode::FORBIDDEN.into_response());
}
```

### 1.2 TLS Certificate Hardening
**File:** `src/config.rs` (`generate_self_signed_cert`)  
**Estimate:** 6 hours  

| Subtask | Description |
|---------|-------------|
| 1.2.1 | Set explicit `key_algorithm = ECDSA` (P-256) or `RSA` with `key_size = 3072` |
| 1.2.2 | Set `not_before` / `not_after` for 90-day validity |
| 1.2.3 | Persist generated cert/key to disk (`~/.garay/certs/`) |
| 1.2.4 | On startup, load existing cert if present and not expired |
| 1.2.5 | Add config options: `cert_dir`, `auto_generate_validity_days` |
| 1.2.6 | Add test for cert persistence across restarts |

**Config Addition:**
```toml
# config.toml
[tls]
auto_generate = true
cert_dir = "~/.garay/certs"
auto_generate_validity_days = 90
key_algorithm = "ECDSA"  # or "RSA"
rsa_key_size = 3072
```

### 1.3 Ticket Consumption & Expiration Fix
**File:** `src/app.rs` (`consume_ticket`, `validate_ticket`, `MeetingTicket`)  
**Estimate:** 4 hours  

| Subtask | Description |
|---------|-------------|
| 1.3.1 | Change `consume_ticket` to `remove` guest ticket from HashMap (not just mark consumed) |
| 1.3.2 | Add `expires_at_ms` to host ticket (configurable, default 24h) |
| 1.3.3 | Add expiration check in `validate_ticket` for host tickets |
| 1.3.4 | Add `ticket_rotation` endpoint for long-lived sessions |
| 1.3.5 | Add rate limiting on ticket validation endpoints (10 req/min/IP) |
| 1.3.6 | Add tests: replay attack, host ticket expiration, guest ticket removal |

### 1.4 Unbounded HashMap DoS Protection
**Files:** `src/app.rs`, `src/webrtc.rs`  
**Estimate:** 8 hours  

| Subtask | Description |
|---------|-------------|
| 1.4.1 | Add `MAX_ROOMS`, `MAX_PEERS_TOTAL`, `MAX_MEETINGS` constants to config |
| 1.4.2 | Enforce limits in `create_meeting`, `try_register_peer`, `request_guest_ticket` |
| 1.4.3 | Implement background cleanup task (runs every 5 min): |
| | - Remove empty rooms (no peers > 5 min) |
| | - Remove expired meetings (no activity > 1 hr) |
| | - Remove expired guest tickets |
| | - Clean WebRtcAgent: `published_tracks`, `relays`, `relay_tasks`, `queued_negotiations` for disconnected peers |
| 1.4.4 | Add `last_activity` timestamp to rooms/meetings |
| 1.4.5 | Add metrics for cleanup actions (`garay_cleanup_rooms_total`, etc.) |
| 1.4.6 | Add integration test: create 1000 rooms, verify cleanup |

**New Struct:**
```rust
struct CleanupConfig {
    empty_room_ttl: Duration,      // default 5 min
    inactive_meeting_ttl: Duration, // default 1 hr
    max_rooms: usize,               // default 1000
    max_peers_total: usize,         // default 10000
    cleanup_interval: Duration,     // default 5 min
}
```

### 1.5 Dependency Vulnerability Remediation
**Estimate:** 2 hours  

| Subtask | Description |
|---------|-------------|
| 1.5.1 | Run `cargo audit` and document all findings |
| 1.5.2 | Update vulnerable crates (prioritize `webrtc`, `rtc`, `axum`, `rustls`) |
| 1.5.3 | Run `cargo deny check` for license/duplicate issues |
| 1.5.4 | Pin exact versions in `Cargo.toml` after updates |
| 1.5.5 | Add `cargo audit` to CI pipeline |

---

## Phase 2: High Risk Fixes (Week 2) — P1

### 2.1 REST API Authentication
**File:** `src/app.rs` (REST handlers)  
**Estimate:** 8 hours  

| Subtask | Description |
|---------|-------------|
| 2.1.1 | Design auth scheme: API Key (simple) or JWT (if needed) |
| 2.1.2 | Add `api_keys` to `ServerConfig` (HashMap<key, permissions>) |
| 2.1.3 | Create `AuthExtractor` for Axum (extracts `Authorization: Bearer <key>`) |
| 2.1.4 | Protect endpoints: `/api/meeting*`, `/api/ice-config` |
| 2.1.5 | Add rate limiting per API key (100 req/min) |
| 2.1.6 | Add admin endpoint to list/revoke API keys |
| 2.1.7 | Update integration tests to use API keys |
| 2.1.8 | Document API key generation in README |

### 2.2 WebRTC Negotiation Lock Fix
**File:** `src/webrtc.rs` (`process_signal`, `negotiation_lock`)  
**Estimate:** 6 hours  

| Subtask | Description |
|---------|-------------|
| 2.2.1 | Create `PeerNegotiationState` struct holding all negotiation data: |
| | - `local_offer_pending: bool` |
| | - `queued_count: u32` |
| | - `lock: Mutex<()>` |
| 2.2.2 | Replace separate `local_offers`, `queued_negotiations`, `negotiation_locks` HashMaps with single `HashMap<String, Arc<PeerNegotiationState>>` |
| 2.2.3 | Refactor `process_signal` to use single lock per peer |
| 2.2.4 | Refactor `flush_queued_negotiation` to use same lock |
| 2.2.5 | Add unit test for concurrent offer/answer race |
| 2.2.6 | Verify no deadlocks under load |

### 2.3 ICE Candidate Validation & Rate Limiting
**File:** `src/webrtc.rs` (candidate handling in `process_signal`)  
**Estimate:** 4 hours  

| Subtask | Description |
|---------|-------------|
| 2.3.1 | Extract ICE credentials (ufrag/pwd) from peer's local SDP |
| 2.3.2 | Validate incoming candidate `username_fragment` matches peer's ufrag |
| 2.3.3 | Rate limit candidate messages: max 50/sec/peer |
| 2.3.4 | Reject candidates for non-existent peers |
| 2.3.5 | Add metrics: `garay_ice_candidates_rejected_total` |

### 2.4 RTP Relay Backpressure & Lifecycle
**File:** `src/webrtc.rs` (`relay_track`, relay task)  
**Estimate:** 12 hours  

| Subtask | Description |
|---------|-------------|
| 2.4.1 | Replace unbounded `mpsc::unbounded_channel` with bounded `mpsc::channel(1000)` for RTP packets |
| 2.4.2 | Implement backpressure: on `send` timeout, drop oldest packets, log warning |
| 2.4.3 | Fix relay task cancellation: use `tokio::select!` with `cancel_rx` as first branch |
| 2.4.4 | Bound `failed_destinations` HashSet (max 100, cleanup on success) |
| 2.4.5 | Remove dead code (`_packet_count`) |
| 2.4.6 | Add relay task health check: if no packets for 30s, consider stalled |
| 2.4.7 | Add metrics: `garay_rtp_relay_queue_depth`, `garay_rtp_relay_stalled_total` |

### 2.5 WebSocket Frame Size Limits
**File:** `src/app.rs` (WebSocketUpgrade config)  
**Estimate:** 2 hours  

| Subtask | Description |
|---------|-------------|
| 2.5.1 | Configure `WebSocketUpgrade` with `max_message_size(64_000)` and `max_frame_size(16_000)` |
| 2.5.2 | Add test for oversized fragmented message rejection |

---

## Phase 3: Medium Risk Fixes (Week 3) — P2

### 3.1 Production Rate Limiter
**File:** `src/app.rs` (remove dead `RateLimiter`, add `governor`)  
**Estimate:** 4 hours  

| Subtask | Description |
|---------|-------------|
| 3.1.1 | Remove `RateLimiter` struct and all `#[allow(dead_code)]` |
| 3.1.2 | Add `governor` crate dependency |
| 3.1.3 | Implement per-IP rate limiter for REST endpoints |
| 3.1.4 | Implement per-peer rate limiter for WebSocket messages |
| 3.1.5 | Configure limits from `ServerConfig` |

### 3.2 TURN Credential Protection
**Files:** `src/config.rs`, `src/app.rs`  
**Estimate:** 6 hours  

| Subtask | Description |
|---------|-------------|
| 3.2.1 | Implement TURN REST API (RFC 8656) with shared secret |
| 3.2.2 | Generate ephemeral credentials per session (TTL 1 hour) |
| 3.2.3 | Protect `/api/ice-config` with authentication |
| 3.2.4 | Remove static TURN credentials from client-side config |
| 3.2.5 | Add config for TURN shared secret and TTL |

### 3.3 Security Headers Middleware
**File:** `src/app.rs` (Router creation)  
**Estimate:** 3 hours  

| Subtask | Description |
|---------|-------------|
| 3.3.1 | Add `tower-http::set_header::SetResponseHeaderLayer` for: |
| | - `Content-Security-Policy: default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'` |
| | - `X-Frame-Options: DENY` |
| | - `X-Content-Type-Options: nosniff` |
| | - `Referrer-Policy: strict-origin-when-cross-origin` |
| | - `Permissions-Policy: camera=(), microphone=(), geolocation=()` |
| 3.3.2 | Apply to all HTTP routes (not WebSocket) |
| 3.3.3 | Test with securityheaders.com scanner |

### 3.4 Code Cleanup
**Files:** All `src/*.rs`  
**Estimate:** 6 hours  

| Subtask | Description |
|---------|-------------|
| 3.4.1 | Remove all `#[allow(dead_code)]` — delete unused code or enable it |
| 3.4.2 | Move test modules from `src/app.rs` and `src/webrtc.rs` to `tests/` |
| 3.4.3 | Standardize error types using `thiserror` (create `Error` enum per module) |
| 3.4.4 | Replace `expect()` in production paths with proper error handling |
| 3.4.5 | Move hardcoded constants to `ServerConfig` |
| 3.4.6 | Run `cargo clippy -- -D warnings` and fix all |

### 3.5 Connection Draining on Shutdown
**File:** `src/main.rs`  
**Estimate:** 3 hours  

| Subtask | Description |
|---------|-------------|
| 3.5.1 | Use `axum::serve::with_graceful_shutdown` with custom future |
| 3.5.2 | On shutdown signal: stop accepting new connections |
| 3.5.3 | Broadcast "server-shutdown" signal to all peers (10s grace period) |
| 3.5.4 | Wait for WebSocket connections to close (max 30s) |
| 3.5.5 | Close WebRTC peer connections gracefully |

---

## Phase 4: Architecture & Observability (Week 4+) — P3

### 4.1 Horizontal Scaling Design
**Estimate:** 20+ hours (design + prototype)  

| Subtask | Description |
|---------|-------------|
| 4.1.1 | Design document: state externalization to Redis |
| 4.1.2 | Identify shared state: rooms, meetings, tickets, signaling |
| 4.1.3 | Identify sticky state: WebRTC connections (require sticky sessions) |
| 4.1.4 | Prototype Redis-backed `AppState` |
| 4.1.5 | Design WebRTC connection affinity (consistent hashing by room) |

### 4.2 Media Quality Observability
**File:** `src/metrics.rs`, `src/webrtc.rs`  
**Estimate:** 12 hours  

| Subtask | Description |
|---------|-------------|
| 4.2.1 | Add RTCP receiver report parsing (jitter, loss, RTT) |
| 4.2.2 | Export per-peer metrics: `garay_peer_jitter_ms`, `garay_peer_packet_loss_pct`, `garay_peer_rtt_ms` |
| 4.2.3 | Add bandwidth metrics: `garay_bandwidth_in_bps`, `garay_bandwidth_out_bps` |
| 4.2.4 | Add codec negotiation metrics |
| 4.2.5 | Add ICE state transition metrics |
| 4.2.6 | Create Grafana dashboard template |

### 4.3 Simulcast/SVC Support
**File:** `src/webrtc.rs` (MediaEngine, track handling)  
**Estimate:** 20+ hours  

| Subtask | Description |
|---------|-------------|
| 4.3.1 | Configure MediaEngine for simulcast (multiple encodings per track) |
| 4.3.2 | Implement RID-based track selection |
| 4.3.3 | Add RTCP REMB handling for bandwidth estimation |
| 4.3.4 | Add NACK/PLI forwarding for error resilience |
| 4.3.5 | Implement layer subscription API for clients |

### 4.4 Load & Chaos Testing
**Estimate:** 8 hours  

| Subtask | Description |
|---------|-------------|
| 4.4.1 | Automate load test (100+ peers, 10 rooms) in CI |
| 4.4.2 | Add chaos tests: network partition, peer crash, server restart |
| 4.4.3 | Document performance baselines (CPU, memory, bandwidth) |
| 4.4.4 | Add fuzzing for SDP parsing (`cargo fuzz`) |

---

## Resource Allocation

| Role | Phase 0 | Phase 1 | Phase 2 | Phase 3 | Phase 4 |
|------|---------|---------|---------|---------|---------|
| Backend Engineer | 1 | 2 | 2 | 1 | 2 |
| Security Reviewer | 0.5 | 1 | 1 | 0.5 | 0.5 |
| DevOps/CI | 0.5 | 0.5 | 0.5 | 0.5 | 1 |
| QA/Test | 0.5 | 1 | 1 | 1 | 2 |

---

## Risk Mitigation

| Risk | Likelihood | Impact | Mitigation |
|------|------------|--------|------------|
| Breaking changes in WebRTC negotiation | Medium | High | Comprehensive integration tests; feature flag for new locking |
| TLS cert migration breaks existing clients | Low | High | Dual cert support during transition; client cert pinning detection |
| Rate limiting causes false positives | Medium | Medium | Start with generous limits; monitor metrics; adjust gradually |
| Redis dependency adds operational complexity | High | Medium | Document clearly; provide single-instance mode as default |
| Timeline slippage | High | Medium | Prioritize P0/P1; defer P3 to separate milestone |

---

## Definition of Done (Per Phase)

### Phase 1 (Critical)
- [ ] All P0 vulnerabilities fixed and tested
- [ ] `cargo audit` shows 0 critical/high vulnerabilities
- [ ] Integration tests pass for origin validation, ticket replay, DoS protection
- [ ] Security reviewer sign-off

### Phase 2 (High)
- [ ] REST API requires authentication
- [ ] No negotiation race conditions under load test
- [ ] ICE candidate validation rejects invalid candidates
- [ ] RTP relay handles backpressure without memory growth
- [ ] All Phase 1 + Phase 2 tests pass

### Phase 3 (Medium)
- [ ] Rate limiting active on all endpoints
- [ ] TURN credentials ephemeral and protected
- [ ] Security headers present on all HTTP responses
- [ ] Zero `#[allow(dead_code)]` in production code
- [ ] Clippy clean

### Phase 4 (Architecture)
- [ ] Horizontal scaling design document approved
- [ ] Media quality metrics in Grafana
- [ ] Load test baseline documented
- [ ] Simulcast prototype working (or deferred with decision)

---

## Tracking

| Tool | Purpose |
|------|---------|
| GitHub Issues | Track each subtask as individual issue with labels `security`, `p0`, `p1`, etc. |
| GitHub Projects | Kanban board for phase tracking |
| CI Pipeline | Run `cargo audit`, `cargo test`, `cargo clippy` on every PR |
| Metrics Dashboard | Monitor `garay_errors_total`, `garay_capacity_rejections_total`, etc. |

---

## Sign-Off

| Phase | Engineer | Security Review | Date |
|-------|----------|-----------------|------|
| Phase 0 | | | |
| Phase 1 | | | |
| Phase 2 | | | |
| Phase 3 | | | |
| Phase 4 | | | |

---

*This is a living document. Update as work progresses.*
