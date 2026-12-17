//! Per-client rate limiting for the unauthenticated endpoints.
//!
//! `/authorize` needs no credentials, and each call fetches the client's
//! metadata document and stores a pending authorization. Without a limit,
//! anyone can make this server do both as fast as they can send requests. A
//! person signing in calls it a handful of times; the limit sits well above
//! that.
//!
//! A token bucket per client address, held in memory. That is per replica,
//! which is fine at one replica and stays a ceiling (not a guarantee) at more.
//!
//! # Which address
//!
//! Behind a reverse proxy the TCP peer is the proxy, so every client would
//! share one bucket. The proxy appends the address it saw to
//! `X-Forwarded-For`; `trusted_proxy_hops` says how many proxies did so, and
//! the client is the entry that many places from the right. Entries further
//! left were written by the client and are ignored: anyone can send any
//! `X-Forwarded-For` they like.
//!
//! With `trusted_proxy_hops = 0` (direct exposure, local development) the TCP
//! peer is used. If the header has fewer entries than expected the TCP peer is
//! used too, which errs towards one shared bucket rather than trusting the
//! client.
//!
//! IPv6 addresses are bucketed by their /64, the block a single subscriber
//! is usually given, so rotating through one's own addresses does not reset
//! the limit.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

/// How often idle buckets are dropped, so the map holds recent clients only.
const SWEEP_EVERY: Duration = Duration::from_secs(60);

pub struct RateLimiter {
    /// Requests allowed per minute; also the burst size.
    per_minute: u32,
    trusted_proxy_hops: usize,
    state: Mutex<Buckets>,
}

struct Buckets {
    by_client: HashMap<IpAddr, Bucket>,
    last_sweep: Instant,
}

struct Bucket {
    tokens: f64,
    updated: Instant,
}

impl RateLimiter {
    pub fn new(per_minute: u32, trusted_proxy_hops: usize) -> Self {
        Self {
            per_minute,
            trusted_proxy_hops,
            state: Mutex::new(Buckets {
                by_client: HashMap::new(),
                last_sweep: Instant::now(),
            }),
        }
    }

    fn refill_per_sec(&self) -> f64 {
        f64::from(self.per_minute) / 60.0
    }

    /// Take one request from `client`'s bucket at `now`. `Err` carries how
    /// long until the next one is allowed.
    fn take(&self, client: IpAddr, now: Instant) -> Result<(), Duration> {
        let capacity = f64::from(self.per_minute);
        let rate = self.refill_per_sec();
        let mut state = self.state.lock().expect("rate limiter lock poisoned");

        if now.duration_since(state.last_sweep) >= SWEEP_EVERY {
            // A bucket that has refilled completely is the same as no bucket.
            state.by_client.retain(|_, b| {
                b.tokens + now.duration_since(b.updated).as_secs_f64() * rate < capacity
            });
            state.last_sweep = now;
        }

        let bucket = state.by_client.entry(client).or_insert(Bucket {
            tokens: capacity,
            updated: now,
        });
        let elapsed = now.duration_since(bucket.updated).as_secs_f64();
        bucket.tokens = (bucket.tokens + elapsed * rate).min(capacity);
        bucket.updated = now;
        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            Ok(())
        } else {
            Err(Duration::from_secs_f64((1.0 - bucket.tokens) / rate))
        }
    }

    /// The address to count a request against; see the module docs.
    fn client(&self, headers: &HeaderMap, peer: Option<IpAddr>) -> Option<IpAddr> {
        let ip = if self.trusted_proxy_hops == 0 {
            peer
        } else {
            let forwarded: Vec<&str> = headers
                .get_all("x-forwarded-for")
                .iter()
                .filter_map(|v| v.to_str().ok())
                .flat_map(|v| v.split(','))
                .map(str::trim)
                .collect();
            forwarded
                .len()
                .checked_sub(self.trusted_proxy_hops)
                .and_then(|i| forwarded[i].parse().ok())
                .or(peer)
        }?;
        Some(bucket_key(ip))
    }
}

/// An IPv4 address as is; an IPv6 address by its /64 (IPv4-mapped ones as the
/// IPv4 address they carry).
fn bucket_key(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V4(_) => ip,
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => {
                let s = v6.segments();
                IpAddr::V6(Ipv6Addr::new(s[0], s[1], s[2], s[3], 0, 0, 0, 0))
            }
        },
    }
}

