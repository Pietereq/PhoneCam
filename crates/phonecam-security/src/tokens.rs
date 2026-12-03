use rand::RngCore;
use serde::Serialize;
use time::{Duration, OffsetDateTime};

const PAIRING_ALPHABET: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
const PAIRING_CODE_LEN: usize = 6;
const PAIRING_TTL_SECS: i64 = 300; // 5 minutes

#[derive(Debug, Clone, Serialize)]
pub struct PairingTicket {
    pub code: String,
    pub expires_at_unix: i64,
    pub used: bool,
}

impl PairingTicket {
    pub fn is_valid(&self) -> bool {
        !self.used && OffsetDateTime::now_utc().unix_timestamp() < self.expires_at_unix
    }

    pub fn seconds_remaining(&self) -> i64 {
        (self.expires_at_unix - OffsetDateTime::now_utc().unix_timestamp()).max(0)
    }
}

/// High-entropy session token (256 bits). Never log its inner value.
#[derive(Clone, PartialEq, Eq)]
pub struct SessionToken(String);

impl SessionToken {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for SessionToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SessionToken([REDACTED])")
    }
}

pub fn generate_pairing_ticket() -> PairingTicket {
    let mut bytes = [0u8; PAIRING_CODE_LEN];
    rand::rng().fill_bytes(&mut bytes);
    let code: String = bytes
        .iter()
        .map(|b| PAIRING_ALPHABET[(*b as usize) % PAIRING_ALPHABET.len()] as char)
        .collect();

    let expires_at = OffsetDateTime::now_utc() + Duration::seconds(PAIRING_TTL_SECS);
    PairingTicket {
        code,
        expires_at_unix: expires_at.unix_timestamp(),
        used: false,
    }
}

pub fn generate_session_token() -> SessionToken {
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    SessionToken(hex::encode(bytes))
}
