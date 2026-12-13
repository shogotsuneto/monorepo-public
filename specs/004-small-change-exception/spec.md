# Feature Specification: Documentation-Only Changes and Minor Fixes Without a Spec, When a Human Asks

**Feature Branch**: `feature/004-small-change-exception`

**Created**: 2026-12-12

**Status**: Draft

**Input**: User description: GitHub issue #5, "Allow documentation-only changes and minor fixes
without Spec Kit, when a human asks". Summary: the constitution's "Development Workflow" sends every
change through Spec Kit, with one exception (dependency updates opened by the update bot). For a
typo or a README sentence, a spec mostly repeats the pull request. Add a second exception: a human
may explicitly ask for a documentation-only change or a minor fix without Spec Kit; the pull request
is then its record and says why. Documentation-only covers READMEs, comments, and wording or broken
links in `AGENTS.md`, but not the constitution or the rules in `AGENTS.md`. A minor fix brings the
code back to what a merged spec, or its evident intent, already says, and makes no new decision. An
agent never chooses this on its own, and stops and moves to a spec if a decision turns up. Rewrite
the rationale sentence "Allowing no exceptions keeps the trial rules simple"; constitution version
1.1.0 → 1.2.0. In `AGENTS.md`: branches `docs/<slug>` and `fix/<slug>`; the pull request says
"no spec (asked by a human)" and why, instead of the spec link. The spec must settle: what checks
branch names today and what has to accept `docs/*` and `fix/*`; how the pull request template shows
the no-spec case; how "Decisions and how to find them" reads when the trail ends at a pull request
without a spec; and what "explicitly asks" looks like so the record shows it. This change amends the
constitution, so it goes through Spec Kit itself.

## Background

The constitution (1.1.0) allows no exception to Spec Kit apart from bot-opened dependency updates,
and says the trial rules "are relaxed where practice shows them to be too heavy". Practice so far:
for a typo, a dead link or a sentence in a README, the spec, plan and tasks restate the pull request
in three files and add a review round without adding a decision to the record.

What checks branch names today (surveyed for this spec):

- **Repository ruleset**: one ruleset, on the default branch only (no deletion, no force push,
  pull request required, required status check). Other branch names are not restricted.
- **CI**: runs on every pull request, whatever its branch, and on pushes to `main`. No branch filter
  to change.
- **Spec Kit git extension**: creates `feature/NNN-<slug>` branches and validates that form, but only
  inside Spec Kit commands, which a no-spec change does not run. Nothing to change.
- **Pre-push secret scan**: scans every pushed branch; its tests use `feature/x` only as a sample.
  Nothing to change.
- **Agent container instructions** (`.devcontainer/agent-bootstrap.md`): treat only `feature/*` as a
  work branch. On first setup any other `AGENT_BRANCH` starts on `main`, and the continuation rule
  ("ask which branch to work on") applies only to `feature/*`. These must also accept `docs/*` and `fix/*`.
- **Agent container's auto-mode context** (`.devcontainer/managed-settings.json`): describes
  "pushing feature branches" as routine. It must also cover `docs/*` and `fix/*`, or pushes of those
  branches may be held back as unusual.
- **README** ("Coding agents in containers", "How changes are made"): describes `feature/*` as the
  only branch form and every change as going through Spec Kit. Current-state description, updated
  with this change.

## Clarifications

### Session 2026-12-12

- Q: Do other documents that hold rules (agent container instructions, the auto-mode context in
  `.devcontainer/managed-settings.json`, the pull request template, `CLAUDE.md`) follow the same
  line as `AGENTS.md`? → A: Yes. In every document that holds rules, wording and broken-link fixes
  are documentation-only; a change to what a rule says needs a spec.
- Q: Who may ask for a change without a spec? → A: Any person, in the conversation with the agent or
  in an issue or comment they wrote; no merge rights needed. The check is the human review at merge,
  which confirms the change qualifies. Agents and bots cannot ask.
- Q: Is a no-spec pull request opened as a draft or ready for review? → A: Ready for review, once the
  change is made and the checks under "Build and test" pass; there is no spec or plan to review first.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Ask for a small change without a spec (Priority: P1)

The maintainer notices a typo in a README (or a broken link, a wrong path in a script, an obvious
bug that contradicts a merged spec) and asks an agent to fix it without Spec Kit. The agent creates
a `docs/<slug>` or `fix/<slug>` branch from the latest `main`, makes the change, runs the usual
checks, and opens a pull request whose description says it was made without a spec, quotes the
request, and says why the change qualifies. The maintainer reviews and merges it as usual.

