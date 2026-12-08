pub mod app;
pub mod config;
pub mod error;
pub mod error_logging;
pub mod metrics;
pub mod signaling;
pub mod webrtc;

use config::ServerConfig;
use metrics_exporter_prometheus::PrometheusBuilder;
use std::time::Duration;
use tokio::signal::ctrl_c;

use crate::error_logging::{log_server_shutdown, log_server_starting};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Load configuration
    let config = ServerConfig::load()?;

    // Initialize structured logging
    if config.log_format == "json" {
        tracing_subscriber::fmt()
            .json()
            .with_env_filter(tracing_subscriber::EnvFilter::new(&config.log_level))
            .init();
    } else {
        tracing_subscriber::fmt()
            .with_env_filter(tracing_subscriber::EnvFilter::new(&config.log_level))
            .init();
    }

    // Initialize Prometheus metrics exporter with global recorder
    let metrics_handle = PrometheusBuilder::new()
        .install_recorder()
        .map_err(|e| format!("failed to install Prometheus recorder: {e}"))?;

    let turn_config = config.turn_config_json();
    let (app, state) = app::create_app(
        metrics_handle,
        config.max_peers_per_room,
        turn_config,
        config.api_keys,
    )
    .await;

    let listener = tokio::net::TcpListener::bind(config.bind_address)
        .await
        .map_err(|e| format!("failed to bind to address {}: {}", config.bind_address, e))?;

    let addr = listener
        .local_addr()
        .map_err(|e| format!("failed to get local address: {e}"))?;
    log_server_starting(&addr.to_string());

    // Graceful shutdown with connection draining
    let shutdown = async move {
        if let Err(e) = ctrl_c().await {
            tracing::error!(error = %e, "Failed to install Ctrl+C handler");
        }
        log_server_shutdown();

        // Initiate graceful shutdown with 30 second timeout
        state.shutdown(Duration::from_secs(30)).await;
    };

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown)
        .await
        .map_err(|e| format!("server failed: {e}"))?;

    Ok(())
}
