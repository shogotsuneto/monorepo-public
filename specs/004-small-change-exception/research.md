# Research: Documentation-Only Changes and Minor Fixes Without a Spec, When a Human Asks

## R1. Where the exception lives in the constitution, and its wording

- **Decision**: In "Development Workflow", change the opening to say small changes go through Spec
  Kit unless a person asks otherwise under the exception below, and add a bullet after the
  dependency-update exception:
  - a person may explicitly ask for a documentation-only change or a minor fix without a spec; the
    pull request is its record, and its description says so and why;
  - documentation-only: READMEs, comments, and wording or broken links in documents that hold rules
    (`AGENTS.md`, the agent container's instructions and auto-mode context, the pull request
    template, `CLAUDE.md`). Not the constitution, not merged `specs/`, and not any change to what a
    rule says;
  - minor fix: brings the code back to what a merged spec or its evident intent already says; it
    changes no requirement and makes no new decision;
  - an agent never takes the route on its own; work that needs a decision stops and moves to a spec;
    the person merging confirms the change qualifies.

  Rationale: replace "Allowing no exceptions keeps the trial rules simple; they are relaxed where
  practice shows them to be too heavy" with: "The exceptions are kept few and narrow, and each still
  leaves its record in a pull request a person reviews; the trial rules are relaxed where practice
  shows them to be too heavy, as it did for small documentation changes and fixes, where a spec only
  repeated the pull request." Version 1.2.0; Last Amended set to the date of the change; the Sync Impact Report notes
  the version, the added exception, and `AGENTS.md`, the template and the container files as follow-ups.
- **Rationale**: the principle (who decides, what qualifies, what is never covered) is a decision
  and belongs in the constitution; commands and branch names stay in `AGENTS.md` (constitution
  Governance: division of roles). Naming merged `specs/` follows "specs are not rewritten".
- **Alternatives considered**:
  - *Exception in `AGENTS.md` only*: contradicts the constitution's "every change goes through Spec
    Kit"; Governance says to ask rather than let them disagree.
  - *A size limit* (lines or files) instead of "makes no new decision": easy to check but wrong in
    both directions: a one-line change can redefine a rule; a long README fix decides nothing.
  - *Letting agents decide when a change is small*: rejected by the issue; the call stays with a person.

## R2. Where the procedure is written

- **Decision**: `AGENTS.md` "Development workflow (Spec Kit)" gets a subsection "Changes without a
  spec (when a human asks)" with the steps and the proposal rule; "Git and pull requests" names the
  branch forms and points to that subsection for the description. `.devcontainer/agent-bootstrap.md`
  holds only what is container-specific: which branches are work branches, and where a no-spec
  branch starts.
- **Rationale**: one place for each rule. Both agents read `AGENTS.md`; the bootstrap is
  container-only, as it is for `feature/*` today.
- **Alternatives considered**: *repeating the full procedure in the bootstrap*: two copies drift.

## R3. Branch names and what checks them

- **Decision**: `docs/<slug>` for documentation-only, `fix/<slug>` for a minor fix and for a mix
  that includes code. Slugs as for specs (lowercase, hyphenated, project name first when one project
  is concerned); no number. No ruleset, CI, Spec Kit or pre-push change (spec Background).
- **Rationale**: the prefix tells a reader of the merge commit that no spec exists, without opening
  the pull request. Nothing restricts other branch names today, so nothing has to be loosened.