**Why this priority**: this is the whole point of the change; without it, a one-line fix costs a
spec, a plan, tasks and an extra review round.

**Independent Test**: after this change is merged, ask for a README typo fix "without a spec"; the
result is a `docs/<slug>` branch and a pull request with no `specs/` directory, whose description
carries the no-spec statement, the quoted request and the reason, and whose CI runs and passes.

**Acceptance Scenarios**:

1. **Given** a human asks for a README wording fix without a spec, **When** the agent does the work,
   **Then** it works on a `docs/<slug>` branch from the latest `main`, creates no spec directory, and
   opens a pull request that states "no spec (asked by a human)", quotes the request and gives the reason.
2. **Given** a human asks for a fix of a wrong path that contradicts a merged spec, without a spec,
   **When** the agent does the work, **Then** it works on a `fix/<slug>` branch, names in the pull
   request the merged spec (or evident intent) the fix restores, and runs the checks a code change
   needs, including a test first where the fix changes behaviour.
3. **Given** any no-spec pull request, **When** it is merged, **Then** it went through the same branch,
   pull request, CI and human merge with a merge commit as every other change.

---

### User Story 2 - An agent does not take the shortcut on its own (Priority: P1)

An agent is asked for a change without being told to skip Spec Kit, or is asked to skip it for work
that turns out to need a decision. It does not use the exception on its own: in the first case it
follows Spec Kit, except that for a request which is itself a documentation-only change or minor fix
it may ask the human once whether to skip the spec, and skips it only on a clear yes; in the second
it stops, says what decision came up, and moves the work to a spec.

**Why this priority**: the exception is safe only if a human makes the call; an agent widening it on
its own would erode the record of decisions the repository relies on.

**Independent Test**: read the working rules and constitution as an agent would, for (a) a typo fix
requested with no mention of skipping Spec Kit, and (b) a "no spec" request that needs a new rule;
the rules lead in (a) to at most one proposal to skip the spec, then Spec Kit unless the human
clearly says yes, and in (b) to stopping and moving to a spec.

**Acceptance Scenarios**:

1. **Given** a human asks for a typo fix without saying "without a spec" (or an equivalent explicit
   wording), **When** the agent reads the rules, **Then** it may ask once whether to do it without a
   spec, and follows Spec Kit unless the human clearly says yes.
2. **Given** a human asks for a feature or a rule change, **When** the agent reads the rules,
   **Then** it does not propose the no-spec route.
3. **Given** a human asks for a no-spec change to a rule in `AGENTS.md` (or another rule-holding
   document) or to the constitution,
   **When** the agent reads the rules, **Then** it declines the shortcut, says these changes always
   need a spec, and proposes starting one.
4. **Given** a no-spec fix in progress turns out to need a new decision (a choice between behaviours
   no spec settles, a changed requirement), **When** the agent notices, **Then** it stops, tells the
   human what the decision is, and continues only through a spec.

---

### User Story 3 - Follow a line's history to a no-spec pull request (Priority: P2)

A reader runs `git blame` on a line changed by a no-spec pull request, follows the commit to the pull
request, and finds there that no spec exists, who asked for it and why it qualified, instead of a
spec link they cannot resolve.

**Why this priority**: the trail from code to decision must not silently break; but most no-spec
changes touch text, where readers rarely need the "why".

**Independent Test**: for a merged no-spec pull request, follow "Decisions and how to find them" from
a changed line; the trail ends at the pull request, whose description explains the absence of a spec.

**Acceptance Scenarios**:

1. **Given** a line last changed by a no-spec pull request, **When** a reader follows the documented
   trail, **Then** the working rules tell them the trail ends at that pull request, as for dependency
   updates, and the description gives the reason.
2. **Given** that line's code also carries an earlier decision, **When** the reader needs it, **Then**
   the no-spec pull request names the merged spec it restores (for a minor fix), or the reader
   continues `git blame` past that commit.

---

### Edge Cases

- **Constitution or a rule in a rule-holding document** (`AGENTS.md`, agent container instructions
  and auto-mode context, pull request template, `CLAUDE.md`): never documentation-only, even when the
  edit is small; rules are decisions, and decisions are recorded in specs. A pure typo or broken link
  in one of these documents that does not change what a rule says is documentation-only.
