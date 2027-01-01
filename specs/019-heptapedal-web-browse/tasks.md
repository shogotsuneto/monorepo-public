# Tasks: Sign In and Browse on heptapedal's Next Frontend

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md),
[data-model.md](data-model.md), [contracts/core-api.md](contracts/core-api.md),
[contracts/frontend.md](contracts/frontend.md), [quickstart.md](quickstart.md)

**Tests**: yes (constitution VI): the `/v1` tests and each browser test are written first and seen to
fail before the code that makes them pass.

Paths are under `projects/heptapedal/` unless they start with `specs/`.

## Phase 1: Setup

- [X] T001 Open the draft pull request and ask for the go-ahead

## Phase 2: Foundational — the test harness for the frontend

- [X] T002 Write the browser test's fixture in `web/e2e/fixture.ts` (research R8): a test account and
  password, a second account with no entries, the test publishable key, one token per account and one
  token the fake core refuses; entries per [data-model.md](data-model.md) (Entry.id, Entry.text,
  Entry.tags, Entry.language, Entry.updated_at; Link.prompt_id, Link.story_id, Link.notes): two
  stories and two prompts in Latin and Japanese script, one link with a note, one link with `null`
  notes, one link whose story is not in the list
- [X] T003 [P] Write the fake GoTrue in `web/e2e/fake-supabase.ts` (contracts/frontend.md, "Sign-in"),
  answering `500` for one fixture account (in place of a switch: research, "Found during
  implementation"):
  `POST /auth/v1/token?grant_type=password` checks the `apikey` header and the fixture's credentials,
  answers `{access_token, token_type, expires_in}` or `400 {"error":"invalid_grant"}`; listens on a
  free port on 127.0.0.1 and returns its URL and a stop function
- [X] T004 [P] Write the fake core in `web/e2e/fake-core.ts` (contracts/core-api.md): `GET /v1/browse`
  answers the fixture for the account's token, empty arrays for the empty account, `401` with
  `WWW-Authenticate: Bearer` for any other token or none; `500` for one fixture account's token; free
  port, URL and stop function as T003 (shared helper `web/e2e/listen.ts`)
- [X] T005 Start both fakes in `web/e2e/setup.ts` before the app, set `SUPABASE_URL`,
  `SUPABASE_PUBLISHABLE_KEY`, `HEPTA_CORE_URL` and `HEPTA_COOKIE_SECURE=false` for the app's process
  (research R8), and stop them after the tests; make `web/e2e/server.ts` tell Next its own address
  (research, "Found during implementation"); list `web/lib/**` in the targets' sources in
  `web/BUILD.bazel` (`APP_SRCS`); `bazel test //projects/heptapedal/web:e2e` still passes with the
  existing home test

## Phase 3: User Story 1 — sign in and see your entries (P1)

**Goal**: a user signs in on the frontend and sees their stories, prompts and links, fetched by the
frontend's server from the core's `/v1/browse`.

**Independent test**: `bazel test //projects/heptapedal/web:e2e //projects/heptapedal/crates/server:hepta_test`.

### Tests first

- [X] T006 [P] [US1] Write the `/v1` tests in `crates/server/src/api/browse.rs` (research R9): a valid
  session token (signed with the test key of `auth::agent::tests`) gets `200` with the shape of
  contracts/core-api.md (newest `updated_at` first, RFC 3339 UTC, `notes` `null` kept), and the fake
  `BrowseSource` was asked for the token's `sub` only; a user with nothing gets three empty arrays;
  a failing source gets `500 {"error":"internal"}`; see them fail (no router yet)
- [X] T007 [P] [US1] Write `web/e2e/browse.spec.ts`, first part: `/browse` without a session goes to
  `/login?next=/browse`; signing in with the fixture's account lands on `/browse` and shows the
  sections "Stories" and "Prompts" with each fixture entry's text, tags, language and date
  (`YYYY-MM-DD`), each link's other end and note, and not the link whose story is missing; the empty
  account sees "Nothing saved yet." in both sections; the session cookie is `HttpOnly`
  (`context.cookies()`) and `document.cookie` does not hold it; see them fail (no pages yet)

### Core

- [X] T008 [US1] Add a public raw-token method to `Verifier` in `crates/server/src/auth/session.rs`
  (research R2), used by `resolve` too, so the cookie path and the bearer path verify the same way;
  existing session tests still pass
- [X] T009 [US1] Write the `/v1` router in `crates/server/src/api/mod.rs`: the bearer check (reuse
  the `bearer` parsing of `auth/mcp.rs`, moved where both can use it), the `BrowseSource` trait and its
  `PgPool` implementation calling `hepta_core::story::list_stories`, `prompt::list_prompts` (limit
  1000) and `link::list_links`; JSON types and handler in `crates/server/src/api/browse.rs` per
  [data-model.md](data-model.md) (Entry.updated_at as RFC 3339 UTC, Link.notes nullable); errors logged
  without the token
- [X] T010 [US1] Nest `/v1` beside `/mcp`, outside the cookie gate, in `crates/server/src/main.rs`
  (research R1), with a pointer comment to `specs/019-heptapedal-web-browse/research.md`; T006 passes

### Frontend

- [X] T011 [P] [US1] Write `web/lib/settings.ts` (contracts/frontend.md, "Settings"; server only,
  read per request, a missing one reported by name) and `web/lib/session.ts` (cookie name and
  attributes per research R4)
- [X] T012 [P] [US1] Write `web/lib/core.ts`: `GET {HEPTA_CORE_URL}/v1/browse` with the bearer and
  `cache: "no-store"`; result "ok" with the checked body, "unauthorized" on `401`, "failed" otherwise,
  including a body that does not match contracts/core-api.md
- [X] T013 [US1] Write `web/app/login/page.tsx` and `web/app/login/actions.ts` (contracts/frontend.md,
  "Pages" and "Sign-in"): the form with `next` carried through; the action calls GoTrue, sets the
  cookie with `Max-Age` = `expires_in`, redirects to a safe `next` or `/browse`; it logs neither the
  password nor the token (spec FR-011), only the outcome
- [X] T014 [US1] Write `web/app/browse/page.tsx` (research R5): redirect without a cookie; the two
  sections per data-model.md (the date part of Entry.updated_at; under a story its prompts, under a
  prompt its stories, with Link.notes; links with a missing end left out); "Nothing saved yet."; T007
  passes
- [X] T015 [US1] Link "Browse" to `/browse` in the home page's navigation (`web/app/page.tsx`) and let
  `web/e2e/home.spec.ts` accept `/` or `/browse` (research R10)

## Phase 4: User Story 2 — wrong password, expired session, sign-out (P2)

**Goal**: the unhappy paths and sign-out behave as contracts/frontend.md says.

**Independent test**: `bazel test //projects/heptapedal/web:e2e`.

- [X] T016 [US2] Add to `web/e2e/browse.spec.ts`: a wrong password stays on `/login` with "That email
  and password were not accepted." and sets no cookie; a session cookie holding the token the fake core
  refuses sends `/browse` to `/login?next=/browse`; "Sign out" leads to `/login`, removes the cookie,
  and `/browse` then asks to sign in; with the fake core answering `500`, `/browse` shows "Your
  entries could not be loaded. Try again later."; with the fake GoTrue answering `500`, sign-in stays
  on `/login` with "Sign-in is not available right now. Try again later." and sets no cookie; a `next` of `//example.com` after sign-in lands on
  `/browse`; see the new cases fail
- [X] T017 [US2] Handle them (logging causes without the password or token, spec FR-011) in `web/app/login/actions.ts`, `web/app/login/page.tsx` (both error
  messages), `web/app/browse/page.tsx` (`401` → sign-in, other failures → the message) and a sign-out
  action in `web/app/browse/actions.ts` with its button; T016 passes

## Phase 5: User Story 3 — the core's API on its own (P3)

**Goal**: the API refuses every credential that is not a valid session.

**Independent test**: `bazel test //projects/heptapedal/crates/server:hepta_test`.

- [X] T018 [US3] Add to the tests in `crates/server/src/api/browse.rs`: no `Authorization`, another
  scheme, an empty token, a malformed token, one signed by an unknown key, an expired one, one with an
  OAuth `client_id` → each `401` with `WWW-Authenticate: Bearer`, body `{"error":"unauthorized"}`,
  and the source never called; fix what fails

## Phase 6: Polish and cross-cutting

- [X] T019 [P] Set the development server's port to 3001 in `web/BUILD.bazel` (`dev` target,
  research R7) and add `HEPTA_CORE_URL` to `.envrc.example`
