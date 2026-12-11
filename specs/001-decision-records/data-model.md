# Data Model: Decision Records Without ADRs

No stored data. The "model" is the chain of references a reader follows.

| Entity | Identified by | Links to | Kept intact by |
|---|---|---|---|
| Line in a file | path + line | last commit that touched it (`git blame`) | `.git-blame-ignore-revs` skips bulk mechanical commits |
| Feature commit | commit ID (SHA-256) | the merge commit that brought it into `main` | merge-commit-only merges (no squash/rebase rewriting IDs) |
| Merge commit | subject `Merge pull request #N from <owner>/feature/NNN-<slug>` | pull request `#N`; spec directory `specs/NNN-<slug>/` | default merge title kept |
| Pull request | number | spec directory (`Spec:` line) | template + `AGENTS.md` rule; Renovate PRs exempt |
| Spec directory | `specs/NNN-<slug>/` | decision, rationale, alternatives (`research.md`) | immutable after merge (constitution) |
| Pointer comment | text `specs/NNN-<slug>[/file]` in code/config | spec directory or file in it | `//tools/repo:repo_spec_refs_test` fails if the target is missing |
| Current-state documents | `README.md`, `AGENTS.md`, `projects/*/README.md` | — | updated in the same PR as the change |

Rules:
- A reference matches `specs/[0-9]{3}-[a-z0-9-]+(/path)?`. Placeholders (`specs/NNN-<slug>/`,
  `specs/[###-feature-name]/`) never match and are not checked.
- The most recent change touching a line is the current decision for it. No "supersedes" links exist.
