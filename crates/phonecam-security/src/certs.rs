use base64::{Engine as _, engine::general_purpose};
use p256::ecdsa::{DerSignature, SigningKey as P256SigningKey, signature::Signer};
use p256::elliptic_curve::rand_core::OsRng as P256OsRng;
use p256::pkcs8::{DecodePrivateKey, EncodePrivateKey, LineEnding};
use rand::RngCore;
use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, KeyIdMethod,
    KeyPair, KeyUsagePurpose, RemoteKeyPair, SanType, SerialNumber, SignatureAlgorithm,
};
use rustls::ServerConfig;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::BufReader;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use thiserror::Error;
use time::{Duration, OffsetDateTime};

const SERVER_CERT_DAYS: i64 = 365; // Apple iOS requires <= 398 days for TLS server certs
const RENEW_THRESHOLD_DAYS: i64 = 30;
const CERT_SCHEMA_VERSION: u32 = 2; // v2: RFC 5280 SKI + AKI + ExplicitNoCa + ECDSA DigitalSignature

#[derive(Debug, Error)]
pub enum CertError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Certificate generation error: {0}")]
    Rcgen(#[from] rcgen::Error),
    #[error("Key encoding/decoding error: {0}")]
    Key(String),
    #[error("TLS config error: {0}")]
    Tls(String),
}

struct PureP256Key {
    signing: P256SigningKey,
    pub_sec1: Vec<u8>,
}

impl PureP256Key {
    fn generate() -> Self {
        let mut rng = P256OsRng;
        let signing = P256SigningKey::random(&mut rng);
        Self::from_signing(signing)
    }

    fn from_signing(signing: P256SigningKey) -> Self {
        let verifying = signing.verifying_key();
        let pub_sec1 = verifying.to_encoded_point(false).as_bytes().to_vec();
        Self { signing, pub_sec1 }
    }

    fn from_pkcs8_pem(pem: &str) -> Result<Self, CertError> {
        let signing = P256SigningKey::from_pkcs8_pem(pem)
            .map_err(|e| CertError::Key(format!("Niepoprawny klucz PKCS8 PEM: {e}")))?;
        Ok(Self::from_signing(signing))
    }

    fn to_pkcs8_pem(&self) -> Result<String, CertError> {
        self.signing
            .to_pkcs8_pem(LineEnding::LF)
            .map(|z| z.to_string())
            .map_err(|e| CertError::Key(format!("Błąd serializacji PKCS8 PEM: {e}")))
    }

    /// 20-byte RFC 5280 SubjectKeyIdentifier derived deterministically from the public key.
    fn subject_key_id(&self) -> Vec<u8> {
        let digest = Sha256::digest(&self.pub_sec1);
        digest[..20].to_vec()
    }

    fn into_rcgen_keypair(self) -> Result<KeyPair, CertError> {
        Ok(KeyPair::from_remote(Box::new(self))?)
    }
}

impl RemoteKeyPair for PureP256Key {
    fn public_key(&self) -> &[u8] {
        &self.pub_sec1
    }

    fn sign(&self, msg: &[u8]) -> Result<Vec<u8>, rcgen::Error> {
        let sig: DerSignature = self.signing.sign(msg);
        Ok(sig.as_bytes().to_vec())
    }

    fn algorithm(&self) -> &'static SignatureAlgorithm {
        &rcgen::PKCS_ECDSA_P256_SHA256
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CertificateMetadata {
    #[serde(default)]
    pub schema_version: u32,
    pub hostname: String,
    pub mdns_host: String,
    pub san_ips: Vec<String>,
    pub san_hosts: Vec<String>,
    pub valid_from: String,
    pub valid_to: String,
    pub valid_to_unix: i64,
    pub ca_fingerprint_sha256: String,
    pub certs_dir: String,
}

#[derive(Debug, Clone)]
pub struct CertificateBundle {
    pub ca_pem: String,
    pub ca_der: Vec<u8>,
    pub mobileconfig_xml: String,
    pub server_cert_pem: String,
    pub server_key_pem: String,
    pub metadata: CertificateMetadata,
}

fn format_iso(dt: OffsetDateTime) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
        dt.year(),
        dt.month() as u8,
        dt.day(),
        dt.hour(),
        dt.minute(),
        dt.second()
    )
}

fn random_serial_number() -> SerialNumber {
    let mut bytes = [0u8; 16];
    rand::rng().fill_bytes(&mut bytes);
    bytes[0] = (bytes[0] & 0x7F) | 0x01; // strictly positive non-zero X.509 serial
    SerialNumber::from_slice(&bytes)
}

