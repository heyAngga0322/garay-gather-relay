use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use config::{Config, Environment, File};
use hmac::{Hmac, Mac};
use rand::Rng;
use rcgen::{
    CertificateParams, DistinguishedName, DnType, IsCa, KeyPair, KeyUsagePurpose, SanType,
};
#[allow(deprecated)]
use rustls::crypto::ring::default_provider as crypto_default_provider;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use sha1::Sha1;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::sync::Arc;
use thiserror::Error;
use time::OffsetDateTime;
use url::Url;
use x509_parser::prelude::{FromDer, X509Certificate};

type HmacSha1 = Hmac<Sha1>;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("Failed to load configuration: {0}")]
    LoadError(#[from] config::ConfigError),
    #[error("Failed to generate self-signed certificate: {0}")]
    CertificateGeneration(#[from] rcgen::Error),
    #[error("Failed to load TLS certificate: {0}")]
    TlsLoadError(String),
    #[error("Invalid TURN configuration: {0}")]
    TurnConfigError(String),
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct ServerConfig {
    #[serde(default = "default_bind_address")]
    pub bind_address: SocketAddr,
    #[serde(default = "default_tls_enabled")]
    pub tls_enabled: bool,
    #[serde(default)]
    pub tls: Option<TlsConfig>,
    #[serde(default)]
    pub turn: Option<TurnConfig>,
    #[serde(default = "default_max_peers_per_room")]
    pub max_peers_per_room: usize,
    #[serde(default = "default_log_format")]
    pub log_format: String,
    #[serde(default = "default_log_level")]
    pub log_level: String,
    /// Chat message retention in hours (default: 24)
    #[serde(default = "default_chat_ttl_hours")]
    pub chat_ttl_hours: u32,
    /// API keys for REST endpoint authentication (key -> permissions)
    #[serde(default)]
    pub api_keys: std::collections::HashMap<String, ApiKeyConfig>,
    /// UI configuration for Dioxus frontend
    #[serde(default)]
    pub ui: UiConfig,
}

#[derive(Debug, Clone, serde::Deserialize, Default)]
pub struct UiConfig {
    #[serde(default = "default_ui_enabled")]
    pub enabled: bool,
    #[serde(default = "default_ui_title")]
    pub title: String,
}

fn default_ui_enabled() -> bool {
    true
}

fn default_ui_title() -> String {
    "Garay".to_string()
}

fn default_chat_ttl_hours() -> u32 {
    24
}

fn default_bind_address() -> SocketAddr {
    SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 3000)
}

fn default_tls_enabled() -> bool {
    false
}

fn default_max_peers_per_room() -> usize {
    4
}

fn default_log_format() -> String {
    "json".to_string()
}

fn default_log_level() -> String {
    "info".to_string()
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct TlsConfig {
    #[serde(default)]
    pub cert_path: Option<PathBuf>,
    #[serde(default)]
    pub key_path: Option<PathBuf>,
    #[serde(default = "default_auto_generate_cert")]
    pub auto_generate: bool,
    /// Directory to persist auto-generated certificates (default: ~/.garay/certs)
    #[serde(default = "default_cert_dir")]
    pub cert_dir: PathBuf,
    /// Validity period for auto-generated certificates in days (default: 90)
    #[serde(default = "default_auto_generate_validity_days")]
    pub auto_generate_validity_days: u32,
    /// Key algorithm for auto-generated certificates: "ECDSA" or "RSA" (default: "ECDSA")
    #[serde(default = "default_key_algorithm")]
    pub key_algorithm: String,
    /// RSA key size in bits (default: 3072, only used if key_algorithm = "RSA")
    #[serde(default = "default_rsa_key_size")]
    pub rsa_key_size: usize,
}

fn default_auto_generate_cert() -> bool {
    true
}

fn default_cert_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".garay")
        .join("certs")
}

fn default_auto_generate_validity_days() -> u32 {
    90
}

fn default_key_algorithm() -> String {
    "ECDSA".to_string()
}

