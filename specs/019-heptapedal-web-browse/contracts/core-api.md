# Contract: the core's read API, `/v1`

Served by the `hepta` process, nested at `/v1`, outside the Leptos cookie gate (research R1). Called
by the frontend's server, never by a browser. JSON, UTF-8.

## Authentication

Every request carries `Authorization: Bearer <token>`, where the token is the Supabase access token
of the user's session (research R2). The server verifies it as it verifies the Leptos session:
signature against the project's JWKS (ES256 or RS256), issuer `{SUPABASE_URL}/auth/v1`, audience
`authenticated`, not expired, no `client_id` claim. The user is the token's `sub`.

| Request | Answer |
|---|---|
| no `Authorization` header, another scheme, or an empty token | `401`, `WWW-Authenticate: Bearer`, body `{"error":"unauthorized"}` |
| a token that fails any check above | `401`, `WWW-Authenticate: Bearer`, body `{"error":"unauthorized"}` |

The token is never logged; a refusal logs its reason without the token.

## `GET /v1/browse`

Everything the user owns, as the Leptos `/browse` shows it.

`200`, body:

```json
{
  "stories": [
    {
      "id": "0b9a…-uuid",
      "text": "Last summer I walked the Kumano Kodo…",
      "tags": ["travel", "japan"],
      "language": "en",
      "updated_at": "2026-12-30T09:15:02Z"
    }
  ],
  "prompts": [
    { "id": "…", "text": "Describe a memorable trip.", "tags": [], "language": "en", "updated_at": "…" }
  ],
  "links": [
    { "prompt_id": "…", "story_id": "…", "notes": "Use the 1-minute version" }
  ]
}
```

- `stories` and `prompts`: newest `updated_at` first, at most 1000 each (the Leptos page's limit).
- `updated_at`: RFC 3339 in UTC (`Z`). The frontend shows its date part, as the Leptos page does.
- `tags`: possibly empty; `notes`: a string or `null`.
- `links`: every link of the user's; either end may be missing from the lists (an entry beyond the
  limit or removed in between), and the frontend then leaves that link out.
- A user with nothing saved gets three empty arrays.
- Only the token's user's rows: the server never takes a user id from the request.

| Failure | Answer |
|---|---|
| the database fails | `500`, body `{"error":"internal"}`; the cause is logged on the server |

Unknown fields may be added later; the frontend ignores fields it does not know. A change that
removes or changes a field goes under a new prefix (`/v2`).
