---

description: "Tasks for building heptapedal's native crates with Bazel"
---

# Tasks: Build and Test heptapedal's Native Crates with Bazel

**Input**: Design documents from `specs/009-heptapedal-bazel-build/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md) (R1 to R9),
[data-model.md](data-model.md),
[contracts/not-yet-integrated-list.md](contracts/not-yet-integrated-list.md),
[quickstart.md](quickstart.md)

**Tests**: Repository checks get failing tests first (constitution VI). For the build, the imported
tests are the tests; those with redacted keys fail until T019 to T021.

**Who**: the agent in the container, except tasks marked `[maintainer]`.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story in spec.md the task serves

## Phase 1: Setup

- [X] T001 Run `/speckit-analyze` on `specs/009-heptapedal-bazel-build/`, fix its findings, run
  `bazel test //...` and `bazel build --config=lint //...`, push, and open the draft pull request
- [X] T002 [maintainer] Approve `specs/009-heptapedal-bazel-build/spec.md` and `plan.md` in the pull
  request. Nothing below starts before this

---

## Phase 2: Foundational (blocks every user story)

**Purpose**: the repository checks accept the half-integrated state before heptapedal enters it.

- [X] T003 Add a fixture case for every row and rule of contracts/not-yet-integrated-list.md to
  `tools/repo/projects_check_test.sh`, and see the new ones fail
- [X] T004 Implement the second form in `tools/repo/check_projects.sh`, with a pointer comment to the
  contract. The new cases and the import tool's tests (`//tools/import/...`) pass (FR-013)

**Checkpoint**: `bazel test //...` passes with heptapedal still marked as imported.

---

## Phase 3: User Story 2 - One version of every dependency (Priority: P1)

**Goal**: the root holds the only Cargo workspace, versions and lockfile.

**Independent Test**: spec.md User Story 2.

**Order**: before User Story 1, which needs the root workspace.

- [X] T005 [US2] Add `tools/repo/check_cargo_versions_test.sh` with fixture trees for research.md R2's
  check: a `Cargo.lock` outside the root, a `[workspace]` outside the root, an external version in a
  crate in each of its notations and dependency tables (including `[target.*]`), path and
  `workspace = true` dependencies that pass, and a project in `.bazelignore` that is skipped. See it
  fail
- [X] T006 [US2] Write `tools/repo/check_cargo_versions.sh`, and in `tools/repo/BUILD.bazel` the target
  for its test and one that runs it on this repository (tagged like `projects_test`)
- [X] T007 [US2] Move `projects/heptapedal/Cargo.toml` and `projects/heptapedal/Cargo.lock` to the root
  with `git mv`, in a commit of their own. Then change `Cargo.toml` per R2: member paths, cargo-leptos
  paths marked as temporary with a reference to this spec (FR-018), `uuid` without `v4`
- [X] T008 [US2] In `Cargo.toml`, switch `sqlx` to `runtime-tokio` and `tls-rustls-ring-native-roots`,
  with a comment pointing to R3
- [X] T009 [P] [US2] In `projects/heptapedal/crates/*/Cargo.toml`, remove `app`'s own `uuid` version and
  ask for `v4` in the crates that use it
- [X] T010 [P] [US2] In `projects/heptapedal/crates/frontend/`, move the dependencies in `Cargo.toml`
  under `[target.'cfg(target_arch = "wasm32")'.dependencies]` and make the function in `src/lib.rs`
  wasm-only, with a pointer to R4
- [X] T011 [US2] Refresh `Cargo.lock` without updating any crate. Compare it with the imported one: only
  the packages R3 names may be gone, and no version may change (FR-008). List the difference for the
  pull request
- [X] T012 [US2] In `MODULE.bazel`, replace the note about external crates with `crate.from_cargo` per R1
  (three platforms, all manifests, both lockfiles). Export the three root files in `BUILD.bazel`

**Checkpoint**: `cargo metadata --locked` accepts the root workspace (FR-007, SC-003). Bazel cannot load
the workspace until T018, because T012 names files in a directory it still ignores.

---

## Phase 4: User Story 1 - The repository's checks cover heptapedal's native code (Priority: P1) 🎯 MVP