fn build_ca_params(ca_ski: Vec<u8>) -> CertificateParams {
    let mut params = CertificateParams::default();
    params.serial_number = Some(random_serial_number());
    params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    params.key_identifier_method = KeyIdMethod::PreSpecified(ca_ski);
    params.use_authority_key_identifier_extension = true;
    params
        .distinguished_name
        .push(DnType::CommonName, "PhoneCam Local Root CA");
    params
        .distinguished_name
        .push(DnType::OrganizationName, "PhoneCam Local");
    params.distinguished_name.push(DnType::CountryName, "PL");
    let now = OffsetDateTime::now_utc();
    params.not_before = now - Duration::days(1);
    params.not_after = now + Duration::days(3650);
    params
}

fn build_server_params(
    hosts: &[String],
    ips: &[String],
    primary_cn: &str,
    srv_ski: Vec<u8>,
) -> CertificateParams {
    let mut params = CertificateParams::default();
    params.serial_number = Some(random_serial_number());
    // Explicit CA:FALSE + ECDSA-compliant DigitalSignature only + SKI + AKI for Apple iOS strict TLS
    params.is_ca = IsCa::ExplicitNoCa;
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    params.key_identifier_method = KeyIdMethod::PreSpecified(srv_ski);
    params.use_authority_key_identifier_extension = true;
    params
        .distinguished_name
        .push(DnType::CommonName, primary_cn);
    params
        .distinguished_name
        .push(DnType::OrganizationName, "PhoneCam Local");
    params.distinguished_name.push(DnType::CountryName, "PL");

    let mut sans = Vec::new();
    for h in hosts {
        if let Ok(ia5) = h.clone().try_into() {
            sans.push(SanType::DnsName(ia5));
        }
    }
    for ip_str in ips {
        if let Ok(ip) = ip_str.parse::<IpAddr>() {
            sans.push(SanType::IpAddress(ip));
        }
    }
    params.subject_alt_names = sans;

    let now = OffsetDateTime::now_utc();
    params.not_before = now - Duration::hours(2);
    params.not_after = now + Duration::days(SERVER_CERT_DAYS);
    params
}

fn build_mobileconfig(ca_der: &[u8], hostname: &str) -> String {
    let b64 = general_purpose::STANDARD.encode(ca_der);
    let wrapped_b64 = b64
        .as_bytes()
        .chunks(64)
        .map(|c| std::str::from_utf8(c).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");

    let hash = hex::encode(Sha256::digest(ca_der));
    let root_uuid = format!(
        "{}-{}-4{}-a{}-{}",
        &hash[0..8],
        &hash[8..12],
        &hash[13..16],
        &hash[17..20],
        &hash[20..32]
    );
    let cert_uuid = format!(
        "{}-{}-4{}-b{}-{}",
        &hash[32..40],
        &hash[40..44],
        &hash[45..48],
        &hash[49..52],
        &hash[52..64]
    );

    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>PayloadContent</key>
  <array>
    <dict>
      <key>PayloadCertificateFileName</key>
      <string>phonecam-root-ca.cer</string>
      <key>PayloadContent</key>
      <data>
{wrapped_b64}
      </data>
      <key>PayloadDescription</key>
      <string>Lokalny certyfikat urzędu certyfikacji PhoneCam dla bezpiecznego HTTPS w sieci LAN ({hostname}.local).</string>
      <key>PayloadDisplayName</key>
      <string>PhoneCam Local Root CA</string>
      <key>PayloadIdentifier</key>
      <string>local.phonecam.ca.cert.{hostname}</string>
      <key>PayloadType</key>
      <string>com.apple.security.root</string>
      <key>PayloadUUID</key>
      <string>{cert_uuid}</string>
      <key>PayloadVersion</key>
      <integer>1</integer>
    </dict>
  </array>
  <key>PayloadDescription</key>
  <string>Instaluje lokalny certyfikat CA aplikacji PhoneCam dla bezpiecznego połączenia HTTPS w lokalnej sieci Wi-Fi/LAN bez chmury.</string>
  <key>PayloadDisplayName</key>
  <string>PhoneCam — Lokalny HTTPS (LAN)</string>
  <key>PayloadIdentifier</key>
  <string>local.phonecam.ca.profile.{hostname}</string>
  <key>PayloadOrganization</key>
  <string>PhoneCam Local ({hostname})</string>
  <key>PayloadRemovalDisallowed</key>
  <false/>
  <key>PayloadType</key>
  <string>Configuration</string>
  <key>PayloadUUID</key>
  <string>{root_uuid}</string>
  <key>PayloadVersion</key>
  <integer>1</integer>
</dict>
</plist>"#
    )
}