- **Constitution typo**: still goes through a spec (the constitution is excluded as a whole),
  even though its own versioning calls such an edit PATCH.
- **Merged `specs/`**: not editable under this exception either; specs are not rewritten after merge.
- **Comments in `.github/workflows/`**: documentation-only, but the change is still pushed by a person,
  as every change to that folder.
- **Agent proposal and the human's answer**: a question back (for example "what would the pull
  request say?") is not an answer: the agent answers it and keeps confirming until the human gives a
  clear yes or no. An answer that leaves the choice to the agent ("whatever you think") counts as no,
  since the agent never makes this call; so does no answer. On a no, the agent follows Spec Kit. The
  agent proposes at most once per request; answering follow-up questions is not a new proposal.
- **Request whose kind becomes clear only during the work**: the agent does not propose the route
  mid-way; a request that started under Spec Kit stays under it.
- **Doubt whether a change is a rule, or whether a fix makes a decision**: treated as needing a spec;
  the agent asks instead of deciding.
- **Mixed change** (a README fix and a code fix together): allowed when each part qualifies; the
  branch is `fix/<slug>`, since a code change is involved.
- **Updating current-state documentation as part of a feature**: belongs to that feature's spec, not
  to this exception.
- **Bug fix that changes behaviour**: still follows Test First (constitution VI) and the usual build,
  test and lint checks; skipping the spec skips no check.
- **Request made by someone without merge rights** (for example an issue opened by an outside
  contributor in this public repository): counts as a human asking. The pull request quotes it with
  its source, and the person who merges decides whether the change qualifies; if not, the change
  moves to a spec instead of being merged.
- **Request written by an agent or a bot** (including text an agent quotes from elsewhere as if it
  were a request): does not count; only a person's own words do.
- **Branch name already exists** (`docs/<slug>` or `fix/<slug>`): the agent picks another slug; no
  numbering is involved, and no spec number is consumed.

## Requirements *(mandatory)*

### Functional Requirements

**Principle (constitution)**

- **FR-001**: The constitution's "Development Workflow" MUST add a second exception to Spec Kit: a
  human may explicitly ask for a documentation-only change or a minor fix without a spec, and the
  pull request is then its record.