/// Middleware: answer `429 Too Many Requests` once the caller's bucket is
/// empty. A request whose address cannot be told at all (no peer address, as
/// in tests that skip `ConnectInfo`) is let through.
pub async fn limit(State(limiter): State<Arc<RateLimiter>>, req: Request, next: Next) -> Response {
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip());
    let Some(client) = limiter.client(req.headers(), peer) else {
        return next.run(req).await;
    };
    // At debug, so a deployment's logs show which address requests are
    // counted against — the way to check `trusted_proxy_hops` is right.
    tracing::debug!(%client, path = %req.uri().path(), "rate limit key");

    match limiter.take(client, Instant::now()) {
        Ok(()) => next.run(req).await,
        Err(wait) => {
            // Rounded up: retrying after a rounded-down wait would be refused again.
            let secs = (wait.as_secs_f64().ceil() as u64).max(1);
            tracing::warn!(%client, retry_after = secs, "rate limited");
            let mut resp = (
                StatusCode::TOO_MANY_REQUESTS,
                format!("Too many requests from this address. Try again in {secs} seconds.\n"),
            )
                .into_response();
            let headers = resp.headers_mut();
            headers.insert(header::RETRY_AFTER, HeaderValue::from(secs));
            headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            resp
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    fn xff(values: &[&str]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for v in values {
            h.append("x-forwarded-for", v.parse().unwrap());
        }
        h
    }

    #[test]
    fn allows_a_burst_then_refills_over_time() {
        let limiter = RateLimiter::new(3, 0);
        let t0 = Instant::now();
        let a = ip("203.0.113.7");
        for _ in 0..3 {
            assert!(limiter.take(a, t0).is_ok());
        }
        let wait = limiter.take(a, t0).unwrap_err();
        assert_eq!(wait.as_secs(), 20, "one request per 20s at 3/min");

        // Another client has its own bucket.
        assert!(limiter.take(ip("203.0.113.8"), t0).is_ok());

        assert!(limiter.take(a, t0 + Duration::from_secs(19)).is_err());
        assert!(limiter.take(a, t0 + Duration::from_secs(21)).is_ok());
    }

    #[test]
    fn idle_buckets_are_swept() {
        let limiter = RateLimiter::new(60, 0);
        let t0 = Instant::now();
        limiter.take(ip("203.0.113.7"), t0).unwrap();
        // Refilled after a second at 60/min; the sweep runs on the next call
        // once SWEEP_EVERY has passed.
        limiter
            .take(ip("203.0.113.8"), t0 + SWEEP_EVERY + Duration::from_secs(1))
            .unwrap();
        let state = limiter.state.lock().unwrap();
        assert!(!state.by_client.contains_key(&ip("203.0.113.7")));
        assert!(state.by_client.contains_key(&ip("203.0.113.8")));
    }

    #[test]
    fn without_proxies_the_peer_is_the_client_and_the_header_is_ignored() {
        let limiter = RateLimiter::new(1, 0);
        let peer = Some(ip("198.51.100.1"));
        assert_eq!(limiter.client(&xff(&["203.0.113.7"]), peer), peer);
    }

    #[test]
    fn behind_one_proxy_the_last_entry_is_the_client() {
        let limiter = RateLimiter::new(1, 1);
        let proxy = Some(ip("10.0.0.5"));
        // Whatever the client put on the left is not trusted.
        assert_eq!(
            limiter.client(&xff(&["1.2.3.4, 203.0.113.7"]), proxy),
            Some(ip("203.0.113.7"))
        );
        // Several header lines are one list.
        assert_eq!(
            limiter.client(&xff(&["1.2.3.4", "203.0.113.7"]), proxy),
            Some(ip("203.0.113.7"))
        );
    }

    #[test]
    fn a_short_or_unusable_header_falls_back_to_the_peer() {
        let proxy = Some(ip("10.0.0.5"));
        assert_eq!(RateLimiter::new(1, 1).client(&xff(&[]), proxy), proxy);
        assert_eq!(
            RateLimiter::new(1, 2).client(&xff(&["203.0.113.7"]), proxy),
            proxy
        );
        assert_eq!(
            RateLimiter::new(1, 1).client(&xff(&["unknown"]), proxy),
            proxy
        );
    }

    #[test]
    fn ipv6_is_bucketed_by_its_64() {
        assert_eq!(
            bucket_key(ip("2001:db8:1:2:aaaa::1")),
            bucket_key(ip("2001:db8:1:2:bbbb::2"))
        );
        assert_ne!(
            bucket_key(ip("2001:db8:1:2::1")),
            bucket_key(ip("2001:db8:1:3::1"))
        );
        assert_eq!(bucket_key(ip("::ffff:203.0.113.7")), ip("203.0.113.7"));
    }
}