fn sha256_fingerprint_colon(der: &[u8]) -> String {
    let digest = Sha256::digest(der);
    digest
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

/// Ensures local Root CA and SAN server certificate exist, match all active LAN IPs + mDNS hostname,
/// and conform to strict Apple iOS X.509 rules (non-empty SKI, matching AKI, CA:FALSE, ECDSA DigitalSignature).
pub fn ensure_certificates(
    certs_dir: &Path,
    hostname: &str,
    lan_ips: &[String],
    force_regenerate_server: bool,
    force_regenerate_ca: bool,
) -> Result<CertificateBundle, CertError> {
    fs::create_dir_all(certs_dir)?;

    let ca_key_path = certs_dir.join("ca.key");
    let ca_crt_path = certs_dir.join("ca.crt");
    let ca_cer_path = certs_dir.join("phonecam-root-ca.cer");
    let ca_mob_path = certs_dir.join("phonecam-root-ca.mobileconfig");
    let srv_key_path = certs_dir.join("server.key");
    let srv_crt_path = certs_dir.join("server.crt");
    let meta_path = certs_dir.join("metadata.json");

    let mdns_host = format!("{hostname}.local");
    let mut san_hosts = vec![
        "localhost".to_string(),
        hostname.to_string(),
        mdns_host.clone(),
    ];
    san_hosts.sort();
    san_hosts.dedup();

    let mut san_ips = vec!["127.0.0.1".to_string()];
    for ip in lan_ips {
        if !san_ips.contains(ip) {
            san_ips.push(ip.clone());
        }
    }
    san_ips.sort();
    san_ips.dedup();

    let existing_meta: Option<CertificateMetadata> = fs::read_to_string(&meta_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok());
    let schema_upgrade = existing_meta
        .as_ref()
        .map(|m| m.schema_version < CERT_SCHEMA_VERSION)
        .unwrap_or(true);

    // 1. Load or create Root CA (upgrade CA once from v1 -> v2 to fix empty SKI for iOS)
    let ca_exists = !force_regenerate_ca
        && !schema_upgrade
        && ca_key_path.exists()
        && ca_crt_path.exists()
        && ca_cer_path.exists();

    let (ca_key, ca_cert, ca_pem, ca_der, ca_regenerated) = if ca_exists {
        let ca_key_pem = fs::read_to_string(&ca_key_path)?;
        let ca_pem = fs::read_to_string(&ca_crt_path)?;
        let ca_der = fs::read(&ca_cer_path)?;
        let raw_ca = PureP256Key::from_pkcs8_pem(&ca_key_pem)?;
        let ca_ski = raw_ca.subject_key_id();
        let ca_key = raw_ca.into_rcgen_keypair()?;
        let ca_params = build_ca_params(ca_ski);
        let ca_cert = ca_params.self_signed(&ca_key)?;
        (ca_key, ca_cert, ca_pem, ca_der, false)
    } else {
        let raw_ca = PureP256Key::generate();
        let ca_key_pem = raw_ca.to_pkcs8_pem()?;
        let ca_ski = raw_ca.subject_key_id();
        let ca_key = raw_ca.into_rcgen_keypair()?;
        let ca_params = build_ca_params(ca_ski);
        let ca_cert = ca_params.self_signed(&ca_key)?;
        let ca_pem = ca_cert.pem();
        let ca_der = ca_cert.der().to_vec();
        fs::write(&ca_key_path, ca_key_pem)?;
        fs::write(&ca_crt_path, &ca_pem)?;
        fs::write(&ca_cer_path, &ca_der)?;
        (ca_key, ca_cert, ca_pem, ca_der, true)
    };

    let mobileconfig_xml = build_mobileconfig(&ca_der, hostname);
    fs::write(&ca_mob_path, &mobileconfig_xml)?;

    // 2. Check if existing server certificate still matches all current SANs & expiry window
    let now = OffsetDateTime::now_utc();
    let needs_server_regen = ca_regenerated
        || force_regenerate_server
        || !srv_key_path.exists()
        || !srv_crt_path.exists()
        || match &existing_meta {
            None => true,
            Some(m) => {
                let days_left = (m.valid_to_unix - now.unix_timestamp()) / 86_400;
                let ips_covered = san_ips.iter().all(|ip| m.san_ips.contains(ip));
                let hosts_covered = san_hosts.iter().all(|h| m.san_hosts.contains(h));
                days_left < RENEW_THRESHOLD_DAYS || !ips_covered || !hosts_covered
            }
        };

    let (server_cert_pem, server_key_pem, metadata) = if needs_server_regen {
        let raw_srv_key = PureP256Key::generate();
        let server_key_pem = raw_srv_key.to_pkcs8_pem()?;
        let srv_ski = raw_srv_key.subject_key_id();
        let srv_key = raw_srv_key.into_rcgen_keypair()?;
        let srv_params = build_server_params(&san_hosts, &san_ips, &mdns_host, srv_ski);
        let valid_from = srv_params.not_before;
        let valid_to = srv_params.not_after;
        let srv_cert = srv_params.signed_by(&srv_key, &ca_cert, &ca_key)?;

        let server_cert_pem = srv_cert.pem();
        fs::write(&srv_crt_path, &server_cert_pem)?;
        fs::write(&srv_key_path, &server_key_pem)?;

        let meta = CertificateMetadata {
            schema_version: CERT_SCHEMA_VERSION,
            hostname: hostname.to_string(),
            mdns_host: mdns_host.clone(),
            san_ips: san_ips.clone(),
            san_hosts: san_hosts.clone(),
            valid_from: format_iso(valid_from),
            valid_to: format_iso(valid_to),
            valid_to_unix: valid_to.unix_timestamp(),
            ca_fingerprint_sha256: sha256_fingerprint_colon(&ca_der),
            certs_dir: certs_dir.display().to_string(),
        };
        fs::write(
            &meta_path,
            serde_json::to_string_pretty(&meta).unwrap_or_default(),
        )?;
        (server_cert_pem, server_key_pem, meta)
    } else {
        let server_cert_pem = fs::read_to_string(&srv_crt_path)?;
        let server_key_pem = fs::read_to_string(&srv_key_path)?;
        let meta = existing_meta.unwrap();
        (server_cert_pem, server_key_pem, meta)
    };

    Ok(CertificateBundle {
        ca_pem,
        ca_der,
        mobileconfig_xml,
        server_cert_pem,
        server_key_pem,
        metadata,
    })
}

/// Builds a rustls ServerConfig backed by pure-Rust RustCrypto (zero C dependencies).
pub fn load_rustls_config(bundle: &CertificateBundle) -> Result<Arc<ServerConfig>, CertError> {
    let mut cert_chain: Vec<CertificateDer<'static>> = Vec::new();

    let mut srv_reader = BufReader::new(bundle.server_cert_pem.as_bytes());
    for item in rustls_pemfile::certs(&mut srv_reader) {
        cert_chain.push(item.map_err(|e| CertError::Tls(format!("Błąd PEM serwera: {e}")))?);
    }

    let mut ca_reader = BufReader::new(bundle.ca_pem.as_bytes());
    for item in rustls_pemfile::certs(&mut ca_reader) {
        cert_chain.push(item.map_err(|e| CertError::Tls(format!("Błąd PEM CA: {e}")))?);
    }

    let mut key_reader = BufReader::new(bundle.server_key_pem.as_bytes());
    let private_key: PrivateKeyDer<'static> = rustls_pemfile::private_key(&mut key_reader)
        .map_err(|e| CertError::Tls(format!("Błąd klucza serwera: {e}")))?
        .ok_or_else(|| CertError::Tls("Brak klucza prywatnego w PEM".to_string()))?;

    let provider = Arc::new(rustls_rustcrypto::provider());
    let mut config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| CertError::Tls(format!("Błąd wersji TLS: {e}")))?
        .with_no_client_auth()
        .with_single_cert(cert_chain, private_key)
        .map_err(|e| CertError::Tls(format!("Błąd konfiguracji certyfikatu TLS: {e}")))?;

    // Explicitly negotiate HTTP/1.1 so Safari WebSocket (wss://) upgrades reliably
    config.alpn_protocols = vec![b"http/1.1".to_vec()];

    Ok(Arc::new(config))
}

