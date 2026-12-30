# Implementation Plan: A folder shared between the host and the agent container

**Branch**: `feature/018-host-share-folder` | **Date**: 2026-12-28 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/018-host-share-folder/spec.md`

## Summary

Each host worktree gets `.devcontainer/.share/host-to-container/` and
`.devcontainer/.share/container-to-host/`, created by `.devcontainer/initialize.sh` and ignored by
git. `devcontainer.json` bind-mounts the first read-only at `/host-share/host-to-container` and the
second writable at `/host-share/container-to-host`. The agent's container instructions, the
auto-mode context and the README say what the folders are for and what the agent may do with them;
the README's workflow-change procedure hands the workflow edit over as a patch in
`container-to-host/`. Tests come first: a new `initialize_test` runs the start-up script in a
throwaway repository, and `config_test` gains a case for the mounts, the ignore rule and the rules
text.

## Technical Context

**Language/Version**: bash (3.2-compatible on the host: `initialize.sh` runs on macOS), JSON with
comments (`devcontainer.json`), JSON (`managed-settings.json`), Markdown

**Primary Dependencies**: Dev Container CLI and Docker on the host (existing); Bazel `sh_test`
(`rules_shell`, existing)

**Storage**: files in the host worktree (`.devcontainer/.share/`); no container volume

**Testing**: `bazel test //tools/agent/...` (`config_test`, new `initialize_test`,
`portability_test`); the mounts with real Docker are checked on the host (quickstart §2)

**Target Platform**: macOS host with Docker; the agent container (Linux)

**Project Type**: repository infrastructure (agent environment)

**Performance Goals**: none beyond what a bind mount gives (a 10 MB file is read directly)

**Constraints**: no file from the folder is run, applied or opened on the host automatically; the
container must not be able to write the person's side; the image build context stays unchanged

**Scale/Scope**: one folder pair per worktree; files are handed over one at a time by hand

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Status |
|---|---|
| I. Bazel is the source of truth | Pass: the new checks are `sh_test` targets under `//tools/agent`; only the real-Docker check is manual, as for spec 003, and it is a paste-in block in the quickstart. |
| II. One version rule | Pass: no dependency added. |
| III. Projects self-contained | Pass: root agent infrastructure only. |
| IV. Publishable by design | Pass: the folder is ignored by git and left out of the image build context; the rules keep its contents out of commits, pushes and web requests, and keep secrets out of what the agent writes. |
| V. Generated code not committed | Pass: nothing generated. |
| VI. Test first | Pass: `initialize_test` and the new `config_test` case are written and seen failing before `initialize.sh`, `devcontainer.json` and the documents change. |
| Development workflow | Pass: spec, clarify, plan; the go-ahead is asked at the draft pull request. |

Re-check after Phase 1: unchanged, all pass.

## Project Structure

### Documentation (this feature)

```text
specs/018-host-share-folder/
├── plan.md
├── research.md
├── quickstart.md
├── contracts/
│   └── shared-folder.md
├── checklists/
│   └── requirements.md
└── tasks.md             # /speckit-tasks
```

No `data-model.md`: the only entities are the two folders, described in the spec's Key Entities and
in `contracts/shared-folder.md`.

### Source Code (repository root)

```text
.devcontainer/
├── initialize.sh          # creates .share/host-to-container and .share/container-to-host
├── devcontainer.json      # two more bind mounts; header comment updated
├── managed-settings.json  # environment line for /host-share; soft_deny line for container-to-host
└── agent-bootstrap.md     # "No files are shared" replaced; rules for the folder
.gitignore                 # /.devcontainer/.share
README.md                  # "Worktrees in parallel", "Changing `.github/workflows/`"
BUILD.bazel                # agent_config: + .gitignore, README.md (read by config_test)
tools/agent/
├── BUILD.bazel            # + initialize_test
└── tests/
    ├── initialize_test.sh # new
    └── config_test.sh     # + case for the shared folder
```

**Structure Decision**: everything stays where the agent environment already lives
(`.devcontainer/`, `tools/agent/`, the README section "Coding agents in containers").

## Complexity Tracking

None.
