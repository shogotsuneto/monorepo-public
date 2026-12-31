# Feature Specification: Sign In and Browse on heptapedal's Next Frontend

**Feature Branch**: `feature/019-heptapedal-web-browse`

**Created**: 2026-12-31

**Status**: Draft

**Input**: The maintainer's request in the conversation with the agent, 2026-12-31 (translated from
Japanese): go ahead with the first step of the plan in issue #37: sign in and show one read-only page,
the equivalent of today's `/browse`, through the frontend's server and an API of the Rust core. The
picture below was shared in the conversation and the maintainer said to go on to the spec.

## Background

- **Where things stand**: spec 017 added the Next.js frontend at `projects/heptapedal/web/` as a
  framework only (one placeholder page, Bazel build, checks and a browser test). It left how the
  frontend gets data and how users sign in "to the first feature that needs data". This is that
  feature.
- **Today's web surface**: the Leptos UI, served by the Rust `hepta` process, signs users in with
  Supabase (email and password), keeps the access token in an HttpOnly cookie, and verifies it on
  every request against Supabase's signing keys to find the user. Its `/browse` page lists every
  story and prompt the user owns, newest edit first, each with the entries it is linked to and the
  link's note. It gets that data through Leptos server functions at `/api`, which only the Leptos UI
  is meant to call.