#[allow(dead_code)]
pub fn open_certs_folder(certs_dir: &PathBuf) {
    let _ = std::process::Command::new("explorer.exe")
        .arg(certs_dir)
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_and_reuses_ca_and_loads_rustls() {
        let dir = std::env::temp_dir().join(format!(
            "phonecam-sec-test-{}",
            OffsetDateTime::now_utc().unix_timestamp_nanos()
        ));
        let b1 = ensure_certificates(&dir, "TESTHOST", &["192.168.0.54".into()], false, false)
            .expect("first cert generation");
        assert!(b1.mobileconfig_xml.contains("com.apple.security.root"));
        assert_eq!(b1.metadata.schema_version, CERT_SCHEMA_VERSION);
        assert!(load_rustls_config(&b1).is_ok());

        // Simulate DHCP IP change: CA fingerprint MUST stay identical while SAN updates!
        let b2 = ensure_certificates(&dir, "TESTHOST", &["192.168.0.99".into()], false, false)
            .expect("dhcp renewal");
        assert_eq!(
            b1.metadata.ca_fingerprint_sha256,
            b2.metadata.ca_fingerprint_sha256
        );
        assert!(b2.metadata.san_ips.contains(&"192.168.0.99".to_string()));
        assert!(load_rustls_config(&b2).is_ok());

        let _ = fs::remove_dir_all(&dir);
    }
}