**Goal**: the two usual commands build, test and lint the seven native crates.

**Independent Test**: spec.md User Story 1.

- [X] T013 [US1] Remove the `projects/heptapedal` line from `.bazelignore`, and in the same commit give
  its entry in `README.md` the second form: the browser bundle (not built, tested or linted here),
  container images and releases are missing (FR-012, SC-006)
- [X] T014 [P] [US1] Write `BUILD.bazel` for `projects/heptapedal/crates/core/`, `cli/` and `smoke/`:
  library or binary, and a test target that includes the ignored tests. Visibility is
  `//projects/heptapedal:__subpackages__` (FR-005)
- [X] T015 [P] [US1] Write `projects/heptapedal/crates/jwks/BUILD.bazel`, with a test-only
  `jwks_test_util` target that has the `test-util` feature (R5)
- [X] T016 [P] [US1] Write `projects/heptapedal/crates/app/BUILD.bazel` with the `ssr` feature on the
  library and on its test, and `projects/heptapedal/crates/frontend/BUILD.bazel`, which only exports
  its manifest
- [X] T017 [US1] Write `BUILD.bazel` for `projects/heptapedal/crates/agent-auth/` and `server/`. Their
  tests use `jwks_test_util`; their binaries do not
- [X] T018 [US1] Run `CARGO_BAZEL_REPIN=1 bazel build --nobuild //...`, build all targets, and commit
  `cargo-bazel-lock.json` and `MODULE.bazel.lock`. The tests with redacted keys fail here
- [X] T019 [P] [US1] Generate the test key in `projects/heptapedal/crates/agent-auth/src/keys.rs` at run
  time, and derive the public values the tests in `metadata.rs` and `token.rs` use from it (R5)
- [X] T020 [P] [US1] Do the same in `projects/heptapedal/crates/agent-auth/src/supabase.rs`
- [X] T021 [P] [US1] Do the same for both keys in `projects/heptapedal/crates/server/src/auth/agent.rs`
  and the tests in `session.rs`. Add `p256` and `base64` to `crates/server/Cargo.toml` as test
  dependencies, and refresh the lockfiles
- [X] T022 [US1] Compare the changed tests with the imported version: only inputs changed, no assertion
  (FR-006). No `REDACTED` remains under `projects/heptapedal/crates/`
- [X] T023 [US1] Run quickstart.md "In the container or CI" step 1: 84 passed, 14 ignored
  (FR-001, FR-002, SC-002)
- [X] T024 [US1] Run step 2 with the clippy violation and the formatting error each on its own; clippy
  alone has not been seen to fail yet. Also break one test. Revert each (FR-003)
- [X] T025 [US1] Run step 3 (stale lockfile, FR-010) and step 4 (entry without its note). Revert each

**Checkpoint**: `bazel test //...` and `bazel build --config=lint //...` pass and cover heptapedal, with
the root's Rust version (FR-009).

---

## Phase 5: User Story 4 - Local web development keeps working (Priority: P2)

**Goal**: the development server runs from the root workspace.

**Independent Test**: spec.md User Story 4.

- [X] T026 [US4] Make `projects/heptapedal/scripts/preview.sh` run its project steps in the project and
  `cargo leptos watch` from the root (R7)
- [X] T027 [US4] Run quickstart.md step 5: the browser half passes clippy for wasm
- [ ] T028 [US4] [maintainer] Paste the quickstart.md block "On the host, once" and report the output and
  what the page looked like (SC-007, FR-019a). Needs T026 and T030 pushed

---

## Phase 6: User Story 3 - Readers see what is integrated and what is not (Priority: P2)

**Goal**: the documents describe this repository as it now is.

**Independent Test**: spec.md User Story 3.

- [X] T029 [P] [US3] Delete `projects/heptapedal/.github/` and `projects/heptapedal/renovate.json5`, and add
  `projects/heptapedal/LICENSE` with the root's text (FR-015, FR-016). `ORIGIN` does not change
