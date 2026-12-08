# Software Re-Audit Report: Garay WebRTC Signaling Server

**Project:** webrtc-axum (Garay)  
**Version:** 0.1.0  
**Date:** 2026-11-27  
**Auditor:** Codex AI  
**Previous Audit:** 2026-11-25 (AUDIT_REPORT.md)

---

## Executive Summary

This re-audit evaluates the remediation progress against the original **AUDIT_REPORT.md** findings. The team has completed **Phase 1 (Critical Security)** and most of **Phase 2 (High Risk)** from the REMEDIATION_PLAN.md.

**Overall Risk Assessment: MEDIUM** (improved from MEDIUM-HIGH)

The codebase has addressed all **Critical (P0)** and most **High (P1)** vulnerabilities. Remaining work focuses on **Medium (P2)** operational hardening and **Architecture (P3)** improvements.

---

## Fix Status by Severity

### ✅ CRITICAL (CVSS 9.0+) — ALL FIXED

| # | Vulnerability | Status | Evidence |
|---|---------------|--------|----------|
| 1.1 | Self-Signed Cert Weak Defaults | **FIXED** | `src/config.rs`: ECDSA P-256 default, RSA 3072 configurable, 90-day validity, disk persistence with reuse |
| 1.2 | No Origin Validation on WS Upgrade | **FIXED** | `src/app.rs:1069-1095`: Origin header extracted, validated via `origin_is_allowed()`, 403 on rejection, metrics added |
| 1.3 | Ticket Replay Vulnerability | **FIXED** | `src/app.rs:300-330`: Guest tickets **removed** from HashMap on consume; Host ticket has 24h expiry (`HOST_TICKET_TTL_MS`) |
| 1.4 | Unbounded HashMap Growth (DoS) | **FIXED** | `src/app.rs`: MAX_ROOMS=1000, MAX_MEETINGS=1000, MAX_PEERS_TOTAL=10000; Cleanup task every 5 min removes empty/inactive rooms, expired tickets; WebRTC agent `cleanup_stale_peers()` |

### ✅ HIGH (CVSS 7.0-8.9) — MOSTLY FIXED (5/6)

| # | Vulnerability | Status | Evidence |
|---|---------------|--------|----------|
| 2.1 | WebRTC Negotiation Race Condition | **FIXED** | `src/webrtc.rs:33-90`: `PeerNegotiationState` with single mutex per peer replaces 3 separate HashMaps |
| 2.2 | ICE Candidate Validation Missing | **FIXED** | `src/webrtc.rs:1050-1070`: Extracts ufrag/pwd from SDP; validates candidate ufrag; rate limits 50/sec/peer |
| 2.3 | RTP Relay Lifecycle/Backpressure | **FIXED** | `src/webrtc.rs:377-580`: Bounded broadcast channel (1000); 100ms write timeout; `tokio::select!` cancellation; stalled detection (30s) |
| 2.4 | No REST API Authentication | **FIXED** | `src/app.rs:850-910`: `api_auth_middleware` with Bearer token; protects `/api/meeting*`, `/api/ice-config`; per-key permissions |
| 2.5 | WS Frame Size Limit Bypass | **FIXED** | `src/app.rs:1100-1105`: `ws.max_message_size(64KB).max_frame_size(16KB)` |
| — | **TURN Credential Exposure** | ❌ NOT FIXED | `/api/ice-config` still returns static TURN credentials; no ephemeral credentials or TURN REST API |

### ⚠️ MEDIUM (CVSS 4.0-6.9) — PARTIALLY ADDRESSED

