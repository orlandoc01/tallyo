use base64::{Engine, engine::general_purpose::STANDARD};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use p256::{
    SecretKey,
    elliptic_curve::Generate,
    pkcs8::{EncodePrivateKey, EncodePublicKey, LineEnding},
};
use serde::Deserialize;

use super::coinbase_key::{CoinbaseKey, CoinbaseKeyName, CoinbasePrivateKey, INVALID_KEY_NAME, INVALID_PRIVATE_KEY};
use crate::testutil::coinbase_mock::{
    ED25519_PUBLIC_KEY, ED25519_SEED, KEY_NAME, OTHER_UUID_KEY_NAME, UUID_KEY_NAME, ed25519_secret, private_pem,
};

// DER of the prime256v1 curve OID; its last byte 0x06 instead names prime239v3.
const P256_OID: [u8; 10] = [0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];

#[derive(Deserialize)]
struct DecodedClaims {
    sub: String,
    iss: String,
    nbf: i64,
    exp: i64,
    uri: String,
}

fn sec1_pem_naming_another_curve() -> String {
    let mut der = SecretKey::generate().to_sec1_der().unwrap().to_vec();
    let oid_at = der
        .windows(P256_OID.len())
        .position(|window| window == P256_OID)
        .unwrap();
    der[oid_at + P256_OID.len() - 1] = 0x06;
    let body = STANDARD.encode(der);
    let lines = body
        .as_bytes()
        .chunks(64)
        .map(|line| std::str::from_utf8(line).unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    format!("-----BEGIN EC PRIVATE KEY-----\n{lines}\n-----END EC PRIVATE KEY-----\n") // gitleaks:allow
}

fn ed25519_pkcs8_pem() -> String {
    let der = [
        &hex::decode("302e020100300506032b657004220420").unwrap()[..],
        &ED25519_SEED,
    ]
    .concat();
    format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        STANDARD.encode(der)
    )
}

fn key_name(name: &str) -> CoinbaseKeyName {
    CoinbaseKeyName::try_from(name.to_owned()).unwrap()
}

#[test]
fn key_names_are_an_organization_path_or_a_bare_uuid() {
    let name = CoinbaseKeyName::try_from(format!(" {KEY_NAME}\n")).unwrap();
    assert_eq!(name.as_str(), KEY_NAME);
    assert_eq!(name.link_id(), "org-1");
    let name = CoinbaseKeyName::try_from(format!(" {UUID_KEY_NAME}\n")).unwrap();
    assert_eq!(name.as_str(), UUID_KEY_NAME);
    assert_eq!(name.link_id(), UUID_KEY_NAME);
    let shouted = key_name("ABCDEF01-2345-6789-abcd-ef0123456789");
    assert_eq!(shouted, key_name("abcdef01-2345-6789-ABCD-EF0123456789"));
    assert_eq!(shouted.as_str(), "abcdef01-2345-6789-abcd-ef0123456789");
    assert_eq!(shouted.link_id(), shouted.as_str());
    assert_eq!(
        key_name("organizations/Org-1/apiKeys/Key-1").as_str(),
        "organizations/Org-1/apiKeys/Key-1"
    );
    for invalid in [
        "",
        "key-1",
        "organizations/org-1/apiKeys/",
        "organizations//apiKeys/key-1",
        "organizations/org-1/keys/key-1",
        "organizations/org 1/apiKeys/key-1",
        "organizations/org-1/apiKeys/key-1/extra",
        "00000000-0000-4000-8000-00000000000",
        "00000000-0000-4000-8000-0000000000011",
        "0000000-00000-4000-8000-000000000001",
        "00000000-0000-4000-8000-00000000000g",
        "00000000000040008000000000000001",
        "apiKeys/00000000-0000-4000-8000-000000000001",
    ] {
        assert_eq!(
            CoinbaseKeyName::try_from(invalid.to_owned()).unwrap_err().to_string(),
            INVALID_KEY_NAME,
            "{invalid}"
        );
    }
}

#[test]
fn a_replacement_is_refused_only_when_both_names_carry_different_organizations() {
    for (replacement, linked, allowed) in [
        (KEY_NAME, KEY_NAME, true),
        ("organizations/org-1/apiKeys/key-2", KEY_NAME, true),
        ("organizations/org-2/apiKeys/key-1", KEY_NAME, false),
        (UUID_KEY_NAME, KEY_NAME, true),
        (KEY_NAME, UUID_KEY_NAME, true),
        (UUID_KEY_NAME, UUID_KEY_NAME, true),
        (OTHER_UUID_KEY_NAME, UUID_KEY_NAME, true),
    ] {
        assert_eq!(
            key_name(replacement).may_replace(&key_name(linked)),
            allowed,
            "{replacement} for {linked}"
        );
    }
}

