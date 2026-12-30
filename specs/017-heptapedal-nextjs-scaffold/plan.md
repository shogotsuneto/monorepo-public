# Implementation Plan: Scaffold heptapedal's Next Web Frontend

**Branch**: `feature/017-heptapedal-nextjs-scaffold` | **Date**: 2026-12-24 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/017-heptapedal-nextjs-scaffold/spec.md`

## Summary

Add a Next.js (App Router, TypeScript) frontend at `projects/heptapedal/web/` with one placeholder
page, built and checked entirely by Bazel. This is the repository's first JavaScript: a root pnpm
workspace and catalog, rules_js with a hermetic Node, a type-check test, ESLint in `--config=lint`,
and a Playwright end-to-end test driving a headless Chromium pinned in `MODULE.bazel`. Tailwind is pinned to
the Leptos side's version, with a test that fails if the two drift. Local development is a
`js_run_devserver` target run under `ibazel`. The Leptos UI, the image and publishing are untouched.
Choices and alternatives are in [research.md](research.md).

## Technical Context

**Language/Version**: TypeScript (newest version Next accepts, R4) on Node (newest LTS the rules_js
toolchain knows, R1)

**Primary Dependencies**: Next.js 16.x, React 19.x, Tailwind 4.3.5 (`@tailwindcss/postcss`);
Bazel: `aspect_rules_js` 3.6.x, an ESLint aspect of the repository's own; the headless shell pinned per machine
in `MODULE.bazel` (research, "Found during implementation")

**Storage**: N/A (no data)

**Testing**: Playwright 1.66.x (Chromium headless shell) as `js_test`; `tsc --noEmit` as a test;
ESLint through the lint aspect; a version-check test (`tools/repo/`)

**Target Platform**: browsers; build and tests on Linux x86-64 (CI), Linux arm64 (agent container),
macOS arm64 (host)

**Project Type**: web application (frontend only, inside an existing project)

**Performance Goals**: browser test target under 1 minute with a warm cache (SC-003)

**Constraints**: no network inside build actions and tests; nothing installed by hand (FR-006); no
change to the Leptos UI, the image or the release (FR-003, FR-013)

**Scale/Scope**: one page, one end-to-end test, about fifteen new files plus root configuration

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Status |
|---|---|---|
| I. Bazel is the source of truth | Build, type check, lint, browser test and dev server are Bazel targets; no `no-sandbox` exception planned. `ibazel` only watches and calls Bazel. | Pass |
| II. One version rule | npm versions only in the root catalog and lockfile; Node and rulesets in `MODULE.bazel`; `ibazel` in `.mise.toml`; Tailwind's two forms held to one version by a test (R6). The browser follows the Playwright version in the lockfile. | Pass |
| III. Self-contained projects | Frontend code under `projects/heptapedal/web/`, private visibility. Root gets only workspace files, toolchains and the shared lint aspect. | Pass |
| IV. Publishable by design | No secrets; nothing deploys; CI workflow change (cache key) only, still without secrets. All text in English. | Pass |
| V. Lockfiles committed | `pnpm-lock.yaml` and `MODULE.bazel.lock` committed with the change; no generated code committed (`.next/` is a Bazel output; `next-env.d.ts` is written by Bazel and listed in `.gitignore`). | Pass |
| VI. Test first | The end-to-end test, the type-check test and the version check are written first and seen to fail (no page / broken type / mismatched version) before the code that makes them pass. | Pass |
| Development workflow, roles | Steps left to the maintainer (firewall domains, container recreation, workflow push, host check) are in the spec's "Who Does What" and were raised in the conversation. | Pass |

Re-checked after Phase 1: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/017-heptapedal-nextjs-scaffold/
├── plan.md
├── research.md
├── data-model.md        # no entities; says so
├── quickstart.md
├── contracts/
│   └── targets.md       # the commands and targets others rely on
├── checklists/requirements.md
└── tasks.md             # /speckit-tasks
```

### Source Code (repository root)

```text
package.json                 # private workspace root: ESLint, for tools/lint
pnpm-workspace.yaml          # packages + catalog (every npm version)
pnpm-lock.yaml
REPO.bazel                   # ignores node_modules directories
MODULE.bazel                 # + rules_js, Node, npm, the headless shell per machine
.bazelrc                     # + ESLint aspect in build:lint
.mise.toml                   # + bazel-watcher (ibazel)
.devcontainer/Dockerfile     # + Chromium's system libraries
.github/workflows/ci.yml     # + pnpm-lock.yaml in the download cache key (maintainer pushes)
tools/lint/
├── BUILD.bazel
└── linters.bzl              # ESLint aspect
tools/repo/
├── BUILD.bazel              # + the Tailwind and npm version tests
├── repin.sh                 # + lockfile refresh with the Bazel-provided pnpm
├── check_tailwind_version.sh (+ _test.sh)
└── check_npm_versions.sh (+ _test.sh)
projects/heptapedal/
├── README.md                # + section on the new frontend
└── web/
    ├── BUILD.bazel          # build, typecheck, e2e, dev, lint targets
    ├── README.md
    ├── package.json         # "catalog:" references only
    ├── next.config.ts
    ├── tsconfig.json
    ├── eslint.config.mjs
    ├── postcss.config.mjs
    ├── playwright.config.ts
    ├── app/
    │   ├── layout.tsx
    │   ├── page.tsx         # heading "Heptapedal" + empty <nav>
    │   └── globals.css      # @import "tailwindcss"
    └── e2e/
        ├── browser.ts       # the headless shell's path, and its version against Playwright's
        ├── setup.ts         # global setup: the version check, then the server
        ├── server.ts        # serves the build through Next's API on port 0, hands the address on
        └── home.spec.ts
```

**Structure Decision**: one new Bazel and npm package inside heptapedal (R9); everything else is root
infrastructure the next JavaScript project reuses.

## Complexity Tracking

No constitution violations. Steps that fall to the maintainer, and why they cannot be avoided, are in
research R7 (firewall, container libraries, workflow cache key) and the spec.