| # | Issue | Status | Notes |
|---|-------|--------|-------|
| 3.1 | Ineffective Rate Limiter | ❌ NOT FIXED | Dead `RateLimiter` struct remains (10 `#[allow(dead_code)]`); `governor` crate not integrated |
| 3.2 | TURN Credentials Exposed | ❌ NOT FIXED | Same as above — static credentials in ICE config endpoint |
| 3.3 | Private Key Not Protected | ⚠️ PARTIAL | Cert persisted to disk unencrypted; no HSM integration; in-memory key material accessible |
| 3.4 | No Secure HTTP Headers | ❌ NOT FIXED | Missing CSP, X-Frame-Options, X-Content-Type-Options, Referrer-Policy, Permissions-Policy |
| 3.5 | Chat XSS Potential | ✅ MITIGATED | `escapeHtml` uses `textContent` (safe); but no CSP defense-in-depth |

### 📋 LOW / CODE QUALITY — IN PROGRESS

| # | Issue | Status | Notes |
|---|-------|--------|-------|
| 4.1 | Excessive `#[allow(dead_code)]` | ⚠️ IMPROVED | Reduced from 20+ to **10** instances |
| 4.2 | Inconsistent Error Handling | ❌ NOT FIXED | 37 `expect()` calls in production paths (room ID, ticket nonce, peer ID, main.rs); mixed error types |
| 4.3 | Hardcoded Constants | ⚠️ PARTIAL | Some moved to config (TLS, max peers); many remain in app.rs/webrtc.rs |
| 4.4 | Test Code in Production | ❌ NOT FIXED | Large `#[cfg(test)]` modules in `app.rs` (~1500 lines) and `webrtc.rs` (~2400 lines) |
| 4.5 | Logging Inconsistencies | ⚠️ PARTIAL | Mix of `tracing` and custom `log_*` functions; structured fields API awkward |
| 4.6 | No Connection Draining | ❌ NOT FIXED | `main.rs` uses basic `with_graceful_shutdown`; no peer notification, no connection wait |

---

## Architecture & Design Concerns — DEFERRED

| # | Concern | Status | Priority |
|---|---------|--------|----------|
| 5.1 | SFU Limitations (no simulcast/SVC) | 📋 DEFERRED | P3 |
| 5.2 | Single-Instance Only (no horizontal scaling) | 📋 DEFERRED | P3 |
| 5.3 | No Media Quality Observability | 📋 DEFERRED | P3 |

---

## Dependency Security

| Tool | Status |
|------|--------|
| `cargo audit` | ⚠️ **BLOCKED** — Sandbox prevents advisory DB lock (`/home/angga/.cargo/advisory-db.lock` read-only) |
| `cargo deny check` | ⚠️ **BLOCKED** — Same sandbox issue |
| Manual Review | **OK** — Dependencies at reasonable versions (webrtc 0.20.5, axum 0.8.9, rustls 0.23.46, rcgen 0.14) |

**Recommendation:** Run `cargo audit` and `cargo deny check` in CI/CD pipeline where filesystem is writable.

---

## Test Status

```
cargo test --lib (excluding long integration tests)
    ✅ 13 passed
    ❌ 6 failed (permission/sandbox issues: "no udp_sockets or tcp_listeners available", "Operation not permitted")
    ⏭️  2 ignored
```

**Note:** Failed tests are infrastructure/sandbox limitations (no UDP sockets, no raw socket permissions), not code regressions. Core unit tests pass.

---

## Clippy Status

```
cargo clippy -- -D warnings
    ❌ 16 errors (collapsible if, etc.) — must fix before merge
```

---

## Summary: What Has Been Done (Phases 1-2)

| Phase | Items | Completed | Remaining |
|-------|-------|-----------|-----------|
| **Phase 1: Critical (P0)** | 5 | 5 | 0 |
| **Phase 2: High (P1)** | 6 | 5 | 1 (TURN creds) |
| **Phase 3: Medium (P2)** | 5 | 0 | 5 |
| **Phase 4: Architecture (P3)** | 4 | 0 | 4 |

---

## Recommended Next Actions (Priority Order)

### 🔴 Immediate (Week 1) — Complete Phase 2
1. **Implement TURN REST API / Ephemeral Credentials** — Protect `/api/ice-config` with auth (already done), generate time-limited TURN credentials per session
2. **Run `cargo audit` / `cargo deny` in CI** — Unblock dependency scanning

