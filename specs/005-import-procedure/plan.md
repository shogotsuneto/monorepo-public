# Implementation Plan: Import Procedure (Copy a Project's Files into `projects/<name>/`)

**Branch**: `feature/005-import-procedure` | **Date**: 2026-12-13 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/005-import-procedure/spec.md`

## Summary

Add a host-run script, `tools/import/import.sh`, that copies the tracked files of one source commit
into `projects/<name>/` as one commit on the import spec's branch. The script:

1. clones the source bare into a temporary directory;
2. writes each blob byte for byte into a staging directory (research R1);
3. scans the staging directory with the pinned gitleaks, ignoring any configuration the source
   brings (R2);
4. shows the files with review markers and asks for confirmation;
5. writes the files, the `ORIGIN` record (R3) and the "not yet integrated" mark, which is a
   `.bazelignore` line plus a README list entry (R4).

New and changed repository checks:

- a new check in `//tools/repo` keeps `ORIGIN` records complete, and keeps the README list equal to
  the mark;
- `repo_spec_refs_test` skips projects that are not yet integrated.

Documentation changes:

- constitution III and IV are redefined (files only, scan of the copied files), with a temporary
  exception added to I and II, as version 2.0.0;
- the README and AGENTS.md are updated to match (R8).

## Technical Context

**Language/Version**: Bash (scripts and tests; compatible with macOS bash 3.2 and BSD userland,
because the import runs on the host), Markdown

**Primary Dependencies**:
- runtime, on the host: git ≥ 2.45, and gitleaks at the `.mise.toml` pin;
- tests: `rules_shell` and git, with a fake gitleaks.

**Storage**: Files in the repository (`projects/<name>/ORIGIN`, `.bazelignore`, `README.md`), and
temporary directories during a run

**Testing**: `bazel test //...`:
- `//tools/import:import_test`;
- `//tools/import:portability_test`;
- `//tools/repo:projects_check_test` on fixture trees;
- `//tools/repo:projects_test` on the checkout;
- `//tools/repo:spec_refs_filelist_test` on fixture trees;
- `//tools/repo:repo_spec_refs_test`, changed.

A real-gitleaks check is in quickstart.md.

**Target Platform**:
- the script: the maintainer's Mac and Linux hosts;
- the tests: Linux (CI and the agent container).

**Project Type**: Repository tooling (root `tools/`), plus constitution and documentation changes

**Performance Goals**: An import of a project of a few thousand files finishes in well under a
minute, excluding the clone. There is no hard target, since an import is a rare manual step.

**Constraints**:
- byte-exact copy;
- no change to the target before confirmation, and a restored target on any failure;
- nothing from the source's configuration may weaken the scan;
- a private source's location never reaches a commit;
- English.

**Scale/Scope**: about 10 new or changed files under `tools/`, a constitution MAJOR amendment, and
README and AGENTS.md edits

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Status | Notes |
|---|---|---|
| I. Bazel is the source of truth | Pass, with a marked exception | The script and checks are tested under `bazel test //...`. A freshly imported project is excluded from Bazel through `.bazelignore` until its integration: a temporary exception, written into I by this change (FR-002a), with its way out (integration) |
| II. One Version Rule | Pass, with a marked exception | No new tool or version: gitleaks stays pinned only in `.mise.toml`, and the tests use a fake (R7). An imported project keeps its own pins until integration, written into II as a temporary exception |
| III. Projects self-contained | Pass (amended) | The procedure lives under `tools/`. It writes only `projects/<name>/` plus two root bookkeeping lines. III is redefined: files only, with `ORIGIN`. The tag prefix rule is kept |
| IV. Publishable by design | Pass (amended) | The copied files are scanned before anything is written, with the source's allow-lists ignored (R2). Files at risk are marked for a person's review. Publication happens only after the spec is approved (FR-021a). A private location is never recorded. No workflow changes |
| V. Generated code / lockfiles | Pass | Nothing is generated. `MODULE.bazel.lock` is unchanged (`rules_shell` only). An imported project's own lockfiles are copied as they are |
| VI. Test first | Pass | Each script's tests are written first and seen failing. The acceptance scenarios map to test cases (R7) |
| Development workflow | Pass | Spec → clarify → plan → review before implementation. The amendment goes through this spec |
| Governance (versioning) | Pass | Redefining III and IV is MAJOR: 2.0.0 |

Post-design re-check: unchanged. The exceptions in I and II are not deviations of this plan. They
are written into the constitution by this change, with their way out.

## Project Structure

### Documentation (this feature)

```text
specs/005-import-procedure/
├── spec.md
├── plan.md
├── research.md            # R0–R8
├── data-model.md          # source, commit, project states, ORIGIN, import commit
├── quickstart.md          # automated checks; manual run with the real gitleaks
├── contracts/
│   ├── import-cli.md      # tools/import/import.sh
│   └── origin-record.md   # ORIGIN, commit message, README list, .bazelignore, checks
├── checklists/requirements.md
└── tasks.md               # /speckit-tasks
```

### Source Code (repository root)

```text
tools/import/
├── BUILD.bazel
├── import.sh                    # the procedure (contracts/import-cli.md)
└── tests/
    ├── lib.sh                   # throwaway repos (SHA-1 source, SHA-256 target), fake gitleaks, asserts
    ├── import_test.sh           # acceptance scenarios and edge cases
    └── portability_test.sh      # bash 3.2 rules for import.sh
tools/repo/
├── BUILD.bazel                  # + projects_check_test, projects_test
├── check_projects.sh            # ORIGIN, .bazelignore, README list (contracts/origin-record.md)
├── projects_check_test.sh       # check_projects.sh on fixture trees
├── projects_test.sh             # check_projects.sh on the checkout (local, external)
├── spec_refs_filelist.sh        # tracked files to check: minus Spec Kit files and projects in .bazelignore
├── spec_refs_filelist_test.sh   # spec_refs_filelist.sh on fixture trees
└── repo_spec_refs_test.sh       # pipes spec_refs_filelist.sh into the tool
BUILD.bazel                      # exports README.md and .bazelignore for the checks, if needed
.bazelignore                     # created empty of projects/ lines, with a header comment
README.md                        # Layout, Principle 4, "Importing a project" with the list, Roadmap
AGENTS.md                        # Projects; Decisions and how to find them
.specify/memory/constitution.md  # I, II (exceptions), III, IV (redefined); 2.0.0
```

**Structure Decision**: The procedure and its tests go in a new `tools/import/` package, kept apart
from `tools/agent/`, which is the container tooling. The checks of the repository's invariants join
`tools/repo/`, beside the spec-reference check they extend. The test library is a separate one for
`tools/import`. It borrows `tools/agent`'s helpers by pattern, not by dependency, so neither package
reaches into the other.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| A freshly imported project is not built by Bazel and keeps its own versions (I, II) until its integration | The import and the integration are separate pull requests, so the copied files can be reviewed apart from the changes that adapt them (FR-017) | Importing and integrating in one pull request mixes copied and changed lines in one diff, so review cannot tell what was adapted. Letting CI fail until integration would block the import's merge. The exception is temporary, written into the constitution, listed in the README, and checked |
| `projects_test` runs outside the sandbox and is never cached (`local`, `external`) | Its input is the whole `projects/` tree and the README, which cannot be declared as `data` once projects have their own `BUILD` files | The same trade-off as `repo_spec_refs_test` (specs/001-decision-records/research.md R4). Its logic is tested hermetically in `projects_check_test` |
