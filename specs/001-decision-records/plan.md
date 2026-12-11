# Implementation Plan: Decision Records Without ADRs

**Branch**: `feature/001-decision-records` | **Date**: 2026-12-11 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/001-decision-records/spec.md`

## Summary

Write down, in the constitution and `AGENTS.md`, that the repository has no ADRs: decisions live in
each change's spec and plan, and are found by tracing from the implementation (last change → commit
→ pull request → spec). Make the repository keep that trail intact:
- only merge-commit merges (settings and ruleset);
- a pull request template with a `Spec:` line;
- `.git-blame-ignore-revs` for bulk mechanical changes;
- a Bazel test that fails on references to spec paths that do not exist.

Bot-opened dependency updates are recorded as the one exception to Spec Kit (constitution 1.1.0).
Details and rejected alternatives: [research.md](research.md).

## Technical Context

**Language/Version**: Bash (scripts and tests), Markdown (rules), JSON via `gh api` (repository settings)

**Primary Dependencies**: `rules_shell` `sh_test` (already in `MODULE.bazel`), `git`, `gh`

**Storage**: N/A

**Testing**: `bazel test //...` (`//tools/repo:find_broken_spec_refs_test`, `//tools/repo:repo_spec_refs_test`)

**Target Platform**: macOS hosts and `ubuntu-latest` CI runners

**Project Type**: Repository tooling and documentation

**Performance Goals**: The whole-tree check finishes in a few seconds on the current tree. It runs on every `bazel test //...`, uncached.

**Constraints**: The repository is SHA-256. Everything written is public and in English.

**Scale/Scope**: Fewer than 200 tracked files today; must stay usable as projects are imported (thousands of files)

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Status | Notes |
|---|---|---|
| I. Bazel is the source of truth | Pass, with a marked exception | The checks are Bazel tests. `repo_spec_refs_test` runs unsandboxed and uncached (`local`, `external`); justified under Complexity Tracking |
| II. One Version Rule | Pass | No new dependencies |
| III. Projects self-contained | Pass | Root-level tooling only, in `tools/repo` |
| IV. Publishable by design | Pass | No secrets. Repository settings are changed by the maintainer's own `gh`, not by a workflow |
| V. Generated code / lockfiles | Pass | Nothing generated. `MODULE.bazel.lock` is unchanged (no new modules) |
| VI. Test first | Pass | `find_broken_spec_refs_test` is written before the checker and seen failing. Rule text is checked through quickstart questions |
| Development workflow | Pass, with an amendment | The constitution gains guidance (MINOR, 1.1.0), reviewed in this pull request |

Post-design re-check: unchanged. The only exception is the unsandboxed whole-tree test.

## Project Structure

### Documentation (this feature)

```text
specs/001-decision-records/
├── spec.md
├── plan.md              # this file
├── research.md          # decisions R1–R6
├── data-model.md        # what links to what along the trail
├── quickstart.md        # how to verify
├── contracts/
│   └── find-broken-spec-refs.md   # checker input/output
├── checklists/requirements.md
└── tasks.md             # /speckit-tasks
```

### Source Code (repository root)

```text
.specify/memory/constitution.md   # 1.1.0: decisions in specs, bot-update exception
AGENTS.md                         # "Decisions and their trail", PR description, merging, blame-ignore
README.md                         # where decisions are recorded
.github/pull_request_template.md  # Spec / Verified / Not verified
.git-blame-ignore-revs            # comment header; entries added as needed
tools/repo/
├── BUILD.bazel                   # + find_broken_spec_refs_test, repo_spec_refs_test
├── find_broken_spec_refs.sh            # the checker (contract: contracts/find-broken-spec-refs.md)
├── find_broken_spec_refs_test.sh             # fixture tests, sandboxed
└── repo_spec_refs_test.sh            # runs the checker on the real tree
```

Repository settings (not in the tree): merge method settings and the `main` ruleset's
`allowed_merge_methods`, applied after the pull request is approved. The commands are in quickstart.md.

**Structure Decision**: everything is repository-level, so it goes under `tools/repo/`, next to
the existing `policy_test`, and in root-level documents.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| `repo_spec_refs_test` is tagged `local` + `external` (unsandboxed, never cached) | Its real input is every tracked file, which Bazel cannot declare without every package exporting its files | A root `glob(["**"])` stops at package boundaries and misses `tools/repo/` and future `projects/*`. A CI step outside Bazel would violate principle I. The checker logic itself stays sandboxed and cached in `find_broken_spec_refs_test` |