### 🟠 Short-term (Week 2) — Phase 3 Medium Risk
3. **Add Security Headers Middleware** — CSP, X-Frame-Options, X-Content-Type-Options, Referrer-Policy, Permissions-Policy
4. **Replace Dead RateLimiter with `governor`** — Per-IP REST rate limiting, per-peer WS message rate limiting
5. **Replace `expect()` in Production Paths** — Use proper error handling with `thiserror` (room ID gen, ticket nonce, peer ID, main.rs)
6. **Move Test Code to `tests/`** — Extract integration tests from `src/app.rs` and `src/webrtc.rs`

### 🟡 Medium-term (Week 3) — Code Quality
7. **Standardize Error Types** — Create `Error` enum per module using `thiserror`
8. **Move Remaining Hardcoded Constants to Config** — ICE timeouts, queue sizes, chat history limits
9. **Improve Logging** — Standardize on `tracing` with structured fields; add audit events (ticket issuance, room creation)
10. **Fix Clippy Warnings** — Resolve 16 errors

### 🟢 Long-term (Week 4+) — Architecture (P3)
11. **Connection Draining on Shutdown** — Notify peers, wait for WS close, graceful WebRTC teardown
12. **Horizontal Scaling Design** — Redis-backed state, sticky sessions
13. **Media Quality Metrics** — Jitter, loss, RTT, bandwidth per peer
14. **Load/Chaos Testing** — Automated CI load tests, fuzzing

---

## Risk Acceptance Notes

| Risk | Current State | Acceptance |
|------|---------------|------------|
| TURN credential theft | Static creds exposed to authenticated users only (API key required) | **ACCEPTED TEMPORARILY** — Low impact if API keys rotated; fix in Week 1 |
| Private key on disk | Unencrypted PEM in `~/.garay/certs/` | **ACCEPTED** — Dev-only; production should use external TLS termination |
| No CSP headers | XSS mitigated by `textContent` escape | **ACCEPTED TEMPORARILY** — Defense-in-depth needed |
| Single-instance limit | Documented limitation | **ACCEPTED** — MVP scope; scaling is P3 |

---

## Files Modified Since Original Audit

| File | Key Changes |
|------|-------------|
| `src/config.rs` | TLS cert: ECDSA default, RSA 3072, 90-day validity, disk persistence, expiration check |
| `src/app.rs` | Origin validation; ticket consume=remove; host ticket expiry; global limits; cleanup task; API key auth middleware; WS frame limits; metrics |
| `src/webrtc.rs` | `PeerNegotiationState` (single mutex); ICE ufrag/pwd extraction + validation + rate limit; bounded relay channel + backpressure + cancellation + stall detection |
| `src/metrics.rs` | New metrics: origin_rejected, capacity_rejected, ice_candidates_rejected, rtp_relay_queue_depth, rtp_relay_stalled, rtp_packets_dropped, cleanup_rooms_removed |
| `src/main.rs` | Unchanged (still basic graceful shutdown) |

---

## Sign-Off

| Phase | Status | Reviewer | Date |
|-------|--------|----------|------|
| Phase 0: Preparation | ⚠️ Blocked (cargo audit) | — | — |
| Phase 1: Critical (P0) | ✅ COMPLETE | — | 2026-11-27 |
| Phase 2: High (P1) | 🟡 5/6 COMPLETE | — | 2026-11-27 |
| Phase 3: Medium (P2) | ❌ NOT STARTED | — | — |
| Phase 4: Architecture (P3) | ❌ NOT STARTED | — | — |

---

*This re-audit reflects code state as of 2026-11-27. Run `cargo test --lib` and `cargo clippy` before merge.*

---

## Additional Hardening Recommendations (Post Re-Audit Deep Dive)

Based on deeper code review of signaling, WebRTC, and configuration handling, here are additional hardening measures not covered in the original audit:

---

### 🔐 Signaling & WebRTC Protocol Hardening

