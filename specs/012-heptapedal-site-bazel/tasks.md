---

description: "Tasks for building heptapedal's browser bundle with Bazel"
---

# Tasks: Build heptapedal's Browser Bundle with Bazel

**Input**: Design documents from `specs/012-heptapedal-site-bazel/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md) (R1 to R12),
[data-model.md](data-model.md), [contracts/site.md](contracts/site.md), [quickstart.md](quickstart.md)

**Tests**: the new checks get failing cases first (constitution VI); the build's own checks are seen
failing on deliberate breaks (quickstart step 3).

**Who**: the agent in the container, except tasks marked `[maintainer]`.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story in spec.md the task serves

## Phase 1: Setup

- [X] T001 Run `/speckit-analyze` on `specs/012-heptapedal-site-bazel/`, fix its findings, push, and
  open the draft pull request
- [X] T002 [maintainer] Approve `spec.md` and `plan.md` in the pull request, and answer whether the
  agent may read the GitHub release pages of Tailwind and Binaryen and let Bazel download from them
  (research R6, R7). Nothing below starts before the approval

---

## Phase 2: Foundational (blocks every user story)

**Purpose**: the browser half compiles for wasm under Bazel, with one set of versions.

- [X] T003 [P] Write `tools/repo/check_wasm_lockfile_test.sh` with small lockfile cases (a package
  missing from `Cargo.lock`, one at another version, `wasm-bindgen` and `wasm-bindgen-cli` at
  different versions, a passing case) and add it to `tools/repo/BUILD.bazel`; see it fail
- [X] T004 Implement `tools/repo/check_wasm_lockfile.sh` (data-model.md, "Where a version is written"),
  with a message naming `tools/repo/repin.sh`, and `//tools/repo:wasm_lockfile_test` running it on
  the real `Cargo.wasm.lock` and `Cargo.lock`; the cases of T003 pass. Added during the review of the
  plan: `tools/repo/check_wasm_specs.sh` with its fixture test, and `//tools/repo:wasm_specs_test`
  comparing the `crate_wasm.spec` names with the crates' `Cargo.toml` (research R1); and
  `//tools/repo:wasm_crate_lockfiles_test`, part 1's lockfile comparison on the browser universe
- [X] T005 Write `tools/repo/repin.sh` (repin, copy `Cargo.lock` to `Cargo.wasm.lock`, repin again)
  (research R1)
- [X] T006 Add the wasm target to the Rust toolchain, `bazel_dep(name = "platforms")`, the browser
  universe `crates_wasm` with one `crate_wasm.spec` per direct dependency of `app` (without `ssr`) and
  `frontend` (wasm), and the `wasm_split_helpers` and `server_fn_macro` annotations, in `MODULE.bazel`
  (research R1, R3, R4), each with a pointer comment
- [X] T007 Add `tools/wasm-bindgen/` (`Cargo.toml`, `src/main.rs`, `BUILD.bazel`), the member and the
  `wasm-bindgen-cli` version in the root `Cargo.toml`, and its manifest in `MODULE.bazel` (research R2)
- [X] T008 Run `tools/repo/repin.sh`; commit `Cargo.lock`, `cargo-bazel-lock.json`, `Cargo.wasm.lock`,
  `cargo-bazel-lock-wasm.json` and `MODULE.bazel.lock`; check that no existing version in
  `Cargo.lock` changed
- [X] T009 Add `app_hydrate` to `projects/heptapedal/crates/app/BUILD.bazel` and the wasm library to
  `projects/heptapedal/crates/frontend/BUILD.bazel`, both wasm-only; set `SERVER_FN_OVERRIDE_KEY` on
  both `app` targets (research R3, R5)

**Checkpoint**: `bazel build --platforms=@rules_rust//rust/platform:wasm32
//projects/heptapedal/crates/frontend` and `bazel test //...` pass.

---

## Phase 3: User Story 1 - The repository's checks cover the browser half (Priority: P1) 🎯 MVP

**Goal**: `bazel test //...` builds and checks the site; the lint build covers the browser half.

**Independent Test**: quickstart steps 1 to 5.

- [X] T010 [P] [US1] Write `projects/heptapedal/build/check_site_test.sh` with hand-made site
  directories (a missing file, an empty file, a name not in `hash.txt`, a hash that does not match,
  a fourth file in `pkg/`, a passing case); see it fail
- [X] T011 [US1] Implement `projects/heptapedal/build/check_site.sh` (contracts/site.md,
  `site_test`); T010's cases pass
- [X] T012 [US1] Write `projects/heptapedal/build/site.bzl` and `make_site.sh`, and
  `projects/heptapedal/build/BUILD.bazel` (research R5), without the stylesheet until T017
- [X] T013 [US1] Add `site` and `site_test` to `projects/heptapedal/BUILD.bazel` (contracts/site.md)
- [X] T014 [US1] See each check fail on a deliberate break and pass after reverting: a wasm-only compile
  error in `hydrate` code of `app`; a lint violation in `frontend` and in `hydrate` code of `app`; a
  broken copy step in `make_site.sh`; a version changed in `Cargo.wasm.lock` (quickstart step 3)
- [X] T015 [US1] Check quickstart steps 4 and 5: two clean builds give the same `hash.txt`; the server
  and the wasm name the server functions alike

---

## Phase 4: User Story 1, continued - the stylesheet and the release-like build

**Needs**: T002's permission for GitHub releases. If refused: the stylesheet and the optimizer are
discussed with the maintainer before going on (research R6, R7 alternatives).

- [X] T016 [US1] Pin Tailwind's standalone command (latest v4) and Binaryen's release per platform with
  `http_file` and SHA-256 in `MODULE.bazel`, with a comment on how to update them (research R6, R7)
- [X] T017 [US1] Add the stylesheet step to `site.bzl` and `make_site.sh`, with the crates' sources as
  inputs; `-c opt` adds `wasm-opt -Oz` and `--minify`; extend T010's cases and `check_site.sh` to the
  three files
- [X] T018 [US1] Build `-c opt //projects/heptapedal:site`, run the site check on it, and record both
  builds' file sizes for the pull request (SC-006)

**Checkpoint**: User Story 1 is complete; SC-001 holds.

---

## Phase 5: User Story 2 - One command runs the site locally (Priority: P2)

**Goal**: `bazel run //projects/heptapedal:serve` serves the site.

**Independent Test**: the host check in quickstart.

- [X] T019 [US2] Write `projects/heptapedal/build/serve.sh` and add `serve` (`sh_binary`) to
  `projects/heptapedal/BUILD.bazel` (contracts/site.md, research R8); check that `-c dbg` and `-c opt`
  build it too (FR-011)
- [X] T020 [US2] Measure the rebuild after a one-line change in a page (quickstart step 7, SC-003) and
  record it
- [X] T021 [maintainer] [US2] Paste the host block of quickstart.md on macOS and report the output and
  the page; the agent fixes what it finds (SC-002). Found and fixed: rustc's strip on the build
  machine's side on macOS (research R13); then the three files answered 200 and the page worked

---

## Phase 6: User Story 3 - The documents and settings describe one way (Priority: P3)

**Goal**: no `cargo-leptos` left outside `specs/` and part 3's files; heptapedal is integrated.

**Independent Test**: SC-005's search; `bazel test //tools/repo:projects_test`.

- [X] T022 [P] [US3] Remove `[[workspace.metadata.leptos]]` from the root `Cargo.toml`, and the
  `cargo-leptos` wording of `projects/heptapedal/crates/frontend/Cargo.toml`
- [X] T023 [P] [US3] Rewrite the web server sections of `projects/heptapedal/README.md` and
  `projects/heptapedal/CLAUDE.md`, `projects/heptapedal/docs/dev-preview.md` and
  `projects/heptapedal/scripts/preview.sh` for `serve`, build modes and an optional watcher; drop the
  manual wasm clippy step (FR-013)
- [X] T024 [US3] Remove heptapedal's entry from the README list and update the roadmap row; if the
  list check does not accept an empty list, give it a failing case first in
  `tools/repo/projects_check_test.sh` and then accept it (FR-014). The check already accepts an
  empty list (its fixtures start from one), so no case was added
- [X] T025 [P] [US3] Point README "Updating a crate" and `AGENTS.md` "Dependencies and lockfiles" at
  `tools/repo/repin.sh`, and mention the browser universe
- [X] T026 [P] [US3] Add `wasm-bindgen-cli` to the `leptos` group in `renovate.json5` and correct its
  comment; check with `renovate-config-validator --strict` (passed; run at the maintainer's request after
  the auto-mode check had refused it twice)
- [X] T027 [US3] Search outside `specs/`, `docker/`, `deploy/` and `.dockerignore` for `cargo-leptos`
  and `cargo leptos`; nothing left (SC-005). `docker/`, `deploy/` and `.dockerignore` stay unchanged
  (FR-015)

---

## Phase 7: Polish

- [X] T028 Run `bazel test //...` and `bazel build --config=lint //...` from a clean cache and record
  the times (research R10); check pointer comments and relative links
- [X] T029 Confirm `tasks.md` matches what was done; write the pull request description with the
  container's and CI's times, the sizes, "Changed from the plan", and the decisions made without
  asking; mark it ready
- [ ] T030 After the merge: the next ordinary pull request's CI time with `main`'s cache (SC-004); if
  over 10 minutes, propose the remote cache

---

## Dependencies & Execution Order

- T001 → T002 → Phase 2 → Phase 3 → Phase 4 (needs T002's permission) → Phase 5 → Phase 6 → Phase 7.
- T021 needs T017 and T019. T024 can follow T021, so the list entry goes only when the host check
  passed.
- Within Phase 2: T003 before T004; T006 and T007 before T008; T008 before T009.

## Parallel Examples

- T003 and T010 (two test scripts in different directories).
- T022, T023, T025 and T026 (different files).

## Implementation Strategy

User Story 1 first: once the checks cover the browser half, the remaining work is the stylesheet, the
local command and the documents. The host check is the last gate before heptapedal leaves the list.
