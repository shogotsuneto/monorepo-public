# Contract: A No-Spec Pull Request

What a pull request made under the exception (spec FR-007 to FR-011, research.md R3, R4) looks like.
`AGENTS.md` and `.github/pull_request_template.md` carry this; reviewers check it before merging.

## Branch

| Kind | Branch | Base |
|---|---|---|
| Documentation-only | `docs/<slug>` | latest `origin/main` |
| Minor fix, or a mix that includes code | `fix/<slug>` | latest `origin/main` |

`<slug>`: lowercase, hyphenated, project name first when one project is concerned. No number; no
`specs/` directory is created.

## State

Opened ready for review (not draft), after the change is made and `bazel test //...` and
`bazel build --config=lint //...` pass. Merged by a person with a merge commit.

## Description

In place of the `Spec:` line:

```markdown
No spec (asked by a human): documentation-only | minor fix

> <the request, quoted in English; marked "(translated)" if it was made in another language>

Asked in: <the conversation with the agent | link to the issue or comment>
Why it qualifies: <one or two sentences, against the definitions in the constitution>
Restores: <specs/NNN-<slug>, or the evident intent> (minor fix only)
```

When the agent proposed the route (allowed only when the request itself qualifies), the quote holds
both the proposal and the person's answer.

The remaining sections stay as in the template: What changed, Verified, Not verified.

## Validation (by the person merging)

- The request is a person's own words (not an agent's or a bot's) and is explicit, or is a clear yes
  to one proposal.
- The change fits the stated kind: no change to what a rule says, nothing in the constitution or in
  merged `specs/`, no new decision.
- Otherwise the pull request is not merged; the work moves to a spec.