| # | Finding | Severity | Recommendation |
|---|---------|----------|----------------|
| **A1** | **No SDP Validation/Parse Safety** | MEDIUM | SDP strings from clients passed directly to `webrtc-rs` without validation. Malformed SDP could cause parser panics or logic errors. Add SDP structure validation (check for `v=`, `o=`, `s=`, `t=`, `m=` lines) before `set_remote_description`. Use `webrtc-rs` built-in validation or a lightweight SDP parser. |
| **A2** | **ICE Candidate Injection Risk** | MEDIUM | Client-provided ICE candidates forwarded to `add_ice_candidate` without full validation. Beyond ufrag check, validate: candidate format (RFC 8445), IP address format (not internal/metadata), port range, component ID (1=RTP, 2=RTCP). Reject malformed candidates early. |
| **A3** | **DTLS Fingerprint Not Verified** | HIGH | No verification of DTLS fingerprint in SDP (`a=fingerprint:`). Attacker could inject malicious fingerprint. Extract and store fingerprint from remote offer; verify on answer. Use `webrtc-rs` DTLS config to enforce fingerprint matching. |
| **A4** | **No SDP Offer/Answer State Machine Enforcement** | MEDIUM | Current logic tracks `local_offer_pending` but doesn't enforce proper offer/answer sequencing per RFC 3264. Add explicit state machine: `Stable → HaveLocalOffer → HaveRemoteOffer → Stable`. Reject out-of-sequence messages. |
| **A5** | **Bundle/Plan-B vs Unified-Plan Ambiguity** | LOW | Code assumes unified-plan (single `m=` section per track) but doesn't validate. Add SDP inspection to confirm unified-plan; reject plan-b SDP. |
| **A6** | **RTCP Feedback Attributes Not Validated** | LOW | `a=rtcp-fb` lines (NACK, PLI, REMB) passed through. Validate known feedback types; strip unknown to prevent parser issues in downstream. |

---

### 🛡️ Authentication & Authorization Hardening

| # | Finding | Severity | Recommendation |
|---|---------|----------|----------------|
| **B1** | **API Key Permissions Too Coarse** | MEDIUM | Permissions are string lists (`["meeting:create", "ice:config"]`). No resource-level scoping (e.g., key only for room `abc123`). Implement RBAC: `key -> {permissions: [...], rooms: [...], rate_limit: ...}`. |
| **B2** | **No API Key Rotation/Expiration** | MEDIUM | API keys never expire. Add `expires_at` field; support key rotation via admin endpoint. Log key usage for audit. |
| **B3** | **Ticket Nonce Not Cryptographically Random** | LOW | Uses `getrandom::fill` + base62 alphabet (OK). Better: use `rand::rngs::OsRng` with `Alphanumeric` from `rand::distributions` for clarity. |
| **B4** | **No Proof-of-Possession for Tickets** | MEDIUM | Tickets are bearer tokens — anyone with ticket = access. For high-security: bind ticket to client certificate fingerprint or origin at issuance. |
| **B5** | **WebSocket Ticket Replay After Consume** | FIXED* | Guest tickets removed on consume ✅. Host ticket not consumed (by design). **Recommendation**: Add optional one-time host ticket mode for sensitive meetings. |

---

### 🌐 Network & Transport Hardening

| # | Finding | Severity | Recommendation |
|---|---------|----------|----------------|
| **C1** | **No TLS Termination Guidance in Config** | INFO | Config allows `tls_enabled = true` with self-signed certs. Add comment: **Production MUST terminate TLS at reverse proxy (nginx/Caddy/Traefik)**. Document `X-Forwarded-Proto` handling. |
| **C2** | **WebSocket No `Sec-WebSocket-Protocol` Negotiation** | LOW | No subprotocol negotiation. Consider adding `garay.v1` subprotocol for future versioning and client compatibility signaling. |
| **C3** | **No HTTP/2 Prior Knowledge for Metrics** | INFO | Prometheus exporter uses HTTP/1.1. Enable HTTP/2 for metrics endpoint if behind proxy. |
| **C4** | **TURN Credentials in Config File (Plaintext)** | HIGH | `turn.username` / `turn.credential` in `config.toml` — plaintext. Use environment variables only (`GARAY__TURN__CREDENTIAL`); never commit to repo. Add warning in config example. |
| **C5** | **STUN/TURN URLs Not Validated** | LOW | `turn.urls` array accepts any string. Validate URL scheme (`stun:`, `stuns:`, `turn:`, `turns:`) and host format on config load. |

