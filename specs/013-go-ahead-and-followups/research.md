# Research: A go-ahead instead of an approval

## R1. What the go-ahead is

- **Decision**: one wait for permission in the workflow, before implementation. Its answer is
  permission to start and nothing else. Every decision stays open; redoing work is an accepted cost;
  the documents are a record.
- **Rationale** (the maintainer's, 2026-12-18): decisions that cannot be overturned make review
  expensive; approving documents feels like having to read all of them; implementing again loses
  little; what changed from the plan is recorded anyway. The spec must not work as a contract that
  protects the implementer.
- **Rejected**: asking the person to confirm a complete list in the conversation instead of the
  documents (the agent's first proposal): the same approval in another place.
- **Rejected**: dropping the wait altogether: a person should still be able to stop work before it
  is built, and a draft pull request is the place where the direction is visible.

## R2. The constitution

- **Decision**: amend "A human reviews the spec and the plan before implementation starts" to the
  go-ahead and its meaning; version 2.2.0 → 2.3.0 (MINOR: a rule of the workflow section is
  materially changed; no principle is removed or redefined).
- **Rationale**: left as it was, "reviews" reads again as "must read"; the maintainer chose to amend.
- Not touched: "Roles of People and Agents" (manual work left to a person is a confirmed decision;
  a human merges) and Governance (the pull request review confirms a change follows the principles).

## R3. What still waits, what becomes a record

| Moment | Before | After |
|---|---|---|
| Picture before the spec | waits; "confirms it" | waits; "go on" is not agreement |
| After `/speckit-specify` | list the defaults, wait | no wait; the defaults are the spec's Assumptions |
| `/speckit-clarify` | questions | unchanged: real questions, the four viewpoints |
| After the plan (draft pull request) | list decisions; approval confirms them | a short message and the go-ahead; decisions are in the description as a record |
| Marking ready | list again, do not wait | unchanged in the pull request; no list in the conversation is required |

- The section "Confirming with the person" is renamed "Talking with the person": the old name says
  what is being removed. `.devcontainer/agent-bootstrap.md` refers to it by name and follows.
- Kept: "Silence is not a go-ahead" (was "Silence is not a yes"); never ask for a secret.

## R4. Checks

- **Decision**: no new test. The rules are prose; a check for the absence of a few words would pass
  on any rewording and protect nothing. `//tools/repo:repo_spec_refs_test` covers the new pointer to
  this spec. [quickstart.md](quickstart.md) lists what to read.
- SC-005 is checked by doing: this change's own draft pull request asks only for the go-ahead.

## R5. Follow-up issues

- **Decision**: the rule lives in `AGENTS.md` and a comment in the pull request template; `tasks.md`
  names the follow-up in a plain line without a checkbox.
- **Rejected**: a project override of the tasks template. An override replaces the bundled template
  entirely, so it needs a copy kept in step and a test (as the spec template has, 010 R4/R5); too much
  for one line that `AGENTS.md`, which every agent reads, already carries. The spec's FR-011 was
  narrowed to the pull request template accordingly.
- No label, no issue template: one kind of issue, a handful a year.
- Worked example: issue #21 (spec 012's T030). Spec 009's and 012's boxes stay as they are.
