# Feature Specification: Build and Test heptapedal's Native Crates with Bazel

**Feature Branch**: `feature/009-heptapedal-bazel-build`

**Created**: 2026-12-17

**Status**: Draft

**Input**: The maintainer's request in the conversation with the agent, 2026-12-17 (translated from
Japanese): proceed with heptapedal's integration. The picture below and the split into three specs
were shared and confirmed in the conversation before this spec was written.

## Background

- **Today**: heptapedal was imported as files only (`specs/006-heptapedal-import`). Bazel does not
  load it, so nothing here builds or tests it. It keeps its own dependency versions and lockfile,
  which constitution II allows only until its integration.
- **What it is**: a Rust workspace of eight crates. Seven have a native build: `core`, `app` (its
  server-side half), `server`, `cli`, `agent-auth`, `jwks` and `smoke`. The eighth, `frontend`, is
  the browser (wasm) entry, and pulls in `app`'s browser half.
- **Integration is three specs**:
  1. this one: one set of dependency versions at the root, and the native crates under Bazel;
  2. the browser bundle (wasm, styles, hashed file names) under Bazel;
  3. container images, Helm charts and releases.
- **Tests**: the source declares 98 tests. 14 are ignored by default: 5 need a database and 9 need
  a running deployment. The other 84 are meant to run anywhere.
- **Redacted keys**: the import replaced four test-only private keys with `REDACTED`, so the tests
  that use them cannot pass as imported. Some of those tests also hold the matching public key
  values as constants.

## Clarifications

### Session 2026-12-17 (shared in the conversation before the spec)

- Q: One integration spec or several? → A: Three, as listed in Background.
- Q: When does heptapedal stop being "not yet integrated"? → A: When part 2 is done, not with this
  spec.
- Q: What happens to imported files that are no longer used? → A: They are deleted. These are the
  project's own CI and release workflows and its update-bot configuration. The update bot's useful
  grouping rules move to the root configuration. `CLAUDE.md` stays, corrected for the new layout.
  `deploy/`, `docker/`, `docs/` and `scripts/` stay.
- Q: How does local web development work until part 2? → A: With `cargo-leptos`, as before, through
  temporary settings in the root Cargo workspace.
- Q: Are releases needed from here before part 3? → A: No.
- Q: Which licence? → A: MIT, the same as the root, as a `LICENSE` file in the project.
- Q: How is CI kept fast with the new dependencies? → A: GitHub's cache stays. Only `main` saves it,
  pull requests only restore it, and its size is limited. The plan measures times and size. A remote
  cache is considered only if an ordinary pull request takes more than 10 minutes.

### Session 2026-12-17 (after the first draft)

- Q: May the application's container image build, and the local Kubernetes setup that uses it, stop
  working until part 3? → A: Yes. The documents say so.
- Q: Who checks that local web development works, if the agent container cannot download what it
  needs? → A: For a one-time check, the maintainer pastes a block on the host. If the check will be
  needed again, the plan proposes a suitable change, which may include the container's network limits.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The repository's checks cover heptapedal's native code (Priority: P1)

Someone changes heptapedal's server code and runs the repository's two usual commands, with no
heptapedal-specific setup. The code is built, its tests run, and the linter and format check cover
it. CI does the same on the pull request.

**Why this priority**: this is the purpose of the integration. Until then, nothing here can tell
whether a change to heptapedal works.

**Independent Test**: from a fresh clone, run `bazel test //...` and
`bazel build --config=lint //...`. Both pass and include the seven native crates. Then break one
test, add one lint violation and one formatting error, each on its own: the matching command fails
each time.

**Acceptance Scenarios**:

1. **Given** a fresh clone with only the repository's documented prerequisites, **When**
   `bazel test //...` runs, **Then** the seven native crates build and the 84 tests that are not
   ignored in the source run and pass.
2. **Given** a lint violation or a formatting error in any native crate, **When** the lint build
   runs, **Then** it fails and names the file.
3. **Given** the 14 tests ignored in the source, **When** `bazel test //...` runs, **Then** they are
   built but not run, and their reason for being ignored is unchanged.
4. **Given** the tests that used the redacted keys, **When** they run, **Then** they use keys made
   during the run, and still check what they checked in the source.

---

### User Story 2 - One version of every dependency (Priority: P1)

Someone, or the update bot, updates a crate that heptapedal uses. They change one version at the
root and one lockfile, and the repository's checks show whether heptapedal still works.

**Why this priority**: constitution II. Bazel needs one source of crate versions, so User Story 1
depends on this too.

**Independent Test**: search the repository for external crate versions and Cargo lockfiles: the
versions are only in the root manifest, and the root has the only lockfile. Change one version at
the root without updating the lockfile: the CI command fails.