- **Direction** (the maintainer's, recorded in spec 017 and issue #37): the Rust side is the core,
  and the Next.js server is a backend-for-frontend (BFF) in front of it. The Next.js frontend replaces
  the Leptos UI in the end; until then the Leptos UI stays the served one.

## Clarifications

### Session 2026-12-31 (shared in the conversation before the spec)

- Q: What is the first step? → A: Sign in on the new frontend and see your own stories and prompts,
  read-only, like today's `/browse`, with the Next.js server calling an API of the Rust core.
- Q: Does the browser talk to the Rust server? → A: No. Only the Next.js server does.

### Session 2026-12-31 (clarify)

- Q: Does the new `/browse` show exactly what today's Leptos `/browse` shows? → A: Yes: stories and
  prompts in two sections, newest edit first, each with text, tags, language, last-edit date and its
  linked entries with the link's note. Other views (fewer fields, filters) wait for later features.
- Q: Is signing out part of this slice? → A: Yes: a sign-out button on `/browse` that ends the session
  in this browser and returns to the sign-in page.
- Q: Does the maintainer check the real path on the host (macOS) with one block to paste? → A: Yes:
  one block in the quickstart starts the database, the core and the new frontend and runs
  `bazel test` for the frontend on macOS; then, in the browser, the maintainer signs in, compares the
  list with the Leptos `/browse` and signs out. The container cannot reach Supabase (not on its
  firewall's list), and the browser test's setup changes on macOS too.
- Viewpoints settled without a question: who operates each step and how much is manual are in "Who
  Does What" (from the picture and the answer above); the inputs a person types are their own
  credentials and the frontend server's local settings, everything else is written by the agent or
  generated for tests; where secrets and private strings pass is under "Secrets and private strings".

## Who Does What *(mandatory)*

| Step | Who | By hand or automatic |
|---|---|---|
| Write the core's read API, the frontend's sign-in and browse pages, and their tests | Agent in the container | Within this spec |
| Build and test both halves, including a browser test from sign-in to the list | CI, in `bazel test //...` | Automatic |
| Sign in on the new frontend and read the list | A person (the user) | In the browser |
| Set the frontend server's settings for a local run (where Supabase and the core are, the Supabase publishable key) | A person | Typed once into the local environment, never committed |
| Check the whole path once against a real Supabase project and database, and the frontend's tests on macOS | The maintainer | On the host: pastes one block from the quickstart, then signs in, compares with the Leptos `/browse` and signs out |

**Worked example**: The user opens `/browse` on the new frontend without being signed in and is sent
to `/login`. They type their email and password. The frontend's server checks them with Supabase and
keeps the resulting session in a cookie the page's scripts cannot read, then sends the user back to
`/browse`. To draw the page, the frontend's server asks the core for "this user's entries", passing
the session's token. The core checks the token the way it already does, finds the user, and answers
with their stories, their prompts and the links between them. The user sees two sections, Stories and
Prompts, each entry with its text, tags, language, last-edit date and the entries it is linked to.

**Manual work left to a person**: typing their own credentials to sign in; setting the frontend
server's local settings; the maintainer's one check on the host against real services, which
automated tests and the container cannot reach (no Supabase project or database in the tests, no
Supabase on the container's firewall list).

**Secrets and private strings**:

- The user's password passes from the sign-in form to the frontend's server and on to Supabase only;
  it is never stored or logged.
- The session token lives in an HttpOnly cookie and in the frontend server's request to the core; it
  is never given to the page's scripts or written to logs.
- The Supabase publishable key and the addresses of Supabase and the core are settings of the
  frontend's server, typed by a person into the local environment; none is committed.
- Automated tests use made-up users, entries and signing keys generated for the test.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Sign in and see your entries (Priority: P1)

A user with an existing account opens the new frontend, signs in with their email and password, and
sees everything they have saved: their stories and prompts, newest edit first, each with the entries
it is linked to.

**Why this priority**: It is the whole slice: it settles how the frontend signs users in and how it
gets data from the core, which every later feature builds on.

**Independent Test**: In the browser test, with stand-ins for Supabase and the core, sign in as a
test user and check that the list shows that user's entries and links.

**Acceptance Scenarios**:

1. **Given** a user who is not signed in, **When** they open `/browse`, **Then** they are sent to the
   sign-in page.
2. **Given** the sign-in page, **When** the user types a correct email and password, **Then** they
   reach `/browse` and see their stories and prompts with their links.
3. **Given** a signed-in user with no entries, **When** they open `/browse`, **Then** they see that
   there is nothing saved yet, not an error.
4. **Given** a signed-in user, **When** the page is drawn, **Then** it shows only entries that user
   owns.

---

### User Story 2 - A wrong password, an expired session, signing out (Priority: P2)

A user who types a wrong password is told so and can try again; a user whose session has expired is
sent back to sign in rather than shown an error; a user who signs out has to sign in again.

**Why this priority**: Without it the slice works only on the happy path; with it, the sign-in is
usable day to day.

**Independent Test**: In the browser test, sign in with a wrong password and check the message; open
`/browse` with an expired session and check the redirect; sign out and check that `/browse` asks to
sign in again.

**Acceptance Scenarios**:

1. **Given** the sign-in page, **When** the user types a wrong email or password, **Then** they stay
   on the sign-in page with a message that the credentials were not accepted, and no session is kept.
2. **Given** a session that has expired or whose token the core does not accept, **When** the user
   opens `/browse`, **Then** they are sent to the sign-in page.
3. **Given** a signed-in user on `/browse`, **When** they press the sign-out button, **Then** they are
   on the sign-in page, and opening `/browse` again sends them to sign in.

---

### User Story 3 - The core's read API stands on its own (Priority: P3)

The core answers "this user's entries" for any caller that presents a valid session token, and
refuses a missing or invalid one, so that later features and clients can use the same API.

**Why this priority**: The browser test covers it only through stand-ins; its own tests show the real
core behaves as the frontend expects.

**Independent Test**: The core's tests call the API with a valid token, an invalid one and none, and
check the answers.

**Acceptance Scenarios**:

1. **Given** a valid session token, **When** the API is called, **Then** it returns that user's
   stories, prompts and links, and nothing of other users.
2. **Given** a missing, malformed, expired or wrongly signed token, **When** the API is called,
   **Then** it refuses the request without returning any entries.

### Edge Cases

- Supabase or the core cannot be reached: the user sees a short error message on the page, not a
  stack trace or a blank page; a sign-in attempt that cannot reach Supabase says so and keeps no
  session.
- An entry whose link points to an entry missing from the list (for example removed in between): the
  page still draws, without that link.
- A user with many entries: the page shows them all, up to the same upper bound the Leptos page uses.
- Entries in different languages and scripts are shown as written.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The frontend MUST have a sign-in page taking an email and a password, checked with
  Supabase by the frontend's server.
- **FR-002**: After a successful sign-in, the frontend MUST keep the session in a cookie the page's
  scripts cannot read, and MUST send the user to the page they asked for (`/browse` by default).
- **FR-003**: The frontend's `/browse` page MUST send a user without a valid session to the sign-in
  page.
- **FR-004**: The `/browse` page MUST show the signed-in user's stories and prompts in two sections,
  newest edit first, each entry with its text, tags, language, last-edit date and the entries it is
  linked to with the link's note: the same content as today's Leptos `/browse`.
- **FR-005**: The frontend MUST get that data from the core through its server; the browser MUST NOT
  call the core.
- **FR-006**: The core MUST offer a read API returning one user's stories, prompts and links, for a
  caller presenting that user's session token, verified the way the core already verifies the Leptos
  session.
- **FR-007**: The core's API MUST refuse a missing or invalid token and MUST NOT return data of any
  user other than the token's.
- **FR-008**: The core's API MUST be separate from the Leptos UI's `/api`, and adding it MUST NOT
  change the Leptos UI's pages, sign-in or behaviour.
- **FR-009**: A wrong password MUST leave the user on the sign-in page with a message, and an expired
  or refused session MUST send them back to sign in.
- **FR-010**: The `/browse` page MUST have a sign-out button that removes the session from this
  browser and sends the user to the sign-in page. Like the Leptos UI's sign-out, it does not revoke
  the token at Supabase: a copy of the token taken before sign-out stays valid until it expires.
- **FR-011**: Neither the password nor the session token MUST appear in logs, in the page's scripts or
  in anything committed.
- **FR-012**: `bazel test //...` MUST include a browser test from sign-in to the list, run against
  stand-ins for Supabase and the core, and tests of the core's API; neither needs a network, a
  Supabase project or a database outside the test.
- **FR-013**: The frontend's README and heptapedal's README MUST say how to run the new frontend
  locally against a running core and Supabase, and which settings it needs.

### Key Entities

- **Session**: the proof that a user signed in; issued by Supabase, kept by the frontend's server in
  a cookie, passed to the core with each request, and resolving to one user.
- **Entry**: a story or a prompt the user owns, with text, tags, language and last-edit date.
- **Link**: a pairing of one prompt and one story, with an optional note on how the story answers the
  prompt.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A user with an existing account goes from opening `/browse` to seeing their list in one
  sign-in, with no other step.
- **SC-002**: For the same account, the new `/browse` shows the same stories, prompts and links as the
  Leptos `/browse`, and sign-out works (checked once by hand by the maintainer on the host).
- **SC-003**: The host block passes on macOS: the services start and the frontend's `bazel test`
  passes.
- **SC-004**: The browser test from sign-in to the list, the wrong-password case, the
  expired-session case and sign-out pass in `bazel test //...`, on CI and in the container, without a network.
- **SC-005**: Changing what the core returns for an entry (for example its text) makes the browser
  test fail, and a request to the core's API with no or a bad token is refused in its tests.
- **SC-006**: The Leptos UI's existing tests pass unchanged.

## Assumptions

- Defaults chosen by the agent, open to change:
  - The frontend signs users in with Supabase itself and does not share the Leptos sign-in or cookie.
    Sharing them would mean serving both from one origin, which is a deployment decision still open
    (issue #37).
  - The core's new API is mounted apart from the Leptos `/api`, under its own versioned prefix (for
    example `/v1`), as JSON over HTTP with the session token as a bearer credential.
  - The frontend keeps only the Supabase access token, as the Leptos UI does: no refresh, so a session
    ends when the token expires and the user signs in again.
  - Automated tests use stand-ins: a small fake Supabase sign-in and a fake core in the browser test,
    and test signing keys in the core's tests. The real path is checked once by hand.
  - Sign-in and browse are reached directly by URL; the placeholder home page's navigation gains no
    links yet (spec 017 left links to the features' own specs), or a link to `/browse` if that
    proves natural.
- Out of scope: sign-up, password reset, sign-in with other providers, editing, search, tag filters,
  token management, deployment of the new frontend, and any change to the Leptos UI.
- The person's account is an existing Supabase user of heptapedal; the frontend uses the same
  Supabase project as the core.