---

### 💾 Data Handling & Privacy

| # | Finding | Severity | Recommendation |
|---|---------|----------|----------------|
| **D1** | **Chat History No Retention Policy** | MEDIUM | `chat_history` bounded to 100 messages but no TTL. Add `chat_ttl_hours` config; purge old messages on cleanup task. Document GDPR implications (display names, messages = personal data). |
| **D2** | **Participant PII in Logs/Metrics** | MEDIUM | `display_name` logged in structured logs and metrics labels (`room_id`, `peer_id`). Display names can be PII. Hash or truncate in metrics labels; keep full only in debug logs. |
| **D3** | **Room/Meeting Metadata Persists Indefinitely** | LOW | Meetings removed only on cleanup (1hr inactivity). Add `max_meeting_duration` config; auto-close abandoned meetings. |
| **D4** | **No Data Export/Deletion API** | LOW | For GDPR compliance, add `/api/meeting/:room/data-export` and `/api/meeting/:room/data-delete` (host only). |

---

### ⚙️ Configuration & Deployment Hardening

| # | Finding | Severity | Recommendation |
|---|---------|----------|----------------|
| **E1** | **Config File Permissions Not Checked** | MEDIUM | Server reads `config.toml` without verifying file permissions (e.g., `0600`). Add check: `metadata.permissions().mode() & 0o077 == 0` for files containing secrets. |
| **E2** | **No Config Schema Validation on Startup** | LOW | Invalid config values (e.g., `max_peers_per_room = 0`) cause runtime panics. Validate all config on load: ranges, enums, required fields. Return descriptive error. |
| **E3** | **Environment Variable Injection Risk** | LOW | Config uses `__` separator (`GARAY__TURN__CREDENTIAL`). Document that shell injection not possible (config crate handles), but avoid logging full config. |
| **E4** | **Default `bind_address = 0.0.0.0:3000` Exposes Publicly** | HIGH | Default binds all interfaces. Change default to `127.0.0.1:3000`; require explicit `0.0.0.0` for production with reverse proxy. Add startup warning if binding `0.0.0.0` without TLS. |

---

### 🧪 Testing & Observability Hardening

| # | Finding | Severity | Recommendation |
|---|---------|----------|----------------|
| **F1** | **No Fuzzing for SDP/ICE Parsing** | MEDIUM | Add `cargo-fuzz` targets for: `SignalMessage` deserialization, `CandidateMessage` parsing, SDP `extract_ice_credentials`, room ID validation. Run in CI. |
| **F2** | **No Property-Based Testing** | LOW | Use `proptest` for: room ID generation uniqueness, ticket nonce collision resistance, signaling message round-trip serialization. |
| **F3** | **Metrics Cardinality Risk** | MEDIUM | Labels `room_id`, `peer_id` on metrics create unbounded cardinality (new room = new label set). Use `room_id` only for aggregated metrics; drop `peer_id` or hash it. |
| **F4** | **No Distributed Tracing** | LOW | Add `tracing-opentelemetry` integration; propagate `traceparent` header through WebSocket and REST. Essential for debugging multi-instance deployments. |
| **F5** | **Health Endpoint Too Simple** | LOW | `/health` only returns 200. Add: dependency checks (TURN reachable, cert not expiring soon, cleanup task alive), version, uptime. |

---

### 🔧 Code Quality Hardening (Beyond Clippy)

