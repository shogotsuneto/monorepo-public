//! Agent access tokens: the JWTs the agent authorization server (agent-auth,
//! issue #84) issues to OAuth MCP clients such as ChatGPT. The MCP-side twin
//! of [`super::session`]: there a Supabase session JWT identifies a browser,
//! here an agent-auth JWT identifies an app acting for a user.
//!
//! Verified against each accepted issuer's JWKS (agent-auth's fixed
//! `/.well-known/jwks.json`, see `OAuthConfig::jwks_sources`), with the RFC 9068 checks: `typ: at+jwt`, `iss` one
//! of the accepted issuers, `aud` this resource, and `exp`. A Supabase session
//! token fails all of them (`typ: JWT`, a different `iss`, `aud:
//! authenticated`), so the two can't be confused.
//!
//! No `ensure_user` here: tokens carry no email, and none is needed — a token
//! exists only after its user approved on hepta's consent page, which requires
//! a hepta session, and every way of getting one provisions the `users` row.

use anyhow::{Context, bail};
use hepta_jwks::JwksCache;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use serde::Deserialize;
use uuid::Uuid;

/// What a verified token says.
#[derive(Debug)]
pub struct AgentToken {
    /// The Supabase user id, which is hepta's `users.id`.
    pub user_id: Uuid,
    /// The OAuth client (its CIMD URL), for logs.
    pub client_id: String,
    /// Space-separated granted scopes.
    pub scope: String,
}

#[derive(Deserialize)]
struct Claims {
    sub: Uuid,
    client_id: String,
    scope: String,
}

/// Just enough of an unverified payload to pick the issuer's keys.
#[derive(Deserialize)]
struct Unverified {
    iss: String,
}

pub struct AgentTokenVerifier {
    /// Accepted issuers, each with its own keys. The first is the current one;
    /// the rest overlap an issuer change.
    issuers: Vec<(String, JwksCache)>,
    /// This resource (`HEPTA_MCP_RESOURCE`), the required `aud`.
    resource: String,
}

impl AgentTokenVerifier {
    /// `issuers` pairs each accepted issuer with the URL of its JWKS.
    pub fn new(http: reqwest::Client, issuers: &[(String, String)], resource: &str) -> Self {
        Self {
            issuers: issuers
                .iter()
                .map(|(iss, jwks)| {
                    (
                        iss.clone(),
                        JwksCache::new(http.clone(), jwks.clone(), None),
                    )
                })
                .collect(),
            resource: resource.to_string(),
        }
    }

    #[cfg(test)]
    fn with_keys(issuers: Vec<(String, JwksCache)>, resource: &str) -> Self {
        Self {
            issuers,
            resource: resource.to_string(),
        }
    }

    /// Best-effort initial JWKS fetch for each issuer.
    pub async fn warm(&self) {
        for (_, jwks) in &self.issuers {
            jwks.warm().await;
        }
    }

    pub async fn verify(&self, token: &str) -> anyhow::Result<AgentToken> {
        let header = decode_header(token).context("malformed token header")?;
        // agent-auth signs ES256 only; pinning it also rules out `none` / HS*.
        if header.alg != Algorithm::ES256 {
            bail!("unexpected alg {:?}", header.alg);
        }
        // RFC 9068 §4: `at+jwt`, or its full media type.
        match header
            .typ
            .as_deref()
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("at+jwt" | "application/at+jwt") => {}
            other => bail!("not an access token (typ {other:?})"),
        }
        let kid = header.kid.context("token has no kid")?;

        // Pick the issuer's keys by the (still unverified) `iss`; the real
        // check is the signature and `set_issuer` below.
        let iss = unverified_issuer(token)?;
        let Some((iss, jwks)) = self.issuers.iter().find(|(i, _)| *i == iss) else {
            bail!("unknown issuer {iss:?}");
        };
        let key = jwks.decoding_key(&kid).await?;

        let mut validation = Validation::new(Algorithm::ES256);
        validation.set_issuer(&[iss]);
        validation.set_audience(&[&self.resource]);
        validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
        let claims = decode::<Claims>(token, &key, &validation)
            .context("invalid access token")?
            .claims;
        Ok(AgentToken {
            user_id: claims.sub,
            client_id: claims.client_id,
            scope: claims.scope,
        })
    }
}

/// Read `iss` from a token without verifying it.
fn unverified_issuer(token: &str) -> anyhow::Result<String> {
    let mut validation = Validation::new(Algorithm::ES256);
    validation.insecure_disable_signature_validation();
    validation.validate_exp = false;
    validation.validate_aud = false;
    validation.required_spec_claims.clear();
    let data = decode::<Unverified>(token, &DecodingKey::from_secret(&[]), &validation)
        .context("token has no iss")?;
    Ok(data.claims.iss)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use jsonwebtoken::{EncodingKey, Header, encode, jwk::JwkSet};
    use serde_json::{Value, json};
    use std::sync::LazyLock;

    pub const ISSUER: &str = "https://agent-auth.example.com";
    pub const RESOURCE: &str = "https://heptapedal.example.com/mcp";
    pub const USER: &str = "6f1e8c1a-3b0e-4b9c-9a51-2f7d3c4b5a69";

    /// A P-256 key for tests only, made for each test run: no key is committed
    /// (specs/009-heptapedal-bazel-build).
    pub(crate) struct TestKey {
        pem: String,
        x: String,
        y: String,
    }

    impl TestKey {
        fn generate() -> Self {
            use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
            use p256::elliptic_curve::{Generate, sec1::ToSec1Point};
            use p256::pkcs8::{EncodePrivateKey, LineEnding};
            let key = p256::SecretKey::generate();
            let point = key.public_key().to_sec1_point(false);
            Self {
                pem: key.to_pkcs8_pem(LineEnding::LF).unwrap().to_string(),
                x: URL_SAFE_NO_PAD.encode(point.x().unwrap()),
                y: URL_SAFE_NO_PAD.encode(point.y().unwrap()),
            }
        }
    }

    pub(crate) static KEY_A: LazyLock<TestKey> = LazyLock::new(TestKey::generate);
    static KEY_B: LazyLock<TestKey> = LazyLock::new(TestKey::generate);

    /// A key set that holds `key`'s public half as `kid`.
    pub(crate) fn jwks(kid: &str, key: &TestKey) -> JwksCache {
        let set: JwkSet = serde_json::from_value(json!({ "keys": [{
            "kty": "EC", "crv": "P-256", "alg": "ES256", "use": "sig",
            "kid": kid, "x": key.x, "y": key.y,
        }]}))
        .unwrap();
        JwksCache::from_keys(set)
    }

    /// Trusts `ISSUER` (key A, kid "a") and `https://old.example.com` (key B,
    /// kid "b").
    pub fn verifier() -> AgentTokenVerifier {
        AgentTokenVerifier::with_keys(
            vec![
                (ISSUER.to_string(), jwks("a", &KEY_A)),
                ("https://old.example.com".to_string(), jwks("b", &KEY_B)),
            ],
            RESOURCE,
        )
    }

    pub fn claims() -> Value {
        let now = jsonwebtoken::get_current_timestamp();
        json!({
            "iss": ISSUER, "sub": USER, "aud": RESOURCE,
            "client_id": "https://chatgpt.com/oauth/client.json",
            "scope": "read write offline_access",
            "iat": now, "exp": now + 600, "jti": "j",
        })
    }

    /// Sign with key A as kid "a", typ `at+jwt`.
    pub fn sign(claims: &Value) -> String {
        sign_with(&KEY_A, "a", Some("at+jwt"), claims)
    }

    pub(crate) fn sign_with(key: &TestKey, kid: &str, typ: Option<&str>, claims: &Value) -> String {
        let mut header = Header::new(Algorithm::ES256);
        header.kid = Some(kid.into());
        header.typ = typ.map(Into::into);
        encode(
            &header,
            claims,
            &EncodingKey::from_ec_pem(key.pem.as_bytes()).unwrap(),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn accepts_a_valid_token() {
        let t = verifier().verify(&sign(&claims())).await.unwrap();
        assert_eq!(t.user_id.to_string(), USER);
        assert_eq!(t.scope, "read write offline_access");
        assert_eq!(t.client_id, "https://chatgpt.com/oauth/client.json");
    }

    #[tokio::test]
    async fn accepts_an_older_issuer_with_its_own_key() {
        let mut c = claims();
        c["iss"] = json!("https://old.example.com");
        let token = sign_with(&KEY_B, "b", Some("application/at+jwt"), &c);
        assert!(verifier().verify(&token).await.is_ok());
    }

    #[tokio::test]
    async fn rejects_everything_else() {
        let v = verifier();
        let with = |f: &dyn Fn(&mut Value)| {
            let mut c = claims();
            f(&mut c);
            c
        };
        let now = jsonwebtoken::get_current_timestamp();
        let cases: Vec<(&str, String)> = vec![
            ("garbage", "not.a.jwt".into()),
            (
                "wrong aud",
                sign(&with(&|c| c["aud"] = json!("authenticated"))),
            ),
            (
                "unknown iss",
                sign(&with(&|c| c["iss"] = json!("https://evil.example"))),
            ),
            ("expired", sign(&with(&|c| c["exp"] = json!(now - 3600)))),
            (
                "no sub",
                sign(&with(&|c| {
                    c.as_object_mut().unwrap().remove("sub");
                })),
            ),
            // A Supabase session token's header.
            ("typ JWT", sign_with(&KEY_A, "a", Some("JWT"), &claims())),
            ("no typ", sign_with(&KEY_A, "a", None, &claims())),
            // Signed by the old issuer's key while claiming the current one.
            (
                "wrong key for iss",
                sign_with(&KEY_B, "a", Some("at+jwt"), &claims()),
            ),
            // The old issuer's kid, but the current issuer.
            (
                "kid of another issuer",
                sign_with(&KEY_B, "b", Some("at+jwt"), &claims()),
            ),
        ];
        for (name, token) in cases {
            assert!(v.verify(&token).await.is_err(), "{name} should be rejected");
        }

        // HS256 with an empty secret: refused on alg, before any key lookup.
        let mut header = Header::new(Algorithm::HS256);
        header.kid = Some("a".into());
        header.typ = Some("at+jwt".into());
        let hs = encode(&header, &claims(), &EncodingKey::from_secret(b"")).unwrap();
        assert!(v.verify(&hs).await.is_err());
    }
}
