//! `GET /v1/browse`: everything the user owns, as the Leptos `/browse` shows
//! it (stories, prompts, the links between them). Contract:
//! specs/019-heptapedal-web-browse/contracts/core-api.md.

use std::future::Future;

use axum::{
    Json,
    extract::State,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use sqlx::PgPool;
use time::{OffsetDateTime, UtcOffset};
use uuid::Uuid;

use super::{ApiState, ApiUser, internal};

/// Upper bound on rows per kind, the Leptos page's (`crates/app/src/browse.rs`).
const LIST_LIMIT: i64 = 1000;

/// One story or prompt.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    pub id: Uuid,
    pub text: String,
    pub tags: Vec<String>,
    pub language: String,
    /// RFC 3339, in UTC.
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

/// One prompt↔story link.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Link {
    pub prompt_id: Uuid,
    pub story_id: Uuid,
    pub notes: Option<String>,
}

/// The whole answer of `GET /v1/browse`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Browse {
    pub stories: Vec<Entry>,
    pub prompts: Vec<Entry>,
    pub links: Vec<Link>,
}

/// Where the browse data comes from: [`PgBrowse`] in the server, a fake in the
/// tests (the server's tests have no database).
pub trait BrowseSource {
    /// One user's stories and prompts (newest edit first) and links.
    fn browse(&self, user_id: Uuid) -> impl Future<Output = anyhow::Result<Browse>> + Send;
}

/// [`BrowseSource`] over the database, through `hepta-core`: the same queries
/// as the Leptos page's `browse_all`.
#[derive(Clone)]
pub struct PgBrowse(pub PgPool);

impl BrowseSource for PgBrowse {
    async fn browse(&self, user_id: Uuid) -> anyhow::Result<Browse> {
        let stories = hepta_core::story::list_stories(&self.0, user_id, LIST_LIMIT).await?;
        let prompts = hepta_core::prompt::list_prompts(&self.0, user_id, LIST_LIMIT).await?;
        let links = hepta_core::link::list_links(&self.0, user_id).await?;
        Ok(Browse {
            stories: stories
                .into_iter()
                .map(|s| entry(s.id, s.text, s.tags, s.language, s.updated_at))
                .collect(),
            prompts: prompts
                .into_iter()
                .map(|p| entry(p.id, p.text, p.tags, p.language, p.updated_at))
                .collect(),
            links: links
                .into_iter()
                .map(|l| Link {
                    prompt_id: l.prompt_id,
                    story_id: l.story_id,
                    notes: l.notes,
                })
                .collect(),
        })
    }
}

fn entry(
    id: Uuid,
    text: String,
    tags: Vec<String>,
    language: String,
    updated_at: OffsetDateTime,
) -> Entry {
    Entry {
        id,
        text,
        tags,
        language,
        updated_at: updated_at.to_offset(UtcOffset::UTC),
    }
}

