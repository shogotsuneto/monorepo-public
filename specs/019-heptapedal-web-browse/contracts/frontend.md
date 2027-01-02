# Contract: the frontend's pages, session and settings

`projects/heptapedal/web/`. What a person and the tests see (research R3–R7).

## Pages

| Path | Without a session | With a session |
|---|---|---|
| `/` | Placeholder page (spec 017); navigation links to `/browse` | Same |
| `/login` | Sign-in form: email, password, "Sign in" button. `?error=credentials` shows "That email and password were not accepted."; `?error=unavailable` shows "Sign-in is not available right now. Try again later."; any other value shows no message. `?next=` is carried through the form | Same form (signing in again replaces the session) |
| `/browse` | Redirect to `/login?next=/browse` | Heading "Browse"; a "Sign out" button; sections "Stories" and "Prompts", each entry with its text, tags, language, date (`YYYY-MM-DD`) and its linked entries' text with the link's note. A section with no entries says "Nothing saved yet." |

`/browse` when the core answers `401`: redirect to `/login?next=/browse`. When the core cannot be
reached, does not answer within 10 seconds, answers another error, or the answer does not have the
contract's shape: the page shows
"Your entries could not be loaded. Try again later." and no entries.

## Sign-in

The form posts to a server action. It sends `{"email","password"}` to
`{SUPABASE_URL}/auth/v1/token?grant_type=password` with header `apikey: {SUPABASE_PUBLISHABLE_KEY}`.

| Answer | Result |
|---|---|
| `200` with `access_token` and `expires_in` | Cookie set (below); redirect to `next` if it starts with `/` and, read as a browser reads a URL, stays on this site (its path and query are kept), otherwise `/browse` |
| `400` (refused grant) | Redirect to `/login?error=credentials` (and `next`); no cookie |
| anything else, no connection, or no answer within 10 seconds | Redirect to `/login?error=unavailable` (and `next`); no cookie |

## Session cookie

| Attribute | Value |
|---|---|
| Name | `__Host-hepta_web_session`; `hepta_web_session` when `HEPTA_COOKIE_SECURE` is `false` or `0` |
| Value | the Supabase access token |
| Flags | `HttpOnly`, `SameSite=Lax`, `Path=/`, `Secure` unless `HEPTA_COOKIE_SECURE` is `false` or `0` |
| Lifetime | `Max-Age` = `expires_in` |

Sign-out (a server action from `/browse`): delete the cookie, redirect to `/login`. Supabase is not
called.

## Settings (server environment, read per request)

| Variable | Required | Meaning |
|---|---|---|
| `SUPABASE_URL` | yes | The Supabase project, as the `hepta` server reads it |
| `SUPABASE_PUBLISHABLE_KEY` | yes | The publishable key, as the `hepta` server reads it |
| `HEPTA_CORE_URL` | yes | Base URL of the `hepta` process (contracts/core-api.md) |
| `HEPTA_COOKIE_SECURE` | no (default secure) | As for the `hepta` server |

None has a `NEXT_PUBLIC_` prefix. A missing required one: sign-in redirects with
`error=unavailable` and `/browse` shows its error message; the server logs the variable's name.

## Development server

`bazel run //projects/heptapedal/web:dev` serves on `http://localhost:3001` (research R7).
