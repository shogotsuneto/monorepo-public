# Feature Specification: Build heptapedal's Browser Bundle with Bazel

**Feature Branch**: `feature/012-heptapedal-site-bazel`

**Created**: 2026-12-18

**Status**: Draft

**Input**: The maintainer's request in the conversation with the agent, 2026-12-17 and 2026-12-18
(translated from Japanese): proceed with part 2 of heptapedal's integration. The picture below and
the choice of local development were shared and confirmed in the conversation before this spec was
written.

## Background

- **Part 2 of three** (`specs/009-heptapedal-bazel-build`, Background): part 1 put the native crates
  under Bazel; this part does the browser bundle; part 3 does container images, Helm charts and
  releases.
- **What the browser bundle is**: the files the browser loads besides the HTML. Today a separate tool,
  `cargo-leptos`, makes them in four steps:
  1. it compiles the browser entry crate (`frontend`, with `app`'s browser half) to WebAssembly;
  2. it turns that into the script and WebAssembly files the browser loads;
  3. it runs Tailwind over the project's style input, producing a stylesheet with only the classes the
     code uses;
  4. it adds a hash of each file's contents to its name, and records the hashes in `hash.txt`. The
     server reads `hash.txt` to put the matching file names in its HTML.

  It also copies the project's static files (`public/`, today one icon).
- **Today's gap**: Bazel neither builds nor checks any of this. A change that breaks the browser half
  passes `bazel test //...`; `CLAUDE.md` asks for a separate lint command after such changes. Local
  web development runs `cargo-leptos` through settings in the root `Cargo.toml` that part 1 called
  temporary.
- **Measured** (agent container, 2026-12-18, after a one-line change in `app`): the server rebuilds in
  17 s with Bazel and 15–16 s with Cargo; the WebAssembly rebuilds in 2 s with `cargo-leptos`, which
  reuses earlier compilation inside a crate (Bazel does not). A release build (`-c opt`) of the
  server took 33 s with a warm cache.

## Clarifications

### Session 2026-12-17/18 (shared in the conversation before the spec)

- Q: What does this part cover? → A: All four steps above and the static files, built by Bazel; the
  result works with the server as today's does. Container images, Helm and releases stay in part 3.
- Q: Does heptapedal count as integrated when this part is done? → A: Yes (confirmed with part 1). Its
  entry under "Projects not yet integrated" goes.
- Q: Who does what? → A: CI builds and checks the bundle automatically. Agents run the same commands.
  The maintainer checks the pages once on the host at the end.
- Q: Does local web development keep `cargo-leptos`? → A: No. After a comparison of build times and
  debug options, the maintainer chose one way: a single Bazel command builds the bundle and starts the
  server. The main use of local runs is checking an agent's work, so what is checked must be what CI
  and releases build. Automatic rebuild on save is not provided now; if needed later, a file watcher
  can be pinned and run around the Bazel command (restarts only; the browser is reloaded by hand).

### Session 2026-12-18 (clarify)

- Q: Does CI also build and check the release-like build (`-c opt`, with the browser files
  optimized)? → A: No. CI builds the default, unoptimized build only. The release-like build is built
  and checked once in the agent container within this spec, and recorded in the pull request. It goes
  into CI with releases (part 3), or when the end-to-end tests planned later choose which build they
  run against; the default build's site is usable as their input.

## Who Does What *(mandatory)*

| Step | Who | By hand or automatic |
|---|---|---|
| Build the browser bundle and check it | CI, in `bazel test //...` | Automatic |
| Lint the browser half | CI, in the lint build | Automatic |
| Build the bundle, check it, run the site locally | Agent in the container, or a person | One command each, the same as CI |
| Check that the pages load in a browser, once | The maintainer, on the host (macOS) | Pastes one block given by the agent, opens the page |
| Fix what the host check finds | Agent in the container | Within this spec |

**Worked example**: from the project's app and browser-entry code, its style input and its static
files, one build command produces a site directory: `pkg/hepta.<hash>.js`, `pkg/hepta.<hash>.wasm`,
`pkg/hepta.<hash>.css` (each with the hash of its own contents) and `favicon.svg`, and next to it
`hash.txt` holding the three hashes. The
server started on that directory serves the login page, and the browser loads the three files with
status 200 and shows no error in its console. After a one-line change to a page, the same command
rebuilds and the change shows after a manual browser reload.

**Manual work left to a person**: reviews, and the one-time host check (the first Bazel build on
macOS; confirmed in the conversation, 2026-12-18).

**Secrets and private strings**: none new. Local runs read the database address from the shell's
environment (`.envrc`), as today; it holds only local development values.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The repository's checks cover the browser half (Priority: P1)

A contributor or an agent changes a page or a style. `bazel test //...` and the lint build fail if the
browser half no longer compiles, breaks a lint, or no longer produces a complete, consistent bundle.

**Why this priority**: today such a change passes every check; this is the gap that keeps heptapedal
"not yet integrated".

**Independent Test**: break the browser half in three ways (a compile error that only the WebAssembly
build sees, a lint violation in browser-only code, a bundle file missing or out of step with
`hash.txt`); each fails the checks; reverting passes.

**Acceptance Scenarios**:

1. **Given** a clean tree, **When** `bazel test //...` runs, **Then** the bundle is built and its check
   passes.
2. **Given** code that compiles natively but not for the browser, **When** `bazel test //...` runs,
   **Then** it fails.
3. **Given** a lint violation in browser-only code, **When** the lint build runs, **Then** it fails.

---

### User Story 2 - One command runs the site locally (Priority: P2)

A person or an agent with a local database runs one command. It builds the bundle and the server and
starts the server on that bundle at the usual local address. The pages, styles and browser-side
behaviour are as they were with `cargo-leptos`.

**Why this priority**: it replaces the only way to see the site locally, which this spec removes.

**Independent Test**: on a machine with the local database up, run the command, load the login page
and its three bundle files, and see no error in the browser console.

**Acceptance Scenarios**:

1. **Given** the local database is up and the shell has the project's environment, **When** the
   command runs, **Then** the server answers on the usual local address with the styled login page.
2. **Given** a one-line change to a page, **When** the command is run again, **Then** the change shows
   after a browser reload.
3. **Given** a request for a debug build or a release-like build, **When** the command runs with the
   matching option, **Then** the server and bundle are built that way.

---

### User Story 3 - The documents and settings describe one way (Priority: P3)

The project's README, `CLAUDE.md`, its preview document and preview script describe the Bazel command
only. The root `Cargo.toml` holds no `cargo-leptos` settings. The repository README no longer lists
heptapedal as not yet integrated.

**Why this priority**: two described ways would drift; the README list is what tells people the
project is fully covered.

**Independent Test**: search the repository outside `specs/` and the part-3 files for instructions to
run `cargo-leptos`; none remain. The list check passes with the entry removed.

**Acceptance Scenarios**:

1. **Given** the change, **When** someone follows the project README from a fresh checkout, **Then**
   they reach a running site without `cargo-leptos`.
2. **Given** the change, **When** `bazel test //...` runs, **Then** the check of the not-yet-integrated
   list passes with heptapedal's entry gone.

### Edge Cases

- The browser-side helper tool's version differs from the version of its library in the lockfile: the
  build fails with a message naming both, instead of producing files that fail in the browser.
- The server and the browser half disagree on the names of server functions (found while planning:
  the names depended on the build directory): every call from the browser would fail. The names
  must not depend on where the build runs.
- A crate update changes that library's version (for example by the update bot): the same failure
  shows in CI until the tool's pin is changed with it.
- A tool download is refused by the agent container's network limits: the agent reports the domain to
  the maintainer and does not work around it.
- The host is macOS: the first Bazel build there may expose platform problems; they are fixed in this
  spec.
- A style class is used only in browser-only code: it still appears in the stylesheet (Tailwind reads
  all of the app's and entry crate's sources, as today).
- The server is started without the bundle (for example the native binary alone): pages render but
  look unstyled and do not hydrate, as today; the documents name the one command to use.

## Requirements *(mandatory)*

### Functional Requirements

**Bundle**

- **FR-001**: Bazel MUST build the site directory: the script, WebAssembly and stylesheet under `pkg/`
  with content-hashed names, the static files from `public/`, and `hash.txt`, in the layout the
  server reads today.
- **FR-002**: File names and `hash.txt` MUST agree: the server MUST emit links to files that exist in
  the built directory.
- **FR-002a**: The server and the browser half MUST use the same names for server functions, and the
  same sources MUST give the same bundle on every build, wherever it runs.
- **FR-003**: The stylesheet MUST be produced from the project's style input over the same sources as
  today, so the same classes are present.
- **FR-004**: Every tool the build downloads MUST be pinned to one version with a checksum (constitution
  II), and recorded where the repository records tool versions.
- **FR-005**: The browser-side helper tool's version MUST equal its library's version in the lockfile;
  a mismatch MUST fail the build or a test with a clear message.
- **FR-006**: The release-like build (`-c opt`) MUST produce optimized browser files; the default build
  need not. CI runs the default build only; the release-like build is built and its bundle checked
  once in the agent container within this spec, with the result recorded in the pull request.

**Checks**

- **FR-007**: `bazel test //...` MUST build the bundle (default build) and check that every expected file exists, is
  not empty, and matches `hash.txt`.
- **FR-008**: The lint build MUST cover the browser-only code (clippy for the WebAssembly target), and
  formatting checks MUST cover the browser entry crate.
- **FR-009**: Each check MUST be seen to fail on a deliberate break before the change is done
  (constitution VI).

**Local runs**

- **FR-010**: One Bazel command MUST build the bundle and the server and start the server on that bundle
  at the usual local address, reading the database address and logging settings from the shell.
- **FR-011**: The command MUST accept Bazel's usual build modes (default, debug, release-like).
- **FR-012**: `cargo-leptos` settings MUST be removed from the root `Cargo.toml`; no document outside
  `specs/` and part 3's files may tell people to run `cargo-leptos`.

**Documents and records**

- **FR-013**: The project README, `CLAUDE.md`, `docs/dev-preview.md` and `scripts/preview.sh` MUST
  describe the Bazel command, the build modes, and how to add a file watcher if wanted; the manual
  WebAssembly lint step goes.
- **FR-014**: heptapedal's entry under "Projects not yet integrated" MUST be removed, and the README
  roadmap updated; the list check MUST pass.
- **FR-015**: Files that build images and deployments (`docker/`, `deploy/`, `.dockerignore`) stay as
  they are, still marked as not building from this repository until part 3.
- **FR-016**: Each place where a reader would ask why the bundle is built this way MUST carry a pointer
  comment to this spec's directory.

### Key Entities

- **Site directory**: what the server serves besides HTML. Holds `pkg/` (three hashed files) and the
  static files.
- **`hash.txt`**: the hash the server uses to name the bundle files in its HTML; it sits where the
  server looks for it.
- **Pinned tools**: the browser-side helper tool, Tailwind's command-line tool, and the optimizer for
  the release-like build; each with one version and checksum.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On a clean tree, `bazel test //...` and the lint build pass, and the three deliberate
  breaks of User Story 1 each fail them.
- **SC-002**: On the maintainer's host, the login page and its three bundle files load with status 200
  and non-zero size, with no error in the browser console, using the one command.
- **SC-003**: In the agent container, after a one-line change to a page, the command has rebuilt and
  restarted the server within 60 seconds (measured and recorded in the plan and the pull request).
- **SC-004**: An ordinary pull request's CI, with `main`'s cache, stays under 10 minutes.
- **SC-005**: No instruction to run `cargo-leptos` remains outside `specs/` and part 3's files.
- **SC-006**: The release-like build's bundle passes the same check once in the agent container, and
  its file sizes are recorded next to the default build's in the pull request.

## Assumptions

- The bundle keeps today's names and layout (output name `hepta`, `pkg/`, content-hashed names in
  every build mode), so the server and `app` code need no change beyond how they find the site.
- No browser runs in CI: the checks cover the files and their agreement, not the page in a browser.
  The page itself is checked once on the host. A server start needs a database, which CI does not
  have.
- The 60-second target in SC-003 is the agent's default for "fast enough to check an agent's work"; the
  comparison measured 17 s for the server alone.
- The release-like optimization of the browser files runs only with `-c opt`, keeping default builds
  and CI faster (confirmed in clarify).
- The site from the default build is a complete, working site, so later end-to-end tests can use it.
- Database setup for local runs (Postgres in Docker, migrations) stays as today.
- Pinned tools are updated the way the repository updates tool versions; where the update bot cannot
  update one, the document next to its pin says how.
- The browser-side helper tool must match its library exactly; if Bazel's Rust rules cannot provide
  that version, the plan finds another way that keeps one version (constitution II).
- New download domains needed by the agent container are reported to the maintainer before the plan
  relies on them.
