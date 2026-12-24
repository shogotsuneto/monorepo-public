# Feature Specification: Scaffold heptapedal's Next Web Frontend

**Feature Branch**: `feature/017-heptapedal-nextjs-scaffold`

**Created**: 2026-12-24

**Status**: Draft

**Input**: The maintainer's request in the conversation with the agent, 2026-12-24 (translated from
Japanese): prepare a more complete frontend for heptapedal, able to support flashcards, playing
stories as audio and repeat-sentence practice, rebuilt with Next.js. The current Leptos part stays for
some time, with a full migration as the goal. For now, build the framework only: Bazel support, and
end-to-end tests from the start. The picture below was shared in the conversation and the maintainer
said to go on to the spec.

## Background

- **Today's web surface**: heptapedal's browser UI is a Leptos full-stack app (`crates/app`,
  `crates/frontend`) served by the Rust `hepta` process, which also serves MCP. It gets its data
  through Leptos server functions at `/api`, which are not a stable API for another client.
- **Where this is going** (the maintainer's stated direction, not decided here): the Rust side
  becomes the "core", and the new web frontend's server is a backend-for-frontend (BFF) in front of
  it. Features to come on the new frontend: flashcards, audio playback of stories, repeat-sentence
  speaking practice. The Leptos UI is replaced once the new one covers it.
- **First JavaScript in the repository**: no project here has JavaScript or TypeScript yet. The
  constitution already names the place for npm versions (II: the root pnpm catalog) and requires
  everything to be checked by Bazel (I).

## Clarifications

### Session 2026-12-24 (shared in the conversation before the spec)

- Q: What does this change cover? → A: The framework only: one placeholder page, the build, checks
  and local development under Bazel, and browser end-to-end tests. No data, no login, no deployment.
- Q: Does the Leptos UI change? → A: No. It stays as it is until a later migration.
- Q: How will the frontend get data? → A: Not decided now. The direction is Rust as the core and the
  frontend's server as a BFF; the way they talk is decided by the first feature that needs data.

## Who Does What *(mandatory)*

| Step | Who | By hand or automatic |
|---|---|---|
| Write the scaffold, its build and its tests | Agent in the container | Within this spec |
| Build, type-check and test the frontend, run its browser tests | CI, in `bazel test //...` | Automatic |
| Lint the frontend | CI, in the lint build | Automatic |
| Run the frontend locally for development | Agent in the container, or a person | One command |
| Push changes to `.github/workflows/`, if CI needs one | The maintainer | Pushes a diff given by the agent (the agent's token cannot) |
| Allow new download domains in the container firewall, if needed | The maintainer | Adds the domains the agent names to `.devcontainer/init-firewall.sh` |
| Check once on the host that the build, the tests and local development work | The maintainer, on the host (macOS) | Pastes one block given by the agent |

**Worked example**: `bazel test //projects/heptapedal/web/...` builds the frontend, type-checks it,
starts it on a free port, opens `/` in a headless browser and finds the heading "Heptapedal" and a
navigation area; the tests pass. Changing the heading text in the page without changing the test
makes the browser test fail. `bazel run //projects/heptapedal/web:dev` starts a development server
and prints its address; the page opens in a browser, and an edit to the page shows on reload.

**Manual work left to a person**: reviews, the one-time host check, and, only if they turn out to be
needed, a workflow push and firewall domains (both are things the agent cannot do from the container).

**Secrets and private strings**: none. The scaffold reads no credentials and has no data; the tests
use no account.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The new frontend builds and is checked with the rest of the repository (Priority: P1)

A developer (a person or an agent) changes the new frontend and runs the repository's usual checks.
The frontend is built, type-checked and linted by the same commands as every other project, so a
change that breaks it fails those commands.

**Why this priority**: without it the frontend is outside the repository's single definition of
"done" (constitution I), and every later feature would be built on an unchecked base.

**Independent Test**: run `bazel test //...` and the lint build on a clean checkout; both pass and
include the frontend's targets. Introduce a type error, then a lint violation; each makes the
corresponding command fail.

**Acceptance Scenarios**:

1. **Given** a clean checkout, **When** `bazel test //...` runs, **Then** the frontend is built and
   type-checked as part of it, and the run passes.
2. **Given** a type error in the frontend's code, **When** `bazel test //...` runs, **Then** it fails
   and names the frontend's target.
3. **Given** a lint violation in the frontend's code, **When** the lint build runs, **Then** it fails.
4. **Given** the frontend's dependencies, **When** their versions are inspected, **Then** each is
   written once, at the repository's root.

---

### User Story 2 - Browser end-to-end tests run from day one (Priority: P1)

A developer adds a page or a feature later and extends the browser tests next to it. From the start,
a test opens the running frontend in a real (headless) browser and checks what a visitor sees, under
Bazel, locally and in CI alike.

**Why this priority**: the maintainer asked for end-to-end tests from the beginning; the features to
come (flashcards, audio, speaking practice) are mostly behaviour in the browser that only such tests
check.

**Independent Test**: run the frontend's browser test target alone; it starts the app, opens `/`,
and passes. Break the page's heading; the test fails with a message that shows what was expected.

**Acceptance Scenarios**:

1. **Given** the scaffold, **When** the browser test target runs, **Then** it starts the frontend on
   a free port, opens `/`, finds the heading "Heptapedal" and the navigation area, and passes.
2. **Given** the heading was changed without changing the test, **When** the browser test runs,
   **Then** it fails.
3. **Given** two browser test runs at the same time (for example under parallel Bazel jobs),
   **When** both start the frontend, **Then** they do not collide on a port.
4. **Given** CI, **When** `bazel test //...` runs there, **Then** the browser test runs and passes,
   without network access beyond what the build already downloads.

---

### User Story 3 - Local development with one command (Priority: P2)

A developer starts the frontend locally to work on a page and sees changes in the browser.

**Why this priority**: needed to work on the features to come, but the checks (Stories 1 and 2)
matter first.

**Independent Test**: run `bazel run //projects/heptapedal/web:dev`, open the printed address,
edit the page's text, reload, see the change.

**Acceptance Scenarios**:

1. **Given** a checkout, **When** the development command runs, **Then** it starts a development
   server, prints the address, and the placeholder page loads there.
2. **Given** the development server is running, **When** the page's source is edited, **Then** the
   change shows in the browser without restarting the command.

---

### Edge Cases

- The browser the tests need is not present on the machine: it comes with the build (as toolchains
  do), not from a step a person runs separately.
- A download needed by the build is blocked by the container's firewall: the agent stops and names
  the domain for the maintainer to allow; it does not work around the firewall.
- The host is macOS (arm64) while CI and the container are Linux: the build, tests and development
  command work on both.
- Tailwind is already used by the Leptos side at a fixed version: the frontend uses the same version,
  and the repository cannot drift into two by accident.
- Port in use when the development command starts: it fails with a clear message or picks another
  port, and prints which.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The repository MUST contain a new web frontend for heptapedal at
  `projects/heptapedal/web/`, built on Next.js with TypeScript.
- **FR-002**: The frontend MUST serve one placeholder page at `/` with the heading "Heptapedal" and
  an empty navigation area meant for the features to come. It MUST NOT read data, require login, or
  call the Rust server.
- **FR-003**: The existing Leptos UI, the `hepta` server and their build MUST be unchanged in
  behaviour.
- **FR-004**: The frontend MUST be built and type-checked by `bazel test //...`, and linted by the
  repository's lint build (`--config=lint`). A failure in either MUST fail the command.
- **FR-005**: Every npm dependency's version MUST be written once, in the repository's root pnpm
  catalog and lockfile; the frontend references them and pins none of its own (constitution II).
- **FR-006**: Node and every other tool the frontend's build and tests need MUST come with the Bazel
  build; nothing needs installing by hand beyond what the repository already requires.
- **FR-007**: A browser end-to-end test MUST run as a Bazel test target included in `bazel test //...`:
  it starts the built frontend on a free port, opens `/` in a headless browser, and checks the heading
  and the navigation area.
- **FR-008**: The browser used by the end-to-end tests MUST be provided by the build, at a version
  written at the root.
- **FR-009**: `bazel run //projects/heptapedal/web:dev` MUST start a development server that reloads
  on source changes and prints its address.
- **FR-010**: Styling MUST use Tailwind at the same version the Leptos side uses, with one place that
  decides that version or a check that fails when the two differ.
- **FR-011**: The build, the tests and the development command MUST work on Linux (CI and the agent
  container) and on macOS arm64 (the maintainer's host).
- **FR-012**: The frontend's README (or heptapedal's) MUST say what the frontend is for, how to run it
  and its tests, and that the Leptos UI remains the served UI until the migration.
- **FR-013**: The frontend MUST NOT be added to the container image, the Helm chart or the published
  release in this change.

### Key Entities

None: the scaffold holds no data.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On a clean checkout, `bazel test //...` and the lint build both pass, in CI and in the
  agent container, with the frontend's build, type check and browser test among the targets run.
- **SC-002**: A deliberately broken heading, type error and lint violation each make the matching
  check fail (seen once each during implementation, recorded in the pull request).
- **SC-003**: With a warm cache, the frontend's browser test target completes in under 1 minute in the
  agent container.
- **SC-004**: The maintainer's one-time host check (build, browser test, development command) succeeds
  with one pasted block.
- **SC-005**: No npm package has more than one version in the root lockfile.

## Assumptions

- Defaults chosen by the agent, open to change: Playwright with Chromium for browser tests; the
  rules_js family of Bazel rules for Node, pnpm and TypeScript; ESLint for lint; the Next.js App
  Router. The plan records the alternatives considered.
- The first browser test runs against the production build of the frontend (built and started the way
  it would be served), not the development server.
- The placeholder navigation has no links, or links only to `/`; the future features get their pages
  in their own specs.
- How the frontend gets data and authenticates users (the BFF in front of the Rust core, Supabase
  sessions) is left to the first feature that needs data.
- How and where the frontend is deployed (a Node server, a static export, alongside or instead of the
  Leptos UI) is left to a later spec.
- CI may need a change in `.github/workflows/` (for example, system libraries a headless browser
  needs). If so, the maintainer pushes that part.
- The container's firewall may need new domains (npm registry, browser downloads); the agent names
  them and the maintainer adds them.
- The host check follows the earlier specs' form: one block the maintainer pastes on the host.