- [X] T030 [P] [US3] Correct `projects/heptapedal/README.md` and `projects/heptapedal/CLAUDE.md`: where
  commands run, Bazel as the check, versions at the root, the wasm clippy command after changes to the
  browser half (R7), and that the application's image cannot be built until part 3 (FR-017, FR-019)
- [X] T031 [P] [US3] Correct `projects/heptapedal/deploy/README.md` (workflow links go to the import commit;
  the local application image cannot be built, `APP=remote` still works),
  `projects/heptapedal/docs/dev-preview.md`, `docs/agent-oauth.md`, and the comments in
  `docker/app/Dockerfile`, `scripts/dev-consent.sh` and `.envrc.example` that this change makes wrong
- [X] T032 [P] [US3] Update the root `README.md` (layout, the list's two forms, updating a crate, the
  roadmap), `AGENTS.md` (the half-integrated state, the repin command in place of `cargo update -w`,
  what to do on an update-bot crate pull request) and the comment in `.bazelignore` (FR-014)
- [X] T033 [US3] Search `projects/heptapedal/` for links to deleted files and for the old paths of
  `Cargo.toml` and `Cargo.lock`. Follow the native commands in its documents (FR-017)

---

## Phase 7: User Story 2, continued - the update bot

- [X] T034 [P] [US2] Move the rules R9 names into the root `renovate.json5`, with their reasons and without
  links to the source's issues (FR-011). Validate the file with Renovate's validator if the container
  can get it; otherwise say in the pull request that it was not validated

- [X] T041 [US2] Added during implementation: Bazel does not notice a change to `Cargo.lock` alone. Add
  `tools/repo/compare_crate_lockfiles.sh` with its test, and run it on this repository (FR-010)

---

## Phase 8: User Story 5 - CI stays fast (Priority: P2)

**Goal**: pull requests restore `main`'s cache and save none.

**Independent Test**: spec.md User Story 5.

- [ ] T035 [US5] Write the change to `.github/workflows/ci.yml` per R8 (two caches, saved on `main` only,
  trimmed, not saved above 3 GB with a warning; FR-020). Try its shell steps in the container. Do not commit
  it: show the diff as one paste-in block
- [ ] T036 [US5] [maintainer] Push the `.github/workflows/ci.yml` change to this branch. The CI run before
  it has passed with the old workflow (FR-022)
- [ ] T037 [US5] Check that CI passed from its fresh checkout with nothing new installed (FR-004, SC-001).
  Read the test and lint times from the pull request's CI and put them in its description
  (FR-021). If they suggest an ordinary pull request above 10 minutes, propose a remote cache instead
  of adding one

---

## Phase 9: Polish

- [ ] T038 Run `bazel test //...`, `bazel build --config=lint //...` and `gitleaks git .` over the branch
  (SC-005). Check that `git status` is clean after the build, so no lockfile is stale
- [ ] T039 Compare this file with the implementation, update the pull request's description (what changed,
  version differences from T011, verified, not verified: Postgres over TLS, macOS), check
  `gh pr checks`, and mark it ready
- [ ] T040 After the merge: on the next ordinary pull request, check its CI time, that it restored `main`'s
  cache and saved none, and the size of that cache (SC-004). Report it to the maintainer; merged specs
  are not edited

---

## Dependencies & Execution Order

- T002 (approval) comes before everything after it.
- Phase 2 → Phase 3 → Phase 4. `bazel test //...` does not pass between T012 and T021. Push only
  states that pass.
- Within Phase 3: T005 → T006; T007 → T008, T009 and T010 → T011 → T012. The check on this repository
  (T006) skips heptapedal until T013.
- Phases 5 to 8 need Phase 4. T026, T029 to T032, T034 and T035 touch different files.
- T028 and T036 wait for the maintainer and do not block each other.
- T040 cannot be done before the merge and stays open in this file.

## Parallel Examples

- Phase 3: T009 and T010. Phase 4: T014 to T016; then T019 to T021.
- Phase 6: T029 to T032, with T034.

## Implementation Strategy

- **MVP**: Phases 2 to 4. They are not merged alone: Phases 5 to 8 correct what the move breaks, so all
  of it is one pull request.
- Commit per phase or smaller. The moves in T007 are their own commit, so that history follows the files.
