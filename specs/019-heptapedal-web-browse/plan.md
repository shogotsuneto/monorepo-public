# Implementation Plan: Sign In and Browse on heptapedal's Next Frontend

**Branch**: `feature/019-heptapedal-web-browse` | **Date**: 2026-12-31 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/019-heptapedal-web-browse/spec.md`

## Summary

The `hepta` process gains a read API, `GET /v1/browse`, nested beside `/mcp` outside the Leptos
cookie gate. It takes the user's Supabase access token as a bearer, verifies it with the existing
session `Verifier`, and returns the same stories, prompts and links the Leptos `/browse` shows, as
JSON. The Next.js frontend gains `/login` (a server action calling GoTrue's password grant, keeping
the access token in its own HttpOnly cookie), `/browse` (a server component calling the core from the
server) with a sign-out action, and a link from the home page. The browser test runs the production
build against a fake GoTrue and a fake core; the core's API is tested in `hepta_test` with the test
signing keys already there. No new dependency on either side. Choices and alternatives are in
[research.md](research.md).

## Technical Context

**Language/Version**: Rust (workspace edition 2024, toolchain pinned in `MODULE.bazel`); TypeScript
6.0 on Node 24 (spec 017)

**Primary Dependencies**: existing only: axum, `hepta-core`, `hepta-jwks`, jsonwebtoken, serde on
the Rust side; Next.js 16.5 (App Router, server actions), React 19.3, Tailwind 4.3.5 on the frontend

**Storage**: the existing Postgres tables through `hepta-core` (read only); no migration

**Testing**: `rust_test` `hepta_test` (in-process router calls, test keys); Playwright `e2e` with two
Node stand-in servers; `tsc` `typecheck`; lint (clippy, rustfmt, ESLint)

**Target Platform**: Linux server (the `hepta` process); browsers; build and tests on Linux x86-64
(CI), Linux arm64 (container), macOS arm64 (host)

**Project Type**: web service (Rust) and web application (Next.js), inside an existing project

**Performance Goals**: the list draws in one round trip from the frontend's server to the core; the
browser test target stays under a minute with a warm cache (spec 017 SC-003)

**Constraints**: no network, Supabase or database in `bazel test`; no secret committed; the Leptos UI
unchanged (FR-008); the token never logged nor given to the page's scripts (FR-011)

**Scale/Scope**: one API route, two pages and two server actions, about fifteen files changed or added

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Status |
|---|---|---|
| I. Bazel is the source of truth | Both halves and their tests are existing Bazel targets extended (`hepta`, `hepta_test`, `build`, `typecheck`, `e2e`); no `no-sandbox` exception. | Pass |
| II. One version rule | No new crate or npm package; `fetch` and Next's own APIs only. | Pass |
| III. Self-contained projects | All code under `projects/heptapedal/`; the API is the project's own seam between its core and its frontend. | Pass |
| IV. Publishable by design | No secret in code, tests or docs: settings come from the environment, tests use made-up accounts and generated keys; nothing deploys. English throughout. | Pass |
| V. Lockfiles committed | No dependency change; lockfiles stay as they are (checked by `npm_versions_test` and the Cargo pins). | Pass |
| VI. Test first | The `/v1` tests and the new browser tests are written first and seen to fail (no route, no page) before the code. | Pass |
| Development workflow, roles | The maintainer's host check and the settings a person types are in the spec's "Who Does What". | Pass |

Re-checked after Phase 1: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/019-heptapedal-web-browse/
├── plan.md              # This file
├── research.md          # Decisions R1–R10
├── data-model.md        # Session, entry, link as they travel
├── quickstart.md        # Checks, local run, host block
├── contracts/
│   ├── core-api.md      # GET /v1/browse
│   └── frontend.md      # Pages, cookie, settings
└── tasks.md             # /speckit-tasks
```

### Source Code (repository root)

```text
projects/heptapedal/
├── .envrc.example                   # + HEPTA_CORE_URL
├── README.md                        # the new frontend's local run, the /v1 surface
├── crates/server/src/
│   ├── main.rs                      # nest /v1 beside /mcp
│   ├── auth/session.rs              # Verifier: public raw-token verify
│   └── api/
│       ├── mod.rs                   # /v1 router, bearer check, BrowseSource trait + PgPool impl
│       └── browse.rs                # GET /v1/browse, JSON types; tests
└── web/
    ├── BUILD.bazel                  # dev on port 3001; new sources in the targets' srcs
    ├── README.md                    # settings, local run
    ├── app/
    │   ├── page.tsx                 # nav link to /browse
    │   ├── login/page.tsx           # sign-in form
    │   ├── login/actions.ts         # sign-in server action
    │   ├── browse/page.tsx          # the list, sign-out button
    │   └── browse/actions.ts        # sign-out server action
    ├── lib/
    │   ├── settings.ts              # environment settings (server only)
    │   ├── session.ts               # cookie name and attributes
    │   └── core.ts                  # client for GET /v1/browse, response check
    └── e2e/
        ├── fake-supabase.ts         # stand-in GoTrue
        ├── fake-core.ts             # stand-in core
        ├── fixture.ts               # test accounts, entries, links
        ├── setup.ts                 # starts the fakes, sets the settings, then the app
        ├── home.spec.ts             # nav link accepts /browse
        └── browse.spec.ts           # the new browser tests
```

**Structure Decision**: the API goes in the server crate as a module beside `mcp`, because it is
another surface of the same process over `hepta-core` (research R1). Frontend code shared by pages
goes in `web/lib/`, server-only.

## Complexity Tracking

No violations.