- [X] T020 [P] Update `web/README.md` (settings, the local run with the core, the stand-ins in the
  browser test) and `README.md` (the `/v1` surface in "Architecture", the new frontend's local run in
  "In this repository") (spec FR-013)
- [X] T021 Run the failing checks of quickstart section 2 (a changed fake entry fails `e2e`; a `/v1`
  router that skips the token check fails `hepta_test`) and put both back
- [X] T022 Run `bazel test //...` and `bazel build --config=lint //...`; confirm the lockfiles are
  unchanged
- [X] T023 Run the host block of quickstart section 4 in the container as far as it can go (the
  tests, lint and the two servers' start with a stand-in environment; no Supabase there), check it
  parses under bash 3.2 rules and reaches its last line, then give it to the maintainer; record the
  answer
- [X] T024 Confirm `tasks.md` matches what was built; update issue #37 (link spec 019, mark the data
  path and sign-in as settled); mark the pull request ready with the decisions made without asking

## Dependencies

- Phase 2 (harness) before the browser tests (T007, T016); T006 needs nothing from the frontend.
- US1: T006 → T008 → T009 → T010; T007 → T011/T012 → T013 → T014 → T015.
- US2 needs US1's pages. US3 needs T009's router and can run after T010, beside US2.
- Polish after the stories.

## Parallel examples

- T003 and T004 (two fakes, two files).
- T006 (Rust tests) beside T007 (browser tests); T011 beside T012.
- T019 beside T020.

## Implementation strategy

US1 alone is the slice's value (sign in, see the list) and is the MVP; US2 makes it usable day to
day; US3 hardens the API. All three go in this pull request.
