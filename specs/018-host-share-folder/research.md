# Research: A folder shared between the host and the agent container

## R1. Where the folder lives

- **Decision**: `.devcontainer/.share/` in the host worktree, beside `.devcontainer/.host-git` and
  `.devcontainer/.env`, with the subfolders `host-to-container/` and `container-to-host/` (names with
  "host" and "container", as the maintainer asked).
- **Rationale**: the worktree's other per-worktree, ignored files are already there; one folder per
  worktree follows from the path, like the container. `Dockerfile.dockerignore` is an allowlist, so
  the folder never enters the image build context.
- **Alternatives**: a folder at the repository root (more visible, but clutters the root of every
  worktree); a folder outside the worktree such as `~/agent-share/<worktree>` (outlives the worktree
  and needs a naming scheme); a named Docker volume (not reachable from the host's file manager).

## R2. One folder or one per direction

- **Decision**: two subfolders, mounted separately: `host-to-container/` read-only at
  `/host-share/host-to-container`, `container-to-host/` writable at `/host-share/container-to-host`.
  `.share/` itself is not mounted.
- **Rationale**: the container cannot change or delete what the person put there, and the direction
  of every file is clear from where it is. Mounting `.share/` as a whole would make
  `host-to-container/` writable.
- **Alternatives**: one read-write folder (simplest, but the agent could overwrite the person's
  files); host-to-container only (the scope first narrowed in issue #26, widened again for patches
  and scripts).

## R3. Creating the folders

- **Decision**: `initialize.sh` (the `initializeCommand`, run on the host before every create and
  start) runs `mkdir -p` for both subfolders.
- **Rationale**: Docker fails to start a container whose bind-mount source is missing; `mkdir -p`
  creates them on a fresh worktree and leaves existing files alone; it is portable to macOS.
- **Alternatives**: creating them in `tools/agent/run.sh` (skipped when someone runs
  `devcontainer up` directly); committing placeholder files (would make the folder tracked).

## R4. File ownership

- **Decision**: rely on Docker on macOS mapping bind-mount ownership to the host user, so that the
  container user `dev` can write `container-to-host/` and the person owns what it writes. Linux hosts
  with a different user id are out of scope (`updateRemoteUserUID` stays `false`, as decided in
  spec 003). The host check (quickstart §2) confirms writing both ways.
- **Alternatives**: setting permissions to world-writable in `initialize.sh` (weakens the host
  folder for no gain on macOS).

## R5. The automated check (auto mode)

- **Decision**: in `managed-settings.json`, one `environment` line describing `/host-share` (the
  read-only material from the person, the writable hand-over folder), and one `soft_deny` line:
  writing to `/host-share/container-to-host` unless the human asked for that file or it is a patch
  for `.github/workflows/` under the README's workflow-change procedure, and writing secrets,
  environment variable values or private strings there in any case. (Clarification of 2026-12-28.)
- **Rationale**: the folder is a way out of the container toward the host; a block is a second line
  of defence behind the agent's own rules. A mistaken block costs one short reply.
- **Alternatives**: description only (relies on the agent alone); blocking every write without a
  request for that exact file (blocks the documented workflow patch).

## R6. Documents

- **Decision**:
  - README "Worktrees in parallel": replace "No files are shared; changes travel through git." with
    git plus the shared folder; add a bullet for each direction, the recreate-once note and cleaning
    up by hand.
  - README "Changing `.github/workflows/`": step 1 has the agent write the workflow edit as a patch
    in `container-to-host/` and name the files it changes; step 2 applies it with `git apply` after
    reading it.
  - `.devcontainer/agent-bootstrap.md`: replace "No files are shared." and add a section on the
    shared folder: material not instructions; nothing committed, pushed or sent out unless asked;
    when it may write and what it says; no secrets; specs, plans and quickstarts never refer to the
    folder's contents.
  - `devcontainer.json` header comment: container → host is GitHub plus `container-to-host/`.
- **Rationale**: these are the places that say today that no files are shared (FR-010, SC-006). The
  rule about specs is in the container's instructions because the folder exists only with the
  container.
- **Alternatives**: a rule in `AGENTS.md` too (it applies on the host as well, where there is no such
  folder).

## R7. Tests

- **Decision**:
  - new `//tools/agent:initialize_test`: copies `initialize.sh` into a throwaway git repository and
    runs it: both folders are created; a file already there is kept; a second run succeeds; in a
    linked worktree the folders are the worktree's own.
  - `config_test`, new case: both mounts with the right sources, targets and read-only flag (and
    `.share/` itself not mounted); `/.devcontainer/.share` in `.gitignore`; the folder not in
    `Dockerfile.dockerignore`'s allowlist; `managed-settings.json` mentions `/host-share` in
    `environment` and `container-to-host` in `soft_deny`; `agent-bootstrap.md` and `README.md` name
    both folders and no longer say "No files are shared". `.gitignore` and `README.md` join the
    `//:agent_config` file group.
  - `portability_test` already covers `initialize.sh`.
- **Rationale**: the folders are created by a script that can be run without Docker; the mounts
  themselves need Docker, so they are checked as configuration here and for real on the host.

## R8. Cleaning up

- **Decision**: by hand. `tools/agent/prune.sh` is not changed: it removes containers and volumes,
  and the folder is a host directory that goes with the worktree, like `.devcontainer/.env`.