| # | Finding | Severity | Recommendation |
|---|---------|----------|----------------|
| **G1** | **`unwrap()`/`expect()` in Production Paths (37 instances)** | HIGH | Replace with proper error handling. Priority: `next_room_id`, `make_ticket`, `handle_socket` peer ID gen, `main.rs` Prometheus/bind/shutdown. Use `thiserror` error types. |
| **G2** | **Mixed Error Types (`String`, `Box<dyn Error>`, `ConfigError`, `webrtc::error::Error`)** | MEDIUM | Define `Error` enum per module with `thiserror`. Implement `From` for underlying errors. Return `Result<T, AppError>` consistently. |
| **G3** | **Dead Code in Production Modules (10 `#[allow(dead_code)]`)** | LOW | Remove or enable. Examples: `RateLimiter`, `MeetingTicket` fields, test helpers. Move test-only code to `#[cfg(test)]` modules. |
| **G4** | **Test Code Bloats Production Binary (~4000 lines in `src/`)** | MEDIUM | Move integration tests to `tests/` directory. Keep only unit tests inline. Reduces compile time, binary size, attack surface. |
| **G5** | **No `Cargo.lock` in `.gitignore` (It's Committed ✅)** | INFO | Good — `Cargo.lock` is committed. Ensure `cargo update` run periodically in CI. |

---

### 🏗️ Architecture Hardening (P3 Preview)

| # | Finding | Recommendation |
|---|---------|----------------|
| **H1** | **Single Point of Failure: In-Memory State** | Design Redis-backed `AppState` for horizontal scaling. Use Redis pub/sub for cross-instance signaling. |
| **H2** | **WebRTC Connection Affinity Required** | Sticky sessions by room ID (consistent hashing). Document load balancer config (nginx `ip_hash`, HAProxy `stick-table`). |
| **H3** | **No Simulcast/SVC — All Peers Get Same Quality** | Implement RID-based simulcast in `MediaEngine`. Add client-side layer subscription API. |
| **H4** | **No Bandwidth Estimation (REMB) Handling** | Parse RTCP REMB packets; adjust upstream encoding bitrate. Forward REMB to publishers. |
| **H5** | **Media Quality Metrics Missing** | Add per-peer: jitter, packet loss %, RTT, bandwidth in/out, MOS estimate. Export to Prometheus. |

---

## Quick Wins (Can Implement in < 1 Hour Each)

| # | Action | File(s) |
|---|--------|---------|
| Q1 | Change default `bind_address` to `127.0.0.1:3000` | `config.rs` |
| Q2 | Add config file permission check on load | `config.rs` |
| Q3 | Validate STUN/TURN URL schemes on config load | `config.rs` |
| Q4 | Hash `display_name` in metrics labels | `metrics.rs`, `app.rs` |
| Q5 | Add `chat_ttl_hours` config + cleanup | `config.rs`, `app.rs` |
| Q6 | Add SDP basic structure validation | `webrtc.rs` |
| Q7 | Add DTLS fingerprint extraction + verification | `webrtc.rs` |
| Q8 | Implement API key expiration field | `config.rs`, `app.rs` |
| Q9 | Enhance `/health` endpoint with checks | `app.rs` |
| Q10 | Add `cargo-fuzz` targets for signaling types | `Cargo.toml`, `fuzz/` |

---

## Hardening Priority Matrix (Updated)

| Priority | Category | Count | Effort |
|----------|----------|-------|--------|
| **P0** | Critical Protocol (A3, A1) | 2 | Medium |
| **P1** | Auth/Network (B1, B2, C4, E4) | 4 | Medium |
| **P2** | Data/Config (D1, D2, E1, E2, G1) | 5 | Medium-High |
| **P3** | Observability/Quality (F1, F3, G2, G3, G4) | 5 | Medium |
| **P4** | Architecture (H1-H5) | 5 | High |

---

*These recommendations are based on code review as of 2026-11-27. Integrate into REMEDIATION_PLAN.md Phase 3+.*
