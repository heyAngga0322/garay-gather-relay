# Multi-stage Dockerfile for Garay WebRTC Signaling Server (Dioxus WASM)
# Optimized with cargo-chef for fast dependency caching

# Stage 1: Prepare build environment
FROM rust:1.100-slim-bookworm AS chef

# Install build dependencies
RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config \
    libssl-dev \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Install cargo-chef for dependency caching
RUN cargo install cargo-chef

# Install wasm32 target
RUN rustup target add wasm32-unknown-unknown

# Install dioxus-cli 0.6.x
RUN cargo install dioxus-cli --version 0.6.3

WORKDIR /app

# Stage 2: Build dependencies (cached layer)
FROM chef AS planner
COPY Cargo.toml Cargo.lock ./
RUN cargo chef prepare --recipe-path recipe.json

# Stage 3: Build with cached dependencies
FROM chef AS builder
COPY --from=planner /app/recipe.json recipe.json

# Build dependencies only (cached if Cargo.toml/Cargo.lock unchanged)
RUN cargo chef cook --release --features native --recipe-path recipe.json

# Install wasm32 target (needed for WASM build)
RUN rustup target add wasm32-unknown-unknown

# Copy source and build application
COPY src ./src
COPY Dioxus.toml ./

# Build native binary
RUN cargo build --release --features native

# Build WASM frontend using dioxus-cli
RUN dx build --release --platform web

# Stage 4: Runtime
FROM debian:bookworm-slim AS runtime

# Install runtime dependencies
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    libssl3 \
    curl \
    && rm -rf /var/lib/apt/lists/*

# Create non-root user
RUN groupadd -r garay && useradd -r -g garay -d /app -s /sbin/nologin garay

WORKDIR /app

# Copy binary from builder
COPY --from=builder /app/target/release/garay /app/garay

# Copy WASM frontend assets
COPY --from=builder /app/target/dx/garay/release/web /app/web

# Copy config example as default config (can be overridden by mounting config.toml)
COPY config.toml.example /app/config.toml

# Create directory for TLS certificates (can be mounted)
RUN mkdir -p /app/certs && chown -R garay:garay /app/certs

# Set static directory for frontend assets
ENV GARAY_STATIC_DIR=/app/web

# Switch to non-root user
USER garay

# Expose port
EXPOSE 3000

# Health check
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -f http://127.0.0.1:3000/health || exit 1

# Run the server
ENTRYPOINT ["/app/garay"]