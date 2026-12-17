# Implementation Plan: Build and Test heptapedal's Native Crates with Bazel

**Branch**: `feature/009-heptapedal-bazel-build` | **Date**: 2026-12-17 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/009-heptapedal-bazel-build/spec.md`

## Summary

Move heptapedal's Cargo workspace, dependency versions and lockfile to the root. Generate Bazel
targets for external crates from them with `rules_rust`'s `crate_universe`, and write one
`BUILD.bazel` per native crate. Two changes make that possible: Postgres connections use rustls
instead of OpenSSL (research R3), and `frontend`'s dependencies apply only to wasm (R4). Tests
generate their keys at run time (R5). The README entry says what is still missing, and the project
check accepts that form (R6). CI saves a trimmed cache from `main` only (R8).

The approach was tried in a throwaway clone before this plan was written. All native crates built,
84 tests passed and 14 were ignored.

## Technical Context

**Language/Version**: Rust 1.96.0, edition 2024; bash for the repository checks.

**Primary Dependencies**: `rules_rust` 0.75.0, already pinned, and its `crate_universe` extension.
External crates stay at the versions in heptapedal's lockfile. The change adds no new crate and
removes OpenSSL's and those only it needed.

**Storage**: N/A. Tests that need a database stay ignored.

**Testing**: `rust_test` for each native crate; `sh_test` for the repository checks.

**Target Platform**: Linux x86-64 (CI) and arm64 (agent container). macOS arm64 is in the list of
supported platforms but is not verified.

**Project Type**: monorepo build integration of a web service with a CLI.

**Performance Goals**: an ordinary pull request's CI within 10 minutes (SC-004).

**Constraints**: nothing to install beyond the documented prerequisites (FR-004); no private key in
the tree (FR-006); the existing CI passes before the workflow change is pushed (FR-022).

**Scale/Scope**: 8 crates, 98 tests, about 480 locked packages.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Result |
|---|---|---|
| I. Bazel | the native crates build, test and lint under `//...`; the browser half is outside until part 2, stated in the README entry | Pass, with the stated gap |
| II. One version | one root workspace and lockfile; a new check keeps it so (R2) | Pass |
| III. Self-contained projects | targets visible only inside the project; own README and, now, licence | Pass |
| IV. Publishable by design | no key committed, only generated; pull request CI gets no secret | Pass |
| V. Generated code / lockfiles | `Cargo.lock`, `cargo-bazel-lock.json` and `MODULE.bazel.lock` are committed, and CI fails when they are stale | Pass |
| VI. Test first | the changed project check and the new version check get failing tests first; for the build, the imported tests are the tests, and those with redacted keys fail before R5 | Pass |

After the design: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/009-heptapedal-bazel-build/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/not-yet-integrated-list.md
├── checklists/requirements.md
└── tasks.md             # by /speckit-tasks
```

### Source Code (repository root)

```text
Cargo.toml                    new: workspace, every external version, temporary cargo-leptos settings
Cargo.lock                    moved from projects/heptapedal/
cargo-bazel-lock.json         new: crate_universe's lockfile
MODULE.bazel, MODULE.bazel.lock, BUILD.bazel, .bazelignore, renovate.json5
README.md, AGENTS.md          the half-integrated state, updating crates, the roadmap
.github/workflows/ci.yml      cache handling (pushed by the maintainer)
tools/repo/
├── check_projects.sh, projects_check_test.sh      the README list's second form
├── check_cargo_versions.sh, its tests              new: versions and lockfile only at the root
└── compare_crate_lockfiles.sh, its tests           new: both crate lockfiles hold the same crates
projects/heptapedal/
├── LICENSE                   new
├── README.md, CLAUDE.md, deploy/README.md, docs/, scripts/preview.sh   corrected
├── Cargo.toml, Cargo.lock, renovate.json5, .github/   removed
└── crates/<crate>/
    ├── BUILD.bazel           new (frontend: exports its manifest only)
    └── Cargo.toml            versions from the workspace
```

**Structure Decision**: the project keeps its layout. Only what constitution II requires at the root
moves there.

## Order of work

1. Repository checks, test first: the list's second form and the version check.
2. Root workspace, `crate_universe` and the crates' targets.
3. Test keys.
4. Deletions, licence, documents and update-bot rules.
5. Checks in the container. The maintainer runs the web development check once on the host.
6. The workflow diff goes to the maintainer, who pushes it to this branch. CI times are read from the
   pull request, and again after the merge, when `main` has a cache.

## Complexity Tracking

No violation to justify.
