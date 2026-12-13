use std::fmt;

use anyhow::{Context, Result};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::Utc;
use jsonwebtoken::{
    Algorithm, DecodingKey, EncodingKey, Header,
    crypto::{sign, verify},
    encode,
};
use serde::Serialize;

use crate::{apierror::ApiError, auth::es256_encoding_key, utils::random::hex_id};

pub const INVALID_KEY_NAME: &str =
    "invalid Coinbase API key name: expected organizations/{org_id}/apiKeys/{key_id} or a key ID in UUID form";
pub const INVALID_PRIVATE_KEY: &str =
    "invalid Coinbase private key: expected an ECDSA P-256 key in PEM form or a base64 Ed25519 key";

const JWT_ISSUER: &str = "cdp";
const JWT_LIFETIME_SECONDS: i64 = 120;
const UUID_GROUP_LENGTHS: [usize; 5] = [8, 4, 4, 4, 12];
const ED25519_SEED_BYTES: usize = 32;
const ED25519_PUBLIC_KEY_BYTES: usize = 32;
const ED25519_PROBE: &[u8] = b"tallyo";
// DER of a PKCS#8 PrivateKeyInfo for Ed25519 up to, and excluding, the 32-byte seed.
const ED25519_PKCS8_PREFIX: [u8; 16] = [
    0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoinbaseKeyName {
    name: String,
    maybe_org_id: Option<String>,
}

impl TryFrom<String> for CoinbaseKeyName {
    type Error = anyhow::Error;

    fn try_from(value: String) -> Result<Self> {
        let value = value.trim();
        let (name, maybe_org_id) = match value.split('/').collect::<Vec<_>>().as_slice() {
            ["organizations", org_id, "apiKeys", key_id] if is_id(org_id) && is_id(key_id) => {
                (value.to_owned(), Some((*org_id).to_owned()))
            }
            [key_id] if is_uuid(key_id) => (key_id.to_ascii_lowercase(), None),
            _ => anyhow::bail!(ApiError::bad_input(INVALID_KEY_NAME)),
        };
        Ok(Self { name, maybe_org_id })
    }
}

impl CoinbaseKeyName {
    pub fn as_str(&self) -> &str {
        &self.name
    }

    /// What a link is unique on: the Coinbase organization, or the key ID itself when the name carries none.
    pub fn link_id(&self) -> &str {
        self.maybe_org_id.as_deref().unwrap_or(&self.name)
    }

    pub fn may_replace(&self, linked: &Self) -> bool {
        match (&self.maybe_org_id, &linked.maybe_org_id) {
            (Some(org_id), Some(linked_org_id)) => org_id == linked_org_id,
            (None, _) | (_, None) => true,
        }
    }
}

fn is_id(segment: &str) -> bool {
    !segment.is_empty() && !segment.contains(char::is_whitespace)
}

fn is_uuid(value: &str) -> bool {
    let groups = value.split('-').collect::<Vec<_>>();
    groups.iter().map(|group| group.len()).eq(UUID_GROUP_LENGTHS)
        && groups
            .iter()
            .all(|group| group.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

#[derive(Clone)]
pub struct CoinbasePrivateKey {
    secret: String,
    algorithm: Algorithm,
    encoding: EncodingKey,
}

impl TryFrom<String> for CoinbasePrivateKey {
    type Error = anyhow::Error;

    fn try_from(value: String) -> Result<Self> {
        let secret = value
            .replace("\\r", "")
            .replace("\\n", "\n")
            .replace('\r', "")
            .trim()
            .to_owned();
        let (algorithm, encoding) = ed25519_encoding_key(&secret)
            .map(|encoding| (Algorithm::EdDSA, encoding))
            .or_else(|| {
                es256_encoding_key(&secret)
                    .ok()
                    .map(|encoding| (Algorithm::ES256, encoding))
            })
            .ok_or_else(|| ApiError::bad_input(INVALID_PRIVATE_KEY))?;
        Ok(Self {
            secret,
            algorithm,
            encoding,
        })
    }
}

impl CoinbasePrivateKey {
    /// The key as supplied: a P-256 PEM or a base64 Ed25519 secret.
    pub fn as_str(&self) -> &str {
        &self.secret
    }

    pub fn is_ed25519(&self) -> bool {
        self.algorithm == Algorithm::EdDSA
    }
}

impl fmt::Debug for CoinbasePrivateKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("CoinbasePrivateKey(redacted)")
    }
}

// Coinbase hands out Ed25519 secrets as base64 of the 32-byte seed followed by the 32-byte public key.
fn ed25519_encoding_key(secret: &str) -> Option<EncodingKey> {
    let bytes = STANDARD.decode(secret).ok()?;
    let (seed, public_key) = bytes.split_at_checked(ED25519_SEED_BYTES)?;
    let encoding = EncodingKey::from_ed_der(&[&ED25519_PKCS8_PREFIX[..], seed].concat());
    match public_key.len() {
        0 => Some(encoding),
        ED25519_PUBLIC_KEY_BYTES if signs_for(&encoding, public_key) => Some(encoding),
        _ => None,
    }
}

fn signs_for(encoding: &EncodingKey, public_key: &[u8]) -> bool {
    sign(ED25519_PROBE, encoding, Algorithm::EdDSA)
        .and_then(|signature| {
            verify(
                &signature,
                ED25519_PROBE,
                &DecodingKey::from_ed_der(public_key),
                Algorithm::EdDSA,
            )
        })
        .unwrap_or(false)
}

#[derive(Clone, Debug)]
pub struct CoinbaseKey {
    pub name: CoinbaseKeyName,
    pub private_key: CoinbasePrivateKey,
}

#[derive(Serialize)]
struct Claims<'a> {
    sub: &'a str,
    iss: &'static str,
    nbf: i64,
    exp: i64,
    uri: String,
}

impl CoinbaseKey {
    pub fn parse(name: String, private_key: String) -> Result<Self> {
        Ok(Self {
            name: name.try_into()?,
            private_key: private_key.try_into()?,
        })
    }

    /// A single-use bearer token for one GET of `host` + `path` (no scheme, no query).
    pub fn jwt(&self, host: &str, path: &str) -> Result<String> {
        let now = Utc::now().timestamp();
        let claims = Claims {
            sub: self.name.as_str(),
            iss: JWT_ISSUER,
            nbf: now,
            exp: now + JWT_LIFETIME_SECONDS,
            uri: format!("GET {host}{path}"),
        };
        let header = Header {
            kid: Some(self.name.as_str().to_owned()),
            nonce: Some(hex_id()),
            ..Header::new(self.private_key.algorithm)
        };
        encode(&header, &claims, &self.private_key.encoding).context("sign Coinbase request")
    }
}