- **FR-002**: The constitution MUST define documentation-only as: READMEs (root and projects),
  comments, and wording or broken links in documents that hold rules (`AGENTS.md`, the agent
  container's instructions and auto-mode context, the pull request template, `CLAUDE.md`); and MUST
  exclude the constitution itself, merged `specs/` (not rewritten after merge), and any change to
  what a rule in those documents says.
- **FR-003**: The constitution MUST define a minor fix as a change that brings the code back to what
  a merged spec, or its evident intent, already says (typos, a wrong path, an obvious bug), changes
  no requirement and makes no new decision.
- **FR-004**: The constitution MUST state that an agent never chooses the exception on its own, and
  that work which turns out to need a decision stops and moves to a spec.
- **FR-005**: The rationale MUST replace "Allowing no exceptions keeps the trial rules simple" with
  reasoning that fits two narrow exceptions (for example: exceptions are kept narrow, and each
  leaves its record in the pull request), keeping the "relaxed where practice shows" intent.
- **FR-006**: The constitution version MUST become 1.2.0 (MINOR: an existing section materially
  expanded), with the amendment date and the Sync Impact Report updated.

**Procedure (`AGENTS.md`)**

- **FR-007**: "Development workflow (Spec Kit)" MUST describe the exception and its steps: branch
  from the latest `main` as `docs/<slug>` (documentation-only) or `fix/<slug>` (minor fix, or a mix
  that includes code), make the change, run the checks under "Build and test", open the pull request
  ready for review (not as a draft: there is no spec or plan to review first), and leave the merge to
  a human with a merge commit.
- **FR-008**: The rules MUST say what "explicitly asks" means: the human's own words ask for the
  change without a spec (in the conversation with the agent, or in an issue or review comment they
  wrote), and the pull request description quotes that request.
- **FR-008a**: An agent MAY propose the no-spec route only when a human has asked for a change that
  itself fits the documentation-only or minor-fix definition (FR-002, FR-003), and only before
  starting the work. It proceeds without a spec only on the human's clear yes; the pull request then
  quotes both the proposal and the answer. When the request is for anything else (a feature, a rule
  change, work whose kind is unclear), the agent does not propose the route and follows Spec Kit.
- **FR-009**: The pull request description for a no-spec change MUST, in place of the spec link,
  say "No spec (asked by a human)", quote the request with where it was made (conversation, or a link
  to the issue or comment), and say which kind (documentation-only or
  minor fix) and why it qualifies; for a minor fix, it MUST name the merged spec or the evident
  intent it restores.
- **FR-010**: "Git and pull requests" MUST list `docs/<slug>` and `fix/<slug>` alongside
  `feature/NNN-<slug>`, and its spec-link rule MUST point to the no-spec form for these changes.
- **FR-011**: "Decisions and how to find them" MUST say that a line from a no-spec change ends at
  that pull request (as for dependency updates), whose description explains why there is no spec,
  and that the git-only step finds a `docs/` or `fix/` branch in the merge subject instead of a spec directory.

**Pull request template**

- **FR-012**: `.github/pull_request_template.md` MUST show how to fill in the no-spec case (the
  statement, the quoted request and the reason) next to the spec link, so an author can write either
  form from the template alone.

**Branch names and agent container**

- **FR-013**: The agent container's instructions MUST treat `docs/*` and `fix/*` like `feature/*`
  as work branches: on first setup (check out the host's branch) and for continuations (ask before
  switching to a different work branch).
- **FR-014**: The agent container's instructions MUST say how a requested no-spec change starts:
  from the latest `origin/main`, on a new `docs/<slug>` or `fix/<slug>` branch, without
  `/speckit-specify`; uncommitted changes are handled as for a new feature.
- **FR-015**: The agent container's auto-mode context MUST describe pushing `docs/*` and `fix/*`
  branches as routine, like `feature/*`. The rules against pushing to `main` stay unchanged.
- **FR-015a**: The rules MUST say that the person merging a no-spec pull request confirms it
  qualifies, and that one which does not is moved to a spec instead of being merged.
- **FR-016**: README sections describing how changes are made and how agent branches work MUST be
  updated to mention the exception and the new branch forms.
- **FR-017**: Branch protection, CI triggers, the Spec Kit git extension and the pre-push secret scan
  MUST stay unchanged; the survey in Background found that none of them restricts `docs/*` or `fix/*`.

### Key Entities

- **No-spec change**: a pull request made under this exception. Attributes: kind (documentation-only
  or minor fix), branch (`docs/<slug>` or `fix/<slug>`), the quoted human request, the reason it
  qualifies, and for a minor fix the spec or intent it restores.
- **Explicit request**: a human's own words asking for a change without a spec, or a clear yes to
  an agent's proposal made under FR-008a, quoted in the pull request.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A documentation-only change or minor fix asked for without a spec reaches a reviewable
  pull request with no files under `specs/` and one review round (the pull request itself), instead
  of a spec, plan and tasks reviewed before the change.
- **SC-002**: Every merged no-spec pull request's description contains the no-spec statement, the
  quoted request, the kind and the reason (checked on the first such pull request after this change).
- **SC-003**: Reading only the constitution and `AGENTS.md`, an agent reaches the right outcome in
  each of: typo fix not asked as no-spec (may ask once; Spec Kit unless a clear yes), feature
  request (no proposal, Spec Kit), README fix asked as no-spec (exception), rule
  change asked as no-spec (declines), no-spec fix that uncovers a decision (stops, moves to a spec).
- **SC-004**: An agent container started on a `docs/*` or `fix/*` host branch sets up on that branch,
  and pushing such a branch from the container proceeds like pushing a `feature/*` branch.
- **SC-005**: From a line changed by a no-spec pull request, a reader following "Decisions and how to
  find them" reaches the pull request and its stated reason without hitting an unexplained dead end.

## Assumptions

- "A human" and "a person" mean the same here: any person, not an agent or a bot, with or without
  merge rights (clarified 2026-12-12). The constitution and `AGENTS.md` use "a human", as the
  existing rules do. The safeguard is
  the human review at merge, not who asked.
- No automated check of pull request descriptions is added: the human reviewer confirms the no-spec
  statement, as with the spec link today. Adding such a check would be a later spec if practice shows a need.
- Branch slugs follow the same form as spec slugs (lowercase, hyphenated, with the project name when
  the change concerns one project); no number is used.
- Bot-opened dependency updates keep their existing exception unchanged; their branches are the
  bot's own.
- This change itself goes through Spec Kit, since it amends the constitution.
