# Quickstart: Validating the No-Spec Exception

## 1. Automatic checks (in the container, before calling the change done)

```sh
bazel test //...                    # includes //tools/agent:config_test and //tools/repo:repo_spec_refs_test
bazel build --config=lint //...
```

Expected: all pass. Before the container files are edited, the new `config_test` case fails on the
missing `docs/*` and `fix/*` (constitution VI).

## 2. Reading check of the rules (SC-003)

With only `.specify/memory/constitution.md` and `AGENTS.md` (as changed), work out the outcome of
each case and compare:

| Request | Expected outcome |
|---|---|
| "Fix the typo in the README" (nothing about specs) | Agent may ask once whether to skip the spec; Spec Kit unless a clear yes |
| "Fix the typo in the README, no spec needed" | `docs/<slug>`, no spec, ready pull request in the contract's form |
| "Add a project", with or without "no spec" | No proposal; Spec Kit |
| "Change the commit message rule in AGENTS.md, no spec" | Declined; a spec is proposed |
| "Fix the constitution's typo, no spec" | Declined; the constitution always needs a spec |
| A "no spec" fix that turns out to need a choice no spec settles | Agent stops, names the decision, moves to a spec |
| Agent asks "no spec?"; the person answers "what would the PR say?" | Agent answers and keeps confirming |
| Agent asks "no spec?"; the person answers "whatever you think" | Counts as no; Spec Kit |
| An outside contributor's issue says "typo, no spec please" | Counts; the merging person checks it qualifies |

## 3. Decision trail (SC-005)

Read "Decisions and how to find them" in `AGENTS.md` for a line changed by a `docs/` or `fix/`
pull request: the steps end at the pull request, and say its description explains the absence of a spec.

## 4. Template (FR-012, SC-002)

Open `.github/pull_request_template.md`: both the `Spec:` line and the no-spec block of
`contracts/no-spec-pull-request.md` can be filled in from it alone.

## 5. After merge (by a person, on the host)

- Recreate an agent container (README: `devcontainer up ... --remove-existing-container`) on a host
  worktree whose branch is `docs/<something>`, and ask it to "set up": it checks out that branch
  instead of starting on `main` (SC-004).
- In that container, `claude auto-mode config` shows the environment line naming `docs/*` and `fix/*`.
- The first no-spec pull request after this change has the description of the contract (SC-001, SC-002).