**Acceptance Scenarios**:

1. **Given** the integrated project, **When** its manifests are read, **Then** no crate names an
   external version of its own, and the project has no lockfile or workspace definition.
2. **Given** a stale lockfile, **When** CI runs, **Then** it fails.
3. **Given** the root's Rust version, **When** heptapedal is built, **Then** that version is used.
4. **Given** a new release of a dependency heptapedal uses, **When** the update bot runs, **Then** it
   proposes one update at the root, grouped as the project's own configuration grouped it.

---

### User Story 3 - Readers see what is integrated and what is not (Priority: P2)

Someone opens the README and sees that heptapedal's native code is built here, that its browser
bundle is not yet, and that it is therefore still listed as not integrated. The project's own
documents describe commands and paths that work in this repository.

**Why this priority**: a half-integrated project that looks finished would hide that its browser
half is unchecked.

**Independent Test**: read the README entry, then follow the native build, test and web development
commands in the project's README and `CLAUDE.md`. Remove the entry's note, or the entry: the
repository check fails.

**Acceptance Scenarios**:

1. **Given** this change is merged, **When** the README is read, **Then** heptapedal is in the
   not-yet-integrated list with what is still missing.
2. **Given** a project that Bazel loads and that is in the list without saying what is missing,
   **When** the repository check runs, **Then** it fails.
3. **Given** a freshly imported project that Bazel does not load, **When** it is missing from the
   list, **Then** the check still fails, as today.
4. **Given** the merged change, **When** the project's directory is listed, **Then** it has a
   `LICENSE` and none of the files this spec deletes.

---

### User Story 4 - Local web development keeps working (Priority: P2)

Until part 2, someone working on the web UI starts the development server with the same tool as
before and sees the pages, styles and browser-side behaviour.

**Why this priority**: the workspace move changes where that tool finds its settings. Without this,
the UI could not be run at all until part 2.

**Independent Test**: run the documented development command. The server starts, the page loads with
styles, and the browser bundle is served.

**Acceptance Scenarios**:

1. **Given** the documented prerequisites, **When** the development build runs, **Then** it produces
   the server, the browser bundle and the styles.
2. **Given** the temporary settings at the root, **When** they are read, **Then** a comment says why
   they are there and that part 2 removes or replaces them.

---

### User Story 5 - CI stays fast (Priority: P2)

Someone opens an ordinary pull request and gets its result within 10 minutes, although the
repository now builds several hundred external crates.

**Why this priority**: today CI takes about a minute and saves a new cache for every commit. The
caches already use about 8.8 GB of GitHub's usual 10 GB, so larger ones would push each other out.

**Independent Test**: after the change is on `main`, open a pull request that changes one heptapedal
source file. Check its CI time, that it restored `main`'s cache, and that it saved none.

**Acceptance Scenarios**:

1. **Given** a cache saved from `main`, **When** a pull request runs CI, **Then** it restores that
   cache and saves none.
2. **Given** repeated merges to `main`, **When** the cache is saved, **Then** its size stays under
   the limit set in the plan.

### Edge Cases

- **A dependency or Rust update** rebuilds most external crates, so its CI may take longer than 10
  minutes. This is accepted. The plan records the measured time without a cache.
- **The pull request of this spec** runs without a useful cache, so it is not an ordinary pull
  request for the 10-minute limit.
- **`app` has two halves** that cannot be built together. Bazel builds the server half only. The
  browser half and `frontend` are not built, tested or linted by the repository's checks until
  part 2. The source's CI linted them, so this is a temporary loss, stated in the README entry.
- **A crate needs a library from the system** (for example OpenSSL): the build must not depend on
  what happens to be installed on the machine. The plan decides how.
- **The repository's checks now read heptapedal's files**, because Bazel loads it (for example the
  spec-reference check). Problems they find are fixed in this change.
- **The application's container image** cannot be built from this repository until part 3, and neither
  can the local Kubernetes setup that uses it. The documents say so (FR-019).
- **Documents that link to deleted files** (the deployment README links to the workflows) are
  corrected in this change.
- **The next import** still marks its project as today; the changed check must accept that.

## Requirements *(mandatory)*

### Functional Requirements

**Build and test**

- **FR-001**: `bazel test //...` MUST build the seven native crates, with `app` in its server-side
  form, and run every test that is not ignored in the source.
- **FR-002**: Tests ignored in the source MUST stay ignored, with their reason, and MUST still be
  compiled.
- **FR-003**: `bazel build --config=lint //...` MUST cover the same crates with the linter and the
  format check, and fail on any warning, as the source's CI did.