- **Alternatives considered**:
  - *A ruleset allowing only `feature/*`, `docs/*`, `fix/*`*: not needed to make this work, needs
    repository administration (not available to the agent's token), and would also have to allow
    the update bot's branches. Can be its own spec if stray names appear.
  - *`chore/`, `typo/` or a single `nospec/` prefix*: `docs/` and `fix/` are the issue's choice and
    say what kind of change it is.

## R4. The pull request description, and the template

- **Decision**: the existing template keeps its `Spec:` line; its comment shows the no-spec block
  to use instead (contract: `contracts/no-spec-pull-request.md`). The request is quoted in English
  (translated and marked so when it was made in another language), with where it was made: "in the
  conversation with the agent", or a link to the issue or comment. A request from an agent's own
  proposal is quoted with the proposal. Private details in the request are left out of the quote.
- **Rationale**: one template means authors see both forms side by side, and the web UI and
  `gh pr create` pick it up without choosing. Constitution IV requires English and no private
  content in what is pushed, and a conversation is not public, so the quote is the record.
- **Alternatives considered**:
  - *A second template file* (`.github/PULL_REQUEST_TEMPLATE/no-spec.md`): GitHub's web UI offers it
    only through a URL parameter, and two files drift.
  - *Linking the conversation*: agent conversations are not public and cannot be linked.

## R5. The decision trail for a no-spec change

- **Decision**: in "Decisions and how to find them", step 2's git-only route says the merge subject
  names the branch (`feature/NNN-<slug>`, or `docs/<slug>` / `fix/<slug>` for a no-spec change);
  step 3 applies to `feature/` branches; and the closing note becomes: a line from a dependency
  update or a no-spec change ends at that pull request, whose description says why there is no
  spec. For a minor fix, the description names the spec it restores, so a reader can continue there.
- **Rationale**: the trail works as today; it only needs to say where it ends.
- **Alternatives considered**: *pointer comments in the code for no-spec changes*: there is no spec
  to point to, and comments meant for the "why" would repeat the pull request.

## R6. Agent container changes

- **Decision**:
  - `agent-bootstrap.md`: "work branch" means `feature/*`, `docs/*` or `fix/*`. First-time setup and
    "Continuing work" use that term where they say `feature/` today. A new section, "When asked for a
    change without a spec", says: check `AGENTS.md` (qualifies, explicit request or the one allowed
    proposal); handle uncommitted changes and fetch as for a new feature; `git switch -c docs/<slug>
    origin/main` (or `fix/`); push with `git push -u origin HEAD` when there is a commit; open the
    pull request ready for review. The "AGENT_BRANCH prepared by the human" rule applies to
    `feature/NNN-<slug>` only; a prepared `docs/*` or `fix/*` branch is simply checked out at setup.
  - `managed-settings.json` `autoMode.environment`: "Pushing work branches (`feature/*`, `docs/*`,
    `fix/*`) and opening or updating pull requests in this repository is routine". `soft_deny` unchanged.
- **Rationale**: these are the only places that treat `feature/` specially (spec Background).
  Without them, a host worktree on `docs/x` would set up on `main`, and the auto-mode classifier has
  no context saying such pushes are expected.
- **Alternatives considered**: *leaving the bootstrap as is and naming branches by hand each time*:
  defeats the reuse-worktrees flow in README.

## R7. Tests

- **Decision**: in `//tools/agent:config_test`, add a case: the auto-mode environment names
  `docs/*` and `fix/*` (with `feature/*`) as routine pushes; and `agent-bootstrap.md` names all
  three prefixes as work branches. Add `.devcontainer/agent-bootstrap.md` to `//:agent_config`.
  Write the case first and see it fail.
- **Rationale**: these two files are configuration a later edit could silently narrow again;
  `config_test` already guards the rest of the container's configuration the same way.
- **Alternatives considered**:
  - *Testing `AGENTS.md` and the constitution for phrases*: they are prose read by people and agents;
    phrase checks would freeze wording without checking meaning. Checked by reading (quickstart.md).
  - *No test*: constitution VI asks for one where behaviour changes; the container's branch handling is behaviour.

## R8. README

- **Decision**: "Coding agents in containers": the `AGENT_BRANCH` paragraph says work branch
  (`feature/*`, `docs/*`, `fix/*`); the worktree-reuse steps mention that a no-spec change arrives on
  `docs/<slug>` or `fix/<slug>`. "How changes are made" and "Where decisions are recorded" mention
  the exception and that its trail ends at the pull request.
- **Rationale**: `AGENTS.md` "Current state": README describes how things are now and changes in
  the same pull request.

## R9. Rejected additions

- *An automated check of no-spec pull request descriptions* (CI reading the body): needs a workflow
  change (pushed by a person) and pull request metadata in CI; the merging person reviews the
  description anyway. A later spec if practice shows a need (spec Assumptions).
- *Recording no-spec changes in a list or log*: the merge commits on `main` with `docs/` and `fix/`
  branches already list them (`git log --merges -E --grep='from [^ ]*/(docs|fix)/' origin/main`).