pub async fn browse<S: BrowseSource + Send + Sync>(
    State(state): State<ApiState<S>>,
    ApiUser(user): ApiUser,
) -> Response {
    match state.source.browse(user.id).await {
        Ok(data) => Json(data).into_response(),
        Err(e) => internal("browse", e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::Verifier;
    use crate::auth::agent::tests::{KEY_A, jwks, sign_with};
    use axum::Router;
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode, header};
    use serde_json::{Value, json};
    use std::sync::{Arc, Mutex};
    use tower::ServiceExt;

    const SUPABASE_URL: &str = "https://project.supabase.co";
    const USER: &str = "6f1e8c1a-3b0e-4b9c-9a51-2f7d3c4b5a69";

    /// Answers `data` (or fails) and records which users it was asked for.
    #[derive(Clone, Default)]
    struct Fake {
        data: Browse,
        fail: bool,
        asked: Arc<Mutex<Vec<Uuid>>>,
    }

    impl BrowseSource for Fake {
        async fn browse(&self, user_id: Uuid) -> anyhow::Result<Browse> {
            self.asked.lock().unwrap().push(user_id);
            if self.fail {
                anyhow::bail!("the database is down");
            }
            Ok(self.data.clone())
        }
    }

    fn app(fake: Fake) -> Router {
        let verifier = Verifier::with_keys(SUPABASE_URL, jwks("a", &KEY_A));
        Router::new().nest("/v1", super::super::router(Arc::new(verifier), fake))
    }

    /// What Supabase puts in a signed-in user's access token (the part read).
    fn session_claims() -> Value {
        let now = jsonwebtoken::get_current_timestamp();
        json!({
            "iss": format!("{SUPABASE_URL}/auth/v1"), "sub": USER,
            "aud": "authenticated", "email": "user@example.com",
            "iat": now, "exp": now + 3600,
        })
    }

    fn session_token() -> String {
        sign_with(&KEY_A, "a", Some("JWT"), &session_claims())
    }

    async fn get(app: Router, authorization: Option<&str>) -> (StatusCode, Option<String>, Value) {
        let mut req = Request::get("/v1/browse");
        if let Some(a) = authorization {
            req = req.header(header::AUTHORIZATION, a);
        }
        let resp = app.oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        let status = resp.status();
        let challenge = resp
            .headers()
            .get(header::WWW_AUTHENTICATE)
            .map(|v| v.to_str().unwrap().to_string());
        let body = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
        (
            status,
            challenge,
            serde_json::from_slice(&body).unwrap_or_default(),
        )
    }

    fn sample() -> Browse {
        let story = Uuid::parse_str("0b9a6f0e-1c2d-4e3f-8a9b-0c1d2e3f4a5b").unwrap();
        let prompt = Uuid::parse_str("1c2d3e4f-5a6b-4c7d-9e8f-a0b1c2d3e4f5").unwrap();
        // A non-UTC timestamp, to see it answered in UTC.
        let edited = OffsetDateTime::parse(
            "2026-12-30T18:15:02+09:00",
            &time::format_description::well_known::Rfc3339,
        )
        .unwrap();
        Browse {
            stories: vec![entry(
                story,
                "熊野古道を歩いた話".into(),
                vec!["travel".into()],
                "ja".into(),
                edited,
            )],
            prompts: vec![entry(
                prompt,
                "Describe a memorable trip.".into(),
                vec![],
                "en".into(),
                edited,
            )],
            links: vec![Link {
                prompt_id: prompt,
                story_id: story,
                notes: None,
            }],
        }
    }

    #[tokio::test]
    async fn answers_the_token_users_entries() {
        let fake = Fake {
            data: sample(),
            ..Fake::default()
        };
        let asked = fake.asked.clone();
        let (status, _, body) = get(app(fake), Some(&format!("Bearer {}", session_token()))).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            body,
            json!({
                "stories": [{
                    "id": "0b9a6f0e-1c2d-4e3f-8a9b-0c1d2e3f4a5b",
                    "text": "熊野古道を歩いた話", "tags": ["travel"], "language": "ja",
                    "updated_at": "2026-12-30T09:15:02Z",
                }],
                "prompts": [{
                    "id": "1c2d3e4f-5a6b-4c7d-9e8f-a0b1c2d3e4f5",
                    "text": "Describe a memorable trip.", "tags": [], "language": "en",
                    "updated_at": "2026-12-30T09:15:02Z",
                }],
                "links": [{
                    "prompt_id": "1c2d3e4f-5a6b-4c7d-9e8f-a0b1c2d3e4f5",
                    "story_id": "0b9a6f0e-1c2d-4e3f-8a9b-0c1d2e3f4a5b",
                    "notes": null,
                }],
            })
        );
        assert_eq!(*asked.lock().unwrap(), vec![Uuid::parse_str(USER).unwrap()]);
    }

    #[tokio::test]
    async fn answers_empty_lists_for_a_user_with_nothing() {
        let (status, _, body) = get(
            app(Fake::default()),
            Some(&format!("Bearer {}", session_token())),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, json!({ "stories": [], "prompts": [], "links": [] }));
    }

    #[tokio::test]
    async fn a_failing_source_is_an_internal_error() {
        let fake = Fake {
            fail: true,
            ..Fake::default()
        };
        let (status, _, body) = get(app(fake), Some(&format!("Bearer {}", session_token()))).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body, json!({ "error": "internal" }));
    }

    /// Every credential that is not a valid session token: `401` with the
    /// bearer challenge, no data, and the source never asked.
    #[tokio::test]
    async fn refuses_anything_but_a_valid_session_token() {
        let expired = {
            let mut c = session_claims();
            c["exp"] = json!(jsonwebtoken::get_current_timestamp() - 3600);
            sign_with(&KEY_A, "a", Some("JWT"), &c)
        };
        let oauth_client = {
            let mut c = session_claims();
            c["client_id"] = json!("some-third-party-app");
            sign_with(&KEY_A, "a", Some("JWT"), &c)
        };
        // Signed by a key the verifier does not hold (kid "b" is unknown to it).
        let unknown_key = sign_with(&KEY_A, "b", Some("JWT"), &session_claims());
        let cases = [
            ("no header", None),
            ("another scheme", Some(format!("Basic {}", session_token()))),
            ("empty token", Some("Bearer ".to_string())),
            ("malformed", Some("Bearer not-a-jwt".to_string())),
            ("unknown key", Some(format!("Bearer {unknown_key}"))),
            ("expired", Some(format!("Bearer {expired}"))),
            ("OAuth client", Some(format!("Bearer {oauth_client}"))),
        ];
        for (case, authorization) in cases {
            let fake = Fake {
                data: sample(),
                ..Fake::default()
            };
            let asked = fake.asked.clone();
            let (status, challenge, body) = get(app(fake), authorization.as_deref()).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{case}");
            assert_eq!(challenge.as_deref(), Some("Bearer"), "{case}");
            assert_eq!(body, json!({ "error": "unauthorized" }), "{case}");
            assert!(asked.lock().unwrap().is_empty(), "{case}");
        }
    }
}
