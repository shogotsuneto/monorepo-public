//! The ES256 key that signs access tokens, and its public JWK.
//!
//! The key is configured as a PKCS#8 PEM. Generate one with
//! `openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256`.
//!
//! Its `kid` is the RFC 7638 JWK thumbprint, derived from the public key, so it
//! needs no separate configuration and the same key always gets the same id.
//! Rotation is publish-both-then-switch: hepta's verifier already refetches the
//! JWKS on an unknown `kid`. Publishing a retired key alongside the active one is
//! a later addition.

use anyhow::Context;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jsonwebtoken::EncodingKey;
use p256::pkcs8::DecodePrivateKey;
use serde::Serialize;
use sha2::{Digest, Sha256};

pub struct SigningKey {
    /// Signs access tokens. Loaded at startup, so a PEM `jsonwebtoken` can't
    /// use fails there rather than at the first token request.
    encoding: EncodingKey,
    public: PublicJwk,
}

/// A public EC JWK (RFC 7517), as published in the JWKS.
#[derive(Clone, Serialize)]
pub struct PublicJwk {
    kty: &'static str,
    crv: &'static str,
    x: String,
    y: String,
    kid: String,
    alg: &'static str,
    #[serde(rename = "use")]
    use_: &'static str,
}

impl SigningKey {
    pub fn from_pem(pem: &str) -> anyhow::Result<Self> {
        let secret = p256::SecretKey::from_pkcs8_pem(pem)
            .context("AGENT_AUTH_SIGNING_KEY must be a P-256 private key in PKCS#8 PEM")?;
        let encoding = EncodingKey::from_ec_pem(pem.as_bytes())
            .context("AGENT_AUTH_SIGNING_KEY rejected by the JWT signer")?;

        // The uncompressed SEC1 point is 0x04 || x (32 bytes) || y (32 bytes).
        let point = secret.public_key().to_sec1_bytes();
        let (x, y) = (
            URL_SAFE_NO_PAD.encode(&point[1..33]),
            URL_SAFE_NO_PAD.encode(&point[33..65]),
        );
        let kid = thumbprint(&x, &y);
        Ok(Self {
            encoding,
            public: PublicJwk {
                kty: "EC",
                crv: "P-256",
                x,
                y,
                kid,
                alg: "ES256",
                use_: "sig",
            },
        })
    }

    pub fn kid(&self) -> &str {
        &self.public.kid
    }

    pub fn public_jwk(&self) -> &PublicJwk {
        &self.public
    }

    /// Sign `claims` as an ES256 JWT with this key's `kid` and the given `typ`.
    pub fn sign<T: Serialize>(&self, typ: &str, claims: &T) -> anyhow::Result<String> {
        let mut header = jsonwebtoken::Header::new(jsonwebtoken::Algorithm::ES256);
        header.kid = Some(self.public.kid.clone());
        header.typ = Some(typ.to_string());
        Ok(jsonwebtoken::encode(&header, claims, &self.encoding)?)
    }
}

/// RFC 7638 thumbprint of an EC P-256 public key: SHA-256 over the required
/// members in lexicographic order, with no whitespace, base64url-encoded.
fn thumbprint(x: &str, y: &str) -> String {
    let canonical = format!(r#"{{"crv":"P-256","kty":"EC","x":"{x}","y":"{y}"}}"#);
    URL_SAFE_NO_PAD.encode(Sha256::digest(canonical.as_bytes()))
}

/// A new P-256 key as a PKCS#8 PEM, for tests only: no key is committed
/// (specs/009-heptapedal-bazel-build).
#[cfg(test)]
pub fn generate_test_key_pem() -> String {
    use p256::elliptic_curve::Generate;
    use p256::pkcs8::{EncodePrivateKey, LineEnding};
    p256::SecretKey::generate()
        .to_pkcs8_pem(LineEnding::LF)
        .unwrap()
        .to_string()
}

/// The key most tests use: the same one for the whole test run.
#[cfg(test)]
pub static TEST_KEY_PEM: std::sync::LazyLock<String> =
    std::sync::LazyLock::new(generate_test_key_pem);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kid_is_stable_rfc7638_thumbprint() {
        let a = SigningKey::from_pem(&TEST_KEY_PEM).unwrap();
        let b = SigningKey::from_pem(&TEST_KEY_PEM).unwrap();
        assert_eq!(a.kid(), b.kid());
        // 32-byte SHA-256, base64url without padding.
        assert_eq!(a.kid().len(), 43);
        assert_eq!(a.kid(), thumbprint(&a.public.x, &a.public.y));
    }

    #[test]
    fn rejects_non_p256_or_garbage() {
        assert!(SigningKey::from_pem("not a pem").is_err());
    }

    /// What we publish must verify what we sign — the property hepta relies on.
    #[test]
    fn published_jwk_verifies_signed_token() {
        let key = SigningKey::from_pem(&TEST_KEY_PEM).unwrap();
        let token = key
            .sign(
                "at+jwt",
                &serde_json::json!({ "sub": "u", "exp": 4_102_444_800u64 }),
            )
            .unwrap();

        let jwk: jsonwebtoken::jwk::Jwk =
            serde_json::from_value(serde_json::to_value(key.public_jwk()).unwrap()).unwrap();
        let header = jsonwebtoken::decode_header(&token).unwrap();
        assert_eq!(header.kid.as_deref(), Some(key.kid()));
        assert_eq!(header.typ.as_deref(), Some("at+jwt"));

        let mut validation = jsonwebtoken::Validation::new(jsonwebtoken::Algorithm::ES256);
        validation.required_spec_claims.clear();
        let decoding = jsonwebtoken::DecodingKey::from_jwk(&jwk).unwrap();
        let data =
            jsonwebtoken::decode::<serde_json::Value>(&token, &decoding, &validation).unwrap();
        assert_eq!(data.claims["sub"], "u");
    }
}