fn default_rsa_key_size() -> usize {
    3072
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct TurnConfig {
    pub urls: Vec<String>,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub credential: String,
    /// Optional TURN REST API configuration for ephemeral credentials
    #[serde(default)]
    pub rest_api: Option<TurnRestApiConfig>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct TurnRestApiConfig {
    /// Shared secret for HMAC credential generation
    pub secret: String,
    /// Realm for TURN authentication
    #[serde(default = "default_turn_realm")]
    pub realm: String,
    /// Credential TTL in seconds (default: 86400 = 24 hours)
    #[serde(default = "default_turn_credential_ttl")]
    pub credential_ttl_secs: u32,
}

fn default_turn_realm() -> String {
    "garay".to_string()
}

fn default_turn_credential_ttl() -> u32 {
    86400
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct ApiKeyConfig {
    pub permissions: Vec<String>,
    /// Optional expiration timestamp in milliseconds since epoch
    #[serde(default)]
    pub expires_at_ms: Option<u128>,
    /// Optional room scope for this key (empty = all rooms)
    #[serde(default)]
    pub rooms: Vec<String>,
}

impl ServerConfig {
    pub fn load() -> Result<Self, ConfigError> {
        // Check config file permissions if it exists
        if let Ok(metadata) = std::fs::metadata("config.toml") {
            let mode = metadata.mode() & 0o777;
            if mode & 0o077 != 0 {
                tracing::warn!(
                    "Config file config.toml has overly permissive permissions ({:o}). Recommended: 0600",
                    mode
                );
            }
        }

        let config = Config::builder()
            .add_source(File::with_name("config").required(false))
            .add_source(Environment::with_prefix("GARAY").separator("__"))
            .build()?;

        let server_config: Self = config.try_deserialize()?;

        // Validate config values
        server_config.validate()?;

        // Validate STUN/TURN URLs
        if let Some(turn) = &server_config.turn {
            for url in &turn.urls {
                Self::validate_turn_url(url)?;
            }

            // Validate TURN REST API config if present
            if let Some(rest_api) = &turn.rest_api {
                if rest_api.secret.is_empty() {
                    return Err(ConfigError::TurnConfigError(
                        "TURN REST API secret cannot be empty".to_string(),
                    ));
                }
                if rest_api.secret.len() < 32 {
                    tracing::warn!(
                        "TURN REST API secret should be at least 32 characters for security"
                    );
                }
                if rest_api.credential_ttl_secs == 0 {
                    return Err(ConfigError::TurnConfigError(
                        "TURN REST API credential_ttl_secs must be > 0".to_string(),
                    ));
                }
            }
        }

        // Validate bind address warning for production
        if server_config.bind_address.ip().is_unspecified() && !server_config.tls_enabled {
            tracing::warn!(
                "Binding to all interfaces (0.0.0.0) without TLS. Consider using a reverse proxy with TLS termination in production."
            );
        }

        Ok(server_config)
    }

    fn validate(&self) -> Result<(), ConfigError> {
        if self.max_peers_per_room == 0 {
            return Err(ConfigError::LoadError(config::ConfigError::Message(
                "max_peers_per_room must be > 0".to_string(),
            )));
        }
        if self.max_peers_per_room > 100 {
            tracing::warn!(
                "max_peers_per_room is set to {} (high value may impact performance)",
                self.max_peers_per_room
            );
        }

        if self.chat_ttl_hours == 0 {
            return Err(ConfigError::LoadError(config::ConfigError::Message(
                "chat_ttl_hours must be > 0".to_string(),
            )));
        }

        if self.log_level.is_empty() {
            return Err(ConfigError::LoadError(config::ConfigError::Message(
                "log_level cannot be empty".to_string(),
            )));
        }

        // Validate TLS config if enabled
        if self.tls_enabled
            && let Some(tls) = &self.tls
        {
            if !tls.auto_generate && tls.cert_path.is_none() && tls.key_path.is_none() {
                return Err(ConfigError::TlsLoadError(
                    "TLS enabled but no certificate paths provided and auto_generate is false"
                        .to_string(),
                ));
            }
            if tls.key_algorithm.to_uppercase().starts_with("RSA") && tls.rsa_key_size < 2048 {
                return Err(ConfigError::TlsLoadError(
                    "RSA key size must be >= 2048 bits".to_string(),
                ));
            }
        }

        // Validate API keys
        for (key, key_config) in &self.api_keys {
            if key.len() < 16 {
                tracing::warn!(
                    "API key '{}' is shorter than 16 characters (consider using longer keys)",
                    key
                );
            }
            if let Some(expires_at) = key_config.expires_at_ms {
                let now_ms = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis();
                if expires_at <= now_ms {
                    tracing::warn!("API key '{}' has already expired", key);
                }
            }
        }

        Ok(())
    }

    /// Validate TURN/STUN URL format
    fn validate_turn_url(url: &str) -> Result<(), ConfigError> {
        // WebRTC ICE URLs use format like "stun:host:port" or "turn:host:port?transport=udp"
        // Url::parse expects "scheme://host:port", so we need to handle the WebRTC format
        let (scheme, rest) = url.split_once(':').ok_or_else(|| {
            ConfigError::TurnConfigError(format!("Invalid URL format '{}': missing scheme", url))
        })?;

        if !matches!(scheme, "stun" | "stuns" | "turn" | "turns") {
            return Err(ConfigError::TurnConfigError(format!(
                "Invalid URL scheme '{}' in '{}'. Must be one of: stun, stuns, turn, turns",
                scheme, url
            )));
        }

        // Parse the rest as a URL with the scheme added back
        let normalized = if rest.starts_with("//") {
            format!("{}:{}", scheme, rest)
        } else {
            format!("{}://{}", scheme, rest)
        };

        let parsed = Url::parse(&normalized)
            .map_err(|e| ConfigError::TurnConfigError(format!("Invalid URL '{}': {}", url, e)))?;

        if parsed.host_str().is_none() {
            return Err(ConfigError::TurnConfigError(format!(
                "Missing host in URL: {}",
                url
            )));
        }
        Ok(())
    }

    pub fn load_tls_config(&self) -> Result<Option<Arc<rustls::ServerConfig>>, ConfigError> {
        if !self.tls_enabled {
            return Ok(None);
        }

        let tls_config = self.tls.as_ref().ok_or_else(|| {
            ConfigError::TlsLoadError("TLS enabled but no TLS configuration provided".to_string())
        })?;

        let (certs, key) = if let (Some(cert_path), Some(key_path)) =
            (&tls_config.cert_path, &tls_config.key_path)
        {
            // Load from files
            let certs_vec = rustls_pemfile::certs(&mut std::io::BufReader::new(
                std::fs::File::open(cert_path).map_err(|e| {
                    ConfigError::TlsLoadError(format!("Failed to open cert file: {e}"))
                })?,
            ))
            .map_err(|e| ConfigError::TlsLoadError(format!("Failed to parse cert: {e}")))?;

            let keys = rustls_pemfile::pkcs8_private_keys(&mut std::io::BufReader::new(
                std::fs::File::open(key_path).map_err(|e| {
                    ConfigError::TlsLoadError(format!("Failed to open key file: {e}"))
                })?,
            ))
            .map_err(|e| ConfigError::TlsLoadError(format!("Failed to parse key: {e}")))?;

            let key_vec = keys
                .into_iter()
                .next()
                .ok_or_else(|| ConfigError::TlsLoadError("No private key found".to_string()))?;

            // Convert to CertificateDer and PrivateKeyDer
            let certs: Vec<CertificateDer<'static>> =
                certs_vec.into_iter().map(CertificateDer::from).collect();
            let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key_vec));

            (certs, key)
        } else if tls_config.auto_generate {
            // Generate or load persisted self-signed certificate for development
            let (certs, key) = generate_self_signed_cert(tls_config)?;
            (certs, key)
        } else {
            return Err(ConfigError::TlsLoadError(
                "TLS enabled but no certificate paths provided and auto_generate is false"
                    .to_string(),
            ));
        };

        #[allow(deprecated)]
        let provider = Arc::new(crypto_default_provider());
        let mut server_config = rustls::ServerConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])
            .map_err(|e| {
                ConfigError::TlsLoadError(format!("Failed to set protocol versions: {e}"))
            })?
            .with_no_client_auth()
            .with_single_cert(certs, key)
            .map_err(|e| ConfigError::TlsLoadError(format!("Failed to build TLS config: {e}")))?;

        server_config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];

        Ok(Some(Arc::new(server_config)))
    }

    pub fn turn_config_json(&self) -> Option<serde_json::Value> {
        self.turn.as_ref().map(|turn| {
            serde_json::json!({
                "iceServers": turn.urls.iter().map(|url| {
                    if url.starts_with("turn:") || url.starts_with("turns:") {
                        serde_json::json!({
                            "urls": url,
                            "username": turn.username,
                            "credential": turn.credential
                        })
                    } else {
                        serde_json::json!({ "urls": url })
                    }
                }).collect::<Vec<_>>()
            })
        })
    }

    /// Generate ephemeral TURN credentials using TURN REST API (HMAC-SHA1)
    /// Returns (username, credential) where username = timestamp:random, credential = base64(hmac_sha1(secret, username))
    pub fn generate_turn_credentials(&self) -> Option<(String, String)> {
        let turn = self.turn.as_ref()?;
        let rest_api = turn.rest_api.as_ref()?;

        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_secs()
            + rest_api.credential_ttl_secs as u64;

        let random_part: u32 = rand::rng().random();
        let username = format!("{}:{}", timestamp, random_part);

        let mut mac = HmacSha1::new_from_slice(rest_api.secret.as_bytes()).ok()?;
        mac.update(username.as_bytes());
        let credential = BASE64_STANDARD.encode(mac.finalize().into_bytes());

        Some((username, credential))
    }
}

