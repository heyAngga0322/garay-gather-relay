# Glossary

Domain terms and definitions for the WebRTC meeting project.

## Core Concepts

| Term | Definition |
|------|------------|
| **Room** | A logical meeting space with a unique ID, capacity limit, and roster of participants. Created via `/api/meeting`. |
| **Peer** | A single browser participant in a room. Identified by server-assigned `peer_id`. Has a role (host/guest). |
| **Host** | The room creator. Has moderation privileges (lock room, remove participants). |
| **Guest** | An invited participant. Joins via a single-use ticket. No moderation privileges. |
| **Ticket** | A short-lived, single-use credential for room admission. Contains room ID, role, expiry, and nonce. |
| **WebRtcAgent** | Server-side SFU relay per room. Forwards RTP packets between participants. Does not decode media. |
| **Signaling** | JSON message exchange over WebSocket for session negotiation (offers, answers, ICE candidates, roster updates). |

## Signaling

| Term | Definition |
|------|------------|
| **SignalMessage** | The canonical JSON payload for WebSocket communication. Fields: `type`, `room`, `peer_id`, `from`, `to`, `sdp`, `candidate`, etc. |
| **Welcome** | First message from server after WebSocket upgrade. Contains assigned `peer_id`, role, and room state snapshot. |
| **Offer / Answer** | WebRTC SDP exchange. Always targeted with `to` field (never broadcast). |
| **Candidate** | ICE candidate exchange. Always targeted with `to` field. |
| **Roster** | Current room membership list. Broadcast on join/leave. |

## Media

| Term | Definition |
|------|------------|
| **Track** | A media stream (audio, video, or screen-share) published by a peer. |
| **SFU** | Selective Forwarding Unit. Server relay that receives tracks from publishers and forwards to subscribers. |
| **RTP** | Real-time Transport Protocol. Packet format for media delivery. |
| **ICE** | Interactive Connectivity Establishment. NAT traversal for peer connections. |
| **STUN** | Session Traversal Utilities for NAT. Public STUN servers for ICE candidate gathering. |
| **TURN** | Traversal Using Relays around NAT. Relay servers for restrictive NAT (not yet production-configured). |

## Configuration

| Term | Definition |
|------|------------|
| **MAX_PEERS_PER_ROOM** | Room capacity limit (default: 4). Enforced at admission. |
| **GARAY__** | Environment variable prefix for configuration (via `config` crate). |
| **config.toml** | TOML configuration file. Example at `config.toml.example`. |

## Deployment

| Term | Definition |
|------|------------|
| **Multi-stage Dockerfile** | Build stages: Rust build, Vue.js build, runtime. Produces minimal production image. |
| **TLS termination** | Recommended at reverse proxy (nginx, Traefik, Caddy) rather than in-process. |
| **Graceful shutdown** | Drains WebSocket connections on SIGINT/SIGTERM before exit. |

## Testing

| Term | Definition |
|------|------------|
| **Four-peer acceptance** | Automated test: 4 browser instances, all publishing audio/video, measuring CPU/RSS/delivery quality. |
| **Playwright** | Browser automation for E2E tests. Runs against local dev server. |
| **libsimdjson workaround** | Manual symlink fix for node binary linked against older libsimdjson version. |