//! A cached JWKS — one issuer's public signing keys, fetched over HTTP.
//!
//! The reusable half of JWT verification: fetching, caching, and rotating keys,
//! independent of *whose* tokens they verify. The `hepta` server uses one for
//! Supabase session tokens; the agent authorization server (issue #84) uses one
//! for the same Supabase tokens on its consent API, and `hepta` will use another
//! for the agent-auth issuer's tokens. Each caller puts its own claim checks
//! (issuer, audience, …) on top.
//!
//! The cached keys (`keys`) and the refresh coordination (`refresh`) live on
//! **separate** locks on purpose: the network refetch is serialized by the
//! `refresh` mutex (coalescing concurrent misses, with a cooldown), but it does
//! **not** hold the `keys` lock — so tokens signed with a still-cached key
//! (e.g. the old key during a rotation overlap) keep verifying concurrently
//! while a refetch is in flight. The `keys` lock is only ever held briefly:
//! reads for lookups, and one write to swap the new set in.

use std::time::Instant;

use anyhow::{Context, anyhow};
use jsonwebtoken::DecodingKey;
use jsonwebtoken::jwk::JwkSet;
use tokio::sync::{Mutex, RwLock};

/// Minimum spacing between JWKS refetches. A burst of cache misses — or tokens
/// with bogus `kid`s — collapses to at most one fetch per this window, so the
/// JWKS endpoint can't be hammered.
const JWKS_REFRESH_COOLDOWN: std::time::Duration = std::time::Duration::from_secs(60);

pub struct JwksCache {
    http: reqwest::Client,
    url: String,
    /// Sent as the `apikey` header on the fetch, for endpoints behind an API
    /// gateway (Supabase's). `None` for a plain public JWKS.
    apikey: Option<String>,
    keys: RwLock<JwkSet>,
    /// Single-flight + cooldown guard, holding the last refresh time. Distinct
    /// from `keys` so coordinating a refresh never blocks readers.
    refresh: Mutex<Option<Instant>>,
}

impl JwksCache {
    pub fn new(http: reqwest::Client, url: String, apikey: Option<String>) -> Self {
        Self {
            http,
            url,
            apikey,
            keys: RwLock::new(JwkSet { keys: Vec::new() }),
            refresh: Mutex::new(None),
        }
    }

    /// A cache preloaded with `keys` that never fetches: a miss fails (the
    /// refresh cooldown starts now). For tests that mint their own tokens.
    #[cfg(any(test, feature = "test-util"))]
    pub fn from_keys(keys: JwkSet) -> Self {
        Self {
            http: reqwest::Client::new(),
            url: String::new(),
            apikey: None,
            keys: RwLock::new(keys),
            refresh: Mutex::new(Some(Instant::now())),
        }
    }

    /// Best-effort initial fetch so the first request doesn't pay for it.
    /// Failure is non-fatal: [`decoding_key`](Self::decoding_key) refetches
    /// lazily.
    pub async fn warm(&self) {
        let mut last = self.refresh.lock().await;
        match self.fetch().await {
            Ok(keys) => {
                *self.keys.write().await = keys;
                *last = Some(Instant::now());
            }
            Err(e) => {
                tracing::warn!(url = %self.url, "JWKS warm-up failed (will retry on first request): {e:#}")
            }
        }
    }

    /// GET the JWKS document.
    async fn fetch(&self) -> anyhow::Result<JwkSet> {
        let mut req = self.http.get(&self.url);
        if let Some(apikey) = &self.apikey {
            req = req.header("apikey", apikey);
        }
        req.send()
            .await?
            .error_for_status()?
            .json()
            .await
            .context("parsing JWKS")
    }

    /// Find the signing key for `kid`, refetching the JWKS once on a miss
    /// (handles rotation). Concurrent misses are coalesced onto a single fetch
    /// by the `refresh` mutex and rate-limited by [`JWKS_REFRESH_COOLDOWN`], and
    /// the fetch runs *without* holding the `keys` lock so already-cached keys
    /// keep verifying in parallel.
    pub async fn decoding_key(&self, kid: &str) -> anyhow::Result<DecodingKey> {
        // Fast path: cached key. Not blocked by an in-flight refresh, so a token
        // signed with a still-cached (e.g. pre-rotation) key verifies even while
        // a refetch is happening.
        if let Some(key) = lookup(&*self.keys.read().await, kid) {
            return Ok(key);
        }
        // Miss: coordinate a single refresh via the *refresh* lock — not the
        // keys lock — so readers above are never blocked.
        let mut last = self.refresh.lock().await;
        // Double-check: another refresher may have populated the key while we
        // were waiting for the lock.
        if let Some(key) = lookup(&*self.keys.read().await, kid) {
            return Ok(key);
        }
        if matches!(*last, Some(t) if t.elapsed() < JWKS_REFRESH_COOLDOWN) {
            anyhow::bail!("no JWKS key for kid {kid} (refreshed recently)");
        }
        // Fetch without holding the keys lock; swap the new set in only briefly.
        let keys = self.fetch().await?;
        *self.keys.write().await = keys;
        *last = Some(Instant::now());
        lookup(&*self.keys.read().await, kid).ok_or_else(|| anyhow!("no JWKS key for kid {kid}"))
    }
}

/// Build the decoding key for `kid` from the cached JWKS, if present.
fn lookup(keys: &JwkSet, kid: &str) -> Option<DecodingKey> {
    DecodingKey::from_jwk(keys.find(kid)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys() -> JwkSet {
        serde_json::from_value(serde_json::json!({ "keys": [{
            "kty": "EC", "crv": "P-256", "alg": "ES256", "use": "sig", "kid": "k1",
            "x": "dME3cxH7hUJRDo67AWPSaaC4F1l5AefdtO4C7pg6B8o",
            "y": "8Ca83M3gwhwwKJwxUpgXDrIL_Wp-IXfOLfjtK8ubuqo",
        }]}))
        .unwrap()
    }

    #[tokio::test]
    async fn finds_cached_keys_and_refuses_unknown_kid_within_cooldown() {
        let cache = JwksCache::from_keys(keys());
        assert!(cache.decoding_key("k1").await.is_ok());
        // A miss would refetch, but the cooldown is running: no network call.
        let err = cache.decoding_key("k2").await.err().unwrap();
        assert!(err.to_string().contains("refreshed recently"), "{err}");
    }
}