fn generate_self_signed_cert(
    tls_config: &TlsConfig,
) -> Result<(Vec<CertificateDer<'static>>, PrivateKeyDer<'static>), ConfigError> {
    // Try to load existing cert/key from disk first
    let cert_dir = &tls_config.cert_dir;
    let cert_path = cert_dir.join("server.crt");
    let key_path = cert_dir.join("server.key");

    if cert_path.exists() && key_path.exists() {
        // Load existing certificate and key
        let certs_vec = rustls_pemfile::certs(&mut std::io::BufReader::new(
            std::fs::File::open(&cert_path)
                .map_err(|e| ConfigError::TlsLoadError(format!("Failed to open cert file: {e}")))?,
        ))
        .map_err(|e| ConfigError::TlsLoadError(format!("Failed to parse cert: {e}")))?;

        let keys = rustls_pemfile::pkcs8_private_keys(&mut std::io::BufReader::new(
            std::fs::File::open(&key_path)
                .map_err(|e| ConfigError::TlsLoadError(format!("Failed to open key file: {e}")))?,
        ))
        .map_err(|e| ConfigError::TlsLoadError(format!("Failed to parse key: {e}")))?;

        let key_vec = keys
            .into_iter()
            .next()
            .ok_or_else(|| ConfigError::TlsLoadError("No private key found".to_string()))?;

        let certs: Vec<CertificateDer<'static>> =
            certs_vec.into_iter().map(CertificateDer::from).collect();
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key_vec));

        // Check if cert is still valid (not expired)
        if let Some(cert) = certs.first()
            && let Ok((_, parsed)) = X509Certificate::from_der(cert.as_ref())
        {
            let not_after = parsed.validity().not_after;
            let now = OffsetDateTime::now_utc();
            // Convert ASN1Time to OffsetDateTime for comparison
            let not_after_dt = not_after.to_datetime();
            if now < not_after_dt {
                tracing::info!(
                    "Loaded existing TLS certificate from {}",
                    cert_dir.display()
                );
                return Ok((certs, key));
            }
        }
        tracing::warn!("Existing TLS certificate expired, generating new one");
    }

    // Generate new certificate
    tracing::info!("Generating new self-signed TLS certificate");
    let mut params = CertificateParams::default();
    params.distinguished_name = DistinguishedName::new();
    params
        .distinguished_name
        .push(DnType::CommonName, "localhost");
    params.subject_alt_names = vec![
        SanType::IpAddress(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)),
        SanType::DnsName("localhost".try_into().expect("valid DNS name")),
    ];
    params.key_usages = vec![
        KeyUsagePurpose::DigitalSignature,
        KeyUsagePurpose::KeyEncipherment,
    ];
    params.is_ca = IsCa::NoCa;

    // Set explicit validity period (90 days default)
    let not_before = OffsetDateTime::now_utc();
    let not_after =
        not_before + time::Duration::days(tls_config.auto_generate_validity_days as i64);
    params.not_before = not_before;
    params.not_after = not_after;

    // Generate key pair (rcgen 0.14 defaults to ECDSA P-256)
    let key_pair = KeyPair::generate()?;

    let cert = params.self_signed(&key_pair)?;

    let cert_der = CertificateDer::from(cert.der().to_vec());
    let key_der = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key_pair.serialize_der()));

    // Persist to disk
    if let Err(e) = std::fs::create_dir_all(cert_dir) {
        tracing::warn!(
            "Failed to create cert directory {}: {}",
            cert_dir.display(),
            e
        );
    } else {
        if let Err(e) = std::fs::write(&cert_path, cert.pem()) {
            tracing::warn!("Failed to write cert to {}: {}", cert_path.display(), e);
        }
        if let Err(e) = std::fs::write(&key_path, key_pair.serialize_pem()) {
            tracing::warn!("Failed to write key to {}: {}", key_path.display(), e);
        }
        tracing::info!("Persisted TLS certificate to {}", cert_dir.display());
    }

    Ok((vec![cert_der], key_der))
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind_address: default_bind_address(),
            tls_enabled: default_tls_enabled(),
            tls: None,
            turn: None,
            max_peers_per_room: default_max_peers_per_room(),
            log_format: default_log_format(),
            log_level: default_log_level(),
            chat_ttl_hours: default_chat_ttl_hours(),
            api_keys: std::collections::HashMap::new(),
            ui: UiConfig::default(),
        }
    }
}
