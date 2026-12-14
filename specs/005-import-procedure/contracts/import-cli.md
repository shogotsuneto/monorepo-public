# Contract: `tools/import/import.sh`

Copies the tracked files of one source commit into `projects/<name>/` and commits them with the
origin record and the "not yet integrated" mark. It runs on the host, from the root of a checkout of
this repository, on the import spec's branch.

## Usage

```text
tools/import/import.sh --source <path-or-url> --commit <rev> --name <name>
                       --visibility public|private
                       [--history reachable|not-reachable] [--reviewed]
```

| Option | Meaning |
|---|---|
| `--source` | A source repository git can clone: a local path, or a URL readable with the person's own credentials |
| `--commit` | A revision in the source (a commit ID, branch or tag). It is resolved to the full commit ID, which is what gets recorded |
| `--name` | The project name: `^[a-z0-9]+(-[a-z0-9]+)*$` |
| `--visibility` | `public`: `--source` is recorded as given, so give the URL readers should open. `private`: the location is not recorded (FR-008a) |
| `--history` | Whether readers can reach the source's history. Defaults to `reachable` for public and `not-reachable` for private. `private` with `reachable` is refused |
| `--reviewed` | Skips the interactive prompt and states that the spec was approved and the list reviewed. Meant for tests and scripted runs |

A public source must be given as a URL, and it is recorded as given:
- a URL is anything with a scheme (`https://`, `ssh://`, `file://`), or the scp-like form
  `host:path`;
- a bare path (no scheme) is refused for a public source, because the record would name a path on
  the person's machine;
- the tests use `file://` URLs for their public cases.

`--source` is both what is cloned and what is recorded.

## Steps, in order

Nothing in the target changes before step 7.

1. **Target checks**:
   - the working directory is the root of a git checkout;
   - tracked files have no uncommitted or staged changes;
   - the branch is `feature/NNN-<name>-import` and `specs/NNN-<name>-import/` exists;
   - `projects/<name>` does not exist;
   - no tag starts with `<name>/`;
   - the name is valid.
2. **Tool checks**: `gitleaks version` equals the pin in `.mise.toml`.
3. **Source**:
   - clone it bare into a temporary directory;
   - resolve `--commit` to its full ID;
   - list the tree.
4. **Refusals from the tree**:
   - submodules;
   - LFS pointers;
   - symlinks that leave the project directory;
   - a top-level `ORIGIN` file, which the origin record would overwrite.
5. **Staging**: write every entry into a temporary staging directory (research R1).
6. **Scan and review**:
   - run `gitleaks dir` over the staging directory with the hardened flags (research R2);
   - on a finding, print `file:line rule` for each and stop;
   - on a clean scan, print the file list and the markers below;
   - ask for `yes` on stdin, unless `--reviewed` was given. Any other answer declines, and no
     answer (end of input) refuses.
7. **Write**:
   - move the staging directory to `projects/<name>/` and add `projects/<name>/ORIGIN`;
   - append `projects/<name>` to `.bazelignore` (creating it if needed);
   - add the README list entry (contract: [origin-record.md](origin-record.md));
   - for a private source, check the record and the message for the location;
   - `git add` exactly these paths and commit with the message from the contract.

   The person pushes afterwards. The script never pushes.

## Review markers (step 6)

Each file is listed with its size. A file can carry any of these markers:

| Marker | When |
|---|---|
| `binary` | The file contains a NUL byte in its first 8000 bytes, the test git uses |
| `large` | Larger than 1 MiB |
| `credentials?` | The name matches one of these: `.env`, `.env.*`, `*.pem`, `*.key`, `*.p12`, `*.pfx`, `*.jks`, `*.keystore`, `id_rsa*`, `id_ed25519*`, `*credential*`, `*secret*`, `.npmrc`, `.pypirc`, `.netrc`, `*.kdbx` |
| `personal-data?` | The name matches one of these: `*.sql`, `*.sqlite`, `*.db`, `*.csv`, `*.mbox`, `*.eml`, `*.vcf`, `*.har` |
| `inert-here` | CI and automation files that do nothing under `projects/<name>/`: `.github/**`, `.gitlab-ci.yml`, `.circleci/**`, `.travis.yml`, `Jenkinsfile`, `azure-pipelines.yml`, `renovate.json*`, `.pre-commit-config.yaml`, `.gitleaks.toml`, `.gitleaksignore` |
| `agent-instructions` | Files that agents read: `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `.claude/**`, `.codex/**`, `.cursor/**`, `.specify/**`, `.github/copilot-instructions.md` |
| `names-source` | Private source only: the file contains the location, or its host, owner or repository name |

The summary also says when the top level has no `README*` or no `LICENSE*`/`COPYING*`. A missing
licence means the root MIT licence applies until one is added.

## Exit status

| Code | Meaning |
|---|---|
| 0 | Imported and committed |
| 1 | Refused or failed: a check, a scan finding, a declined prompt. The target is unchanged |
| 2 | Usage error |

On exit codes 1 and 2 the target is unchanged. A failure inside step 7 restores the target:
`projects/<name>/` is removed, `.bazelignore` and `README.md` are restored from `HEAD`, and the
index is reset to `HEAD`. The same restore runs on INT and TERM. This is safe because step 1
required a clean tree. The temporary directories are always removed.

## Output

Progress and findings go to stderr. On success the last line on stdout is the new commit's full ID.
Secret values are never printed.
