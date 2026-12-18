# Implementation Plan: Build heptapedal's Browser Bundle with Bazel

**Branch**: `feature/012-heptapedal-site-bazel` | **Date**: 2026-12-18 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/012-heptapedal-site-bazel/spec.md`

## Summary

Bazel builds heptapedal's site: a rule in the project builds the browser half for wasm, runs
wasm-bindgen and Tailwind, names the files by their hashes and writes `hash.txt` (research R5). The
browser half takes its crates from a second, browser-only crate universe whose versions are checked
against `Cargo.lock`, because compile-time macros must not see the server's features (R1).
wasm-bindgen's command is built from source at the library's version, from the root workspace (R2).
Server function names are made independent of the build directory (R3). `bazel run
//projects/heptapedal:serve` replaces `cargo-leptos` (R8). heptapedal leaves the not-yet-integrated
list.

The approach was tried in a throwaway work tree: the wasm, the script and the hashed directory were
built, lint covered the browser half, and two clean builds gave the same files. The stylesheet and
the optimizer wait for the maintainer's permission to download from GitHub (R6, R7).

## Technical Context

**Language/Version**: Rust 1.96.0, edition 2024, for the host and `wasm32-unknown-unknown`; Starlark
and bash for the rule and checks.

**Primary Dependencies**: `rules_rust` 0.75.0 (`crate_universe`, clippy and rustfmt aspects);
`wasm-bindgen-cli` 0.2.130 (new, from crates.io, 63 packages); Tailwind's standalone command v4 and
Binaryen's `wasm-opt` (new, prebuilt, pinned by checksum); `platforms` 1.1.0 (already in the graph).

**Storage**: N/A. The local database is unchanged.

**Testing**: `sh_test` for the site and the lockfile check; the existing `bazel test //...` and lint
build.

**Target Platform**: built on Linux x86-64 (CI), Linux arm64 (agent container), macOS arm64 (host,
checked once); the browser half runs in browsers.

**Project Type**: monorepo build integration of a web service.

**Performance Goals**: an ordinary pull request's CI within 10 minutes with `main`'s cache (SC-004);
a local check of a change within 60 s (SC-003).

**Constraints**: no `cargo-leptos`; one version per crate (constitution II); downloads only from
domains the container already allows, GitHub ones with the maintainer's permission.

**Scale/Scope**: 2 browser-side targets, about 180 browser-side packages, 3 bundle files.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Result |
|---|---|---|
| I. Bazel | the bundle is built, tested and linted under `//...`; nothing else builds it | Pass |
| II. One version | versions written once, in the root `Cargo.toml` and `MODULE.bazel`; the browser universe's lockfile is a copy checked against `Cargo.lock` (R1); the wasm-bindgen command shares the library's version (R2) | Pass |
| III. Self-contained projects | the site rule lives in the project; the shared wasm-bindgen command is root tooling under `tools/` | Pass |
| IV. Publishable by design | no secret; downloads pinned by checksum | Pass |
| V. Generated code / lockfiles | the new lockfiles are committed; the site is a build output only | Pass |
| VI. Test first | the site and lockfile checks are seen failing on hand-made cases before the rule and script; lint and compile failures are seen on deliberate breaks | Pass |

After the design: unchanged. The browser half's dependency names are listed twice (R1, cost), which
the Complexity Tracking table explains.

## Project Structure

### Documentation (this feature)

```text
specs/012-heptapedal-site-bazel/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/site.md
└── tasks.md
```

### Source Code (repository root)

```text
MODULE.bazel                 # wasm target, browser universe, annotations, Tailwind and Binaryen pins, platforms
Cargo.toml                   # wasm-bindgen-cli version, tools/wasm-bindgen member, no leptos metadata
Cargo.lock, cargo-bazel-lock.json, Cargo.wasm.lock, cargo-bazel-lock-wasm.json, MODULE.bazel.lock
renovate.json5               # leptos group takes wasm-bindgen-cli
README.md                    # list entry and roadmap; "Updating a crate" uses tools/repo/repin.sh
tools/wasm-bindgen/          # Cargo.toml, src/main.rs, BUILD.bazel: the command
tools/repo/
├── repin.sh                 # repin, copy Cargo.lock, repin again
├── check_wasm_lockfile.sh   # + _test.sh, BUILD.bazel entries
projects/heptapedal/
├── BUILD.bazel              # site, site_test, serve
├── build/                   # site.bzl, make_site.sh, serve.sh, check_site.sh (+ its test), BUILD.bazel
├── crates/app/BUILD.bazel   # app_hydrate; SERVER_FN_OVERRIDE_KEY on both targets
├── crates/frontend/BUILD.bazel  # the wasm library
├── crates/frontend/Cargo.toml   # comment no longer names cargo-leptos
├── README.md, CLAUDE.md, docs/dev-preview.md, scripts/preview.sh
```

**Structure Decision**: build code for this project's site stays in the project (`build/`); the
wasm-bindgen command and the repin script are shared tooling at the root, like part 1's checks.

## Order of work

1. Checks, test first: the lockfile check and the site check on hand-made inputs.
2. Browser universe, annotations, `app_hydrate`, `frontend` (R1, R3, R4); the wasm-bindgen command (R2).
3. The site rule without the stylesheet; lint through it (R5).
4. After the maintainer's permission: Tailwind and Binaryen pins (R6, R7); the stylesheet; `-c opt`.
5. `serve`, removal of `cargo-leptos` settings, documents, README list, update-bot group (R8, R12).
6. Checks in the container (quickstart), times. The maintainer's host check.

## Complexity Tracking

| Addition | Why needed | Simpler alternative rejected because |
|---|---|---|
| A second crate universe with its own lockfiles | compile-time macros must not get the server's features (R1) | one universe: tried, the browser half does not compile; the narrower forms fail inside `crate_universe` |
| The browser half's dependency names in `MODULE.bazel` too | `crate.from_specs` needs them | reading them from the manifests is the failing option above; `//tools/repo:wasm_specs_test` keeps the two lists equal |
| Macros and build scripts built twice, once per universe (94 crates on the browser side) | the browser universe needs its own macros (R1) | sharing them is the one-universe option above; the cost is cold-build time and cache size only |
| A crate under `tools/` for the wasm-bindgen command | the command at the library's exact version, one lockfile | the `rules_rust` command is 0.2.121; a prebuilt download writes the version twice |