#[test]
fn private_keys_accept_sec1_and_pkcs8_pem_however_the_newlines_arrive() {
    let pem = private_pem();
    let stored = pem.trim();
    for input in [
        pem.clone(),
        pem.replace('\n', "\\n"),
        pem.replace('\n', "\r\n"),
        pem.replace('\n', "\\r\\n"),
        format!("  {pem}  "),
    ] {
        assert_eq!(CoinbasePrivateKey::try_from(input).unwrap().as_str(), stored);
    }
    let pkcs8 = SecretKey::generate().to_pkcs8_pem(LineEnding::LF).unwrap();
    let parsed = CoinbasePrivateKey::try_from(pkcs8.to_string()).unwrap();
    assert_eq!(parsed.as_str(), pkcs8.trim());
    assert_eq!(format!("{parsed:?}"), "CoinbasePrivateKey(redacted)");
    let key = CoinbaseKey::parse(KEY_NAME.to_owned(), pkcs8.to_string()).unwrap();
    assert!(!format!("{key:?}").contains("PRIVATE KEY"));
    key.jwt("api.coinbase.com", "/v2/accounts").unwrap();
}

#[test]
fn private_keys_reject_other_key_material() {
    let pem = private_pem();
    for input in [
        String::new(),
        "pem".to_owned(),
        pem.replace("EC PRIVATE", "RSA PRIVATE"),
        sec1_pem_naming_another_curve(),
        STANDARD.encode([7; 31]),
        STANDARD.encode([7; 33]),
        STANDARD.encode([7; 63]),
        STANDARD.encode([7; 65]),
        STANDARD.encode([7; 96]),
        STANDARD.encode([7; 64]),
        STANDARD.encode([[8; 32], ED25519_PUBLIC_KEY].concat()),
        ed25519_secret().replace('=', ""),
        format!("{}!", ed25519_secret()),
        format!("{}\n{}", &ed25519_secret()[..44], &ed25519_secret()[44..]),
        ed25519_pkcs8_pem(),
    ] {
        assert_eq!(
            CoinbasePrivateKey::try_from(input).unwrap_err().to_string(),
            INVALID_PRIVATE_KEY
        );
    }
}

fn assert_cdp_token(token: &str, algorithm: Algorithm, name: &str, decoding_key: &DecodingKey) -> String {
    let header = decode_header(token).unwrap();
    assert_eq!(header.alg, algorithm);
    assert_eq!(header.typ.as_deref(), Some("JWT"));
    assert_eq!(header.kid.as_deref(), Some(name));
    let nonce = header.nonce.unwrap();
    assert_eq!(nonce.len(), 32);
    assert!(nonce.bytes().all(|byte| byte.is_ascii_hexdigit()));

    let mut validation = Validation::new(algorithm);
    validation.set_issuer(&["cdp"]);
    validation.set_required_spec_claims(&["exp", "nbf", "iss", "sub"]);
    let claims = decode::<DecodedClaims>(token, decoding_key, &validation)
        .unwrap()
        .claims;
    assert_eq!(claims.sub, name);
    assert_eq!(claims.iss, "cdp");
    assert_eq!(claims.exp - claims.nbf, 120);
    assert_eq!(claims.uri, "GET api.coinbase.com/v2/accounts");
    nonce
}

#[test]
fn signs_a_fresh_es256_token_per_request() {
    let secret = SecretKey::generate();
    let key = CoinbaseKey::parse(
        KEY_NAME.to_owned(),
        secret.to_sec1_pem(LineEnding::LF).unwrap().to_string(),
    )
    .unwrap();
    let public_pem = secret.public_key().to_public_key_pem(LineEnding::LF).unwrap();
    let decoding_key = DecodingKey::from_ec_pem(public_pem.as_bytes()).unwrap();

    let nonce = assert_cdp_token(
        &key.jwt("api.coinbase.com", "/v2/accounts").unwrap(),
        Algorithm::ES256,
        KEY_NAME,
        &decoding_key,
    );
    let other = key.jwt("api.coinbase.com", "/v2/accounts").unwrap();
    assert_ne!(decode_header(&other).unwrap().nonce, Some(nonce));
}

#[test]
fn ed25519_secrets_sign_eddsa_tokens_with_or_without_the_public_half() {
    let secret = ed25519_secret();
    let seed_only = STANDARD.encode(ED25519_SEED);
    let decoding_key = DecodingKey::from_ed_der(&ED25519_PUBLIC_KEY);
    for (input, stored) in [
        (secret.clone(), secret.as_str()),
        (format!("  {secret}\n"), secret.as_str()),
        (format!("{secret}\\n"), secret.as_str()),
        (seed_only.clone(), seed_only.as_str()),
    ] {
        let parsed = CoinbasePrivateKey::try_from(input.clone()).unwrap();
        assert_eq!(parsed.as_str(), stored);
        assert_eq!(format!("{parsed:?}"), "CoinbasePrivateKey(redacted)");

        for name in [UUID_KEY_NAME, KEY_NAME] {
            let key = CoinbaseKey::parse(name.to_owned(), input.clone()).unwrap();
            assert!(!format!("{key:?}").contains(stored));
            assert_cdp_token(
                &key.jwt("api.coinbase.com", "/v2/accounts").unwrap(),
                Algorithm::EdDSA,
                name,
                &decoding_key,
            );
        }
    }
}

#[test]
fn a_token_from_another_ed25519_seed_does_not_verify() {
    let key = CoinbaseKey::parse(UUID_KEY_NAME.to_owned(), STANDARD.encode([8; 32])).unwrap();
    let token = key.jwt("api.coinbase.com", "/v2/accounts").unwrap();
    let validation = Validation::new(Algorithm::EdDSA);
    assert!(decode::<DecodedClaims>(&token, &DecodingKey::from_ed_der(&ED25519_PUBLIC_KEY), &validation).is_err());
}
