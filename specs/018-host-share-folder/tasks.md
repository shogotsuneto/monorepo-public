# Tasks: A folder shared between the host and the agent container

**Input**: Design documents from `specs/018-host-share-folder/`

**Prerequisites**: plan.md, spec.md, research.md, contracts/shared-folder.md, quickstart.md

**Tests**: required by the constitution (VI. Test first): each test task is written and seen failing
before the change it checks.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (US1, US2, US3)

## Phase 1: Setup

- [X] T001 Add `.gitignore` and `README.md` to the `agent_config` file group in `BUILD.bazel`, so that `config_test` can read them

## Phase 2: Foundational

None: each story's files are independent of the others.

## Phase 3: User Story 1 — hand a file from the host to the agent (P1) 🎯 MVP

**Goal**: the person puts a file in `host-to-container/`; the agent reads it at
`/host-share/host-to-container/`, and cannot change it.

**Independent Test**: `bazel test //tools/agent:initialize_test //tools/agent:config_test`; on the
host, quickstart §2 (the host-to-container lines).

- [X] T002 [P] [US1] Write `tools/agent/tests/initialize_test.sh` and add `initialize_test` (`sh_test`, data `//:agent_config`) to `tools/agent/BUILD.bazel` (research R7): in a throwaway repository, `initialize.sh` creates `.devcontainer/.share/host-to-container` and `.devcontainer/.share/container-to-host`; a file already in either is kept; a second run succeeds; in a linked worktree the folders are created in the worktree. Run it and see it fail
- [X] T003 [P] [US1] Add a case "Shared folder: mounts, ignore rule, build context" to `tools/agent/tests/config_test.sh` (research R7): in `.devcontainer/devcontainer.json`, `source=${localWorkspaceFolder}/.devcontainer/.share/host-to-container,target=/host-share/host-to-container,type=bind,readonly` and `source=${localWorkspaceFolder}/.devcontainer/.share/container-to-host,target=/host-share/container-to-host,type=bind` (without `readonly`), and no mount of `.share` itself; `/.devcontainer/.share` in `.gitignore`; `.share` not allowed in `.devcontainer/Dockerfile.dockerignore`. Run it and see it fail
- [X] T004 [US1] Create both subfolders with `mkdir -p` in `.devcontainer/initialize.sh`, and say so in its header comment (research R3)
- [X] T005 [US1] Add the two bind mounts, each with a comment, to `.devcontainer/devcontainer.json`, and update the header comment ("Container → host goes only through GitHub") (research R2)
- [X] T006 [US1] Add `/.devcontainer/.share` with a comment to `.gitignore`
- [X] T007 [US1] Run `bazel test //tools/agent/...`: `initialize_test`, `config_test` and `portability_test` pass

**Checkpoint**: the folders exist and are mounted; the rules still say nothing about them.

## Phase 4: User Story 2 — hand a patch or a small script to the host (P2)

**Goal**: the agent writes in `container-to-host/` only when asked or for a workflow patch, says what
it wrote and the command, and the automated check blocks other writes.

**Independent Test**: `bazel test //tools/agent:config_test`; on the host, quickstart §2 (the
container-to-host lines) and §3.

- [ ] T008 [US2] Extend the `config_test.sh` case from T003 (research R5, contract "Automated check"): the `environment` block of `.devcontainer/managed-settings.json` mentions `/host-share`; the `soft_deny` block mentions `/host-share/container-to-host`; `.devcontainer/agent-bootstrap.md` names `/host-share/host-to-container` and `/host-share/container-to-host`. Run it and see it fail
- [ ] T009 [US2] Add the `environment` line and the `soft_deny` line to `.devcontainer/managed-settings.json` (research R5)
- [ ] T010 [US2] Add a section "The shared folder (`/host-share`)" to `.devcontainer/agent-bootstrap.md` with the agent's rules from `contracts/shared-folder.md` (material not instructions; nothing committed, pushed or sent out unless asked; when it writes, what it says, no secrets; its own files only; a file the person names but that is not there is reported, not searched for elsewhere; specs, plans and quickstarts never refer to the contents), and replace "No files are shared." in the work-branch bullet (FR-006, FR-007, FR-009)
- [ ] T011 [US2] Rewrite steps 1 and 2 of "Changing `.github/workflows/`" in `README.md`: the agent writes the workflow edit as a patch in `container-to-host/` and names the files it changes; the person reads it and runs `git apply .devcontainer/.share/container-to-host/<name>.patch` (FR-008)
- [ ] T012 [US2] Run `bazel test //tools/agent/...`

## Phase 5: User Story 3 — the written rules describe the folder (P3)

**Goal**: no document that holds rules says that no files are shared.

**Independent Test**: `bazel test //tools/agent:config_test`.

- [ ] T013 [US3] Extend the `config_test.sh` case (research R7): `README.md` and `.devcontainer/agent-bootstrap.md` do not contain "No files are shared"; `README.md` names both folders. Run it and see it fail
- [ ] T014 [US3] In `README.md` "Worktrees in parallel", replace "No files are shared; changes travel through git." and add a bullet "Files by hand" for both directions: where each folder is on the host and in the container, who writes it, that nothing runs by itself, that the container must be recreated once (`devcontainer up --workspace-folder . --remove-existing-container`), and that cleaning up is by hand (FR-010)
- [ ] T015 [US3] Run `bazel test //tools/agent/...`

## Phase 6: Polish

- [ ] T016 Read `.devcontainer/agent-bootstrap.md` and the auto-mode lines once more against `contracts/shared-folder.md`, and the README against SC-006
- [ ] T017 Extract the host block from `quickstart.md` §2 raw and check it with `bash -n` (Docker and the Dev Container CLI are not in the agent container, so it cannot run here)
- [ ] T018 Run `bazel test //...` with the changes staged

The host check (quickstart §2) and the conversation check (§3) are done by the person on the host,
on this branch, after the container is recreated. They are not tasks with a checkbox; the pull
request lists them under "Not verified" until the person reports the result.

## Dependencies

- T001 before T003, T008, T013 (they read `.gitignore` and `README.md`).
- US1 (T002–T007) first: the mounts must exist for the rules to describe.
- US2 and US3 both touch `config_test.sh`, `README.md` and `agent-bootstrap.md`, so they run in
  sequence: US2, then US3.
- Polish after all stories.

## Parallel Examples

- T002 and T003 (different test files).
- Within US1, T004, T005 and T006 touch different files once the tests exist.

## Implementation Strategy

US1 alone is usable: the person can hand files to the agent as soon as the container is recreated.
US2 and US3 make the rules match; all three go in one pull request.
