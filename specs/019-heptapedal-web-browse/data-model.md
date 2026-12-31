# Data Model: Sign In and Browse on heptapedal's Next Frontend

No new storage: the entries and links are the existing `stories`, `prompts` and
`prompt_story_links` rows, read through `hepta-core`. What is new is how they travel (the core API's
JSON, [contracts/core-api.md](contracts/core-api.md)) and the frontend's session.

## Session (frontend)

| Field | Source | Notes |
|---|---|---|
| access token | Supabase password grant, `access_token` | Kept in the session cookie only ([contracts/frontend.md](contracts/frontend.md)); sent to the core as a bearer |
| lifetime | grant's `expires_in` | The cookie's `Max-Age`; no refresh |

States: none → signed in (successful grant) → none (sign-out deletes the cookie, the cookie expires,
or the core refuses the token, which sends the user to sign in again).

## Entry (story or prompt), as the API returns it

| Field | Type | From |
|---|---|---|
| `id` | UUID string | `stories.id` / `prompts.id` |
| `text` | string | `text` |
| `tags` | string array, possibly empty | `tags` |
| `language` | string (language code) | `language` |
| `updated_at` | RFC 3339, UTC | `updated_at`; the page shows the date part |

Order: newest `updated_at` first; at most 1000 per kind.

## Link, as the API returns it

| Field | Type | From |
|---|---|---|
| `prompt_id` | UUID string | `prompt_story_links.prompt_id` |
| `story_id` | UUID string | `prompt_story_links.story_id` |
| `notes` | string or `null` | `prompt_story_links.notes` |

The page shows, under a story, the text of each prompt linked to it, and under a prompt, the text of
each story, with the link's note; a link whose other end is not in the lists is left out.

## Ownership

Every row returned belongs to the token's user (`sub`); the existing `hepta-core` queries filter by
`user_id`, and the API takes the user only from the verified token.