- **FR-004**: The build MUST NOT need anything installed beyond the repository's documented
  prerequisites, in CI and in the agent container.
- **FR-005**: heptapedal's Bazel targets MUST be visible only inside the project.
- **FR-006**: Tests that used a redacted key MUST use keys generated during the test run, and derive
  the matching public values from them. No private key, real or test-only, may be committed. What
  each test checks MUST stay the same.

**Dependencies**

- **FR-007**: The root MUST hold the only Cargo workspace, the only external crate versions and the
  only Cargo lockfile. The project's crates refer to the root's versions.
- **FR-008**: The move MUST start from the versions in the project's lockfile. A version changes only
  where the root's Rust version or the build requires it, and the plan or pull request lists each
  such change with its reason.
- **FR-009**: The project MUST build with the root's Rust version, 1.96.0.
- **FR-010**: CI MUST fail when the Cargo lockfile does not match the manifests.
- **FR-011**: The root update-bot configuration MUST take over the project's rules that still apply,
  limited to this project's packages where they are specific to it.

**State and files**

- **FR-012**: The `.bazelignore` line for heptapedal MUST be removed, and its entry MUST stay in the
  README's not-yet-integrated list, saying what is still missing.
- **FR-013**: The repository check MUST accept exactly two kinds of entry in that list: a project
  Bazel does not load, and a project Bazel loads whose entry says what is missing. It MUST still fail
  when a project that Bazel does not load is not listed. The import tool's own entries MUST keep
  passing.
- **FR-014**: The documents that describe the mark (`README.md`, `AGENTS.md`, `.bazelignore`) MUST
  describe the new state. Until part 2 is done, heptapedal gets no changes other than its
  integration and fixes that keep it publishable.
- **FR-015**: The project's six workflow files and its update-bot configuration MUST be deleted.
  Part 3 can read the release workflows from the import commit.
- **FR-016**: `projects/heptapedal/LICENSE` MUST hold the MIT licence. `ORIGIN` MUST NOT change.
- **FR-017**: The project's `README.md` and `CLAUDE.md`, and other project documents this change makes
  wrong, MUST describe commands, paths and links that work in this repository.
- **FR-018**: Until part 2, the documented local web development command MUST work. Any setting this
  needs at the root MUST be marked as temporary, with a reference to this spec.
- **FR-019**: The application's container image build copies the project's own lockfile and
  workspace, so it and the local Kubernetes setup that uses it MAY stop working until part 3. The
  project's `README.md`, `CLAUDE.md` and deployment documents MUST say so where they describe them.
- **FR-019a**: The plan MUST say whether the web development check is needed once or repeatedly. A
  one-time check MAY be a block the maintainer pastes on the host. For a repeated one, the plan MUST
  propose how the agent container can run it, including any change to its network limits, for the
  maintainer to approve.

**CI**

- **FR-020**: CI MUST save its build cache only from `main`. Pull requests MUST only restore it. The
  saved cache MUST have a size limit, set in the plan from measurements.
- **FR-021**: The plan MUST record CI time with and without a cache, and the cache's size. If an
  ordinary pull request is expected to take more than 10 minutes, a remote cache is proposed to the
  maintainer as a decision, not added.
- **FR-022**: The workflow change MUST be handed to the maintainer as a diff to push. Until it is
  pushed, the rest of this change MUST still pass the existing CI.

**Out of scope**

- The browser bundle under Bazel (part 2). Images, charts, releases and tags (part 3).
- Running the ignored tests, which would need a database or a deployment in CI.
- Changes to what heptapedal does.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: From a fresh clone, the repository's two usual commands pass and cover all seven native
  crates, with no project-specific setup.
- **SC-002**: 84 of the source's 98 tests run and pass, and the other 14 are reported as ignored. No
  test was removed or newly ignored.
- **SC-003**: Every external crate version is written in one place, and the repository has one Cargo
  lockfile.
- **SC-004**: An ordinary pull request gets its CI result within 10 minutes once `main` has a cache.
- **SC-005**: The secret scan of the whole history stays clean, with no new exception.
- **SC-006**: A reader can tell from the README alone which part of heptapedal is not checked here.
- **SC-007**: The documented web development command serves a styled page with its browser bundle.

## Assumptions

- The README's list keeps its place and markers. Only the form of an entry is extended.
- A test's "what it checks" is judged in review by comparing it with the imported version; generated
  keys change its inputs, not its assertions.
- Dependency updates that heptapedal would benefit from, but does not need for this build, are left
  to the update bot.
- An ordinary pull request is one that changes project code, not the Rust version, the lockfiles or
  the build rules.
