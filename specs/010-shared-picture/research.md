# Research: Share a Plain Picture and Confirm Implicit Decisions

## R1. Where the steps live

**Decision**: a new subsection of `AGENTS.md`, "Confirming with the person", with short pointers from the
numbered workflow steps.

**Rationale**: every coding agent used here reads `AGENTS.md`, it is not overwritten by a Spec Kit upgrade,
and procedure belongs there (constitution, Governance). One subsection keeps the four moments together.

**Alternatives considered**: editing the files under `.claude/skills/` (overwritten on upgrade); a preset
or extension of our own (the constitution allows only bundled ones); spreading the text over the numbered
steps (they would become long, and the shared rules, such as "silence is not a yes", would be repeated).

## R2. How the rule relates to the bundled limits

**Decision**: `AGENTS.md` says in so many words that the fixed viewpoints are asked on top of
`/speckit-clarify`'s limit of five, and that this rule wins over the skill's text. Questions the limit
leaves out go into the summary after plan, with the default used.

**Rationale**: the skill says "never exceed 5"; without an explicit order of precedence an agent would
follow the more specific text it has just loaded.

**Alternatives considered**: removing the limit (more questions of low value); running clarify twice (the
choice of questions would still be by impact, so the viewpoints could still fall out).

## R3. Where the principle goes in the constitution

**Decision**: a bullet under "Roles of People and Agents", with its reason added to that section's
rationale. Version 2.2.0.

**Rationale**: it says what people and agents each do, which is that section's subject. A section
materially expanded is MINOR.

**Alternatives considered**: a seventh core principle (heavier than needed; the core principles are about
the code and the repository); "Development Workflow" (about the order of steps).

## R4. How the template gets its section

**Decision**: `.specify/templates/overrides/spec-template.md`, a copy of the bundled template with
"## Who Does What *(mandatory)*" before "## User Scenarios & Testing".

**Rationale**: `resolve-template.sh`, which `/speckit-specify` runs, looks in `overrides/` first. The file
is not in Spec Kit's manifest (`.specify/integrations/speckit.manifest.json`), so it is ours. The section
comes first because it is the part the person confirmed.

**Alternatives considered**: editing `.specify/templates/spec-template.md` (in the manifest: an upgrade
stops on it or overwrites it); a preset with the `prepend` or `append` strategy (would avoid the copy, but
the constitution does not allow a preset of our own); only a rule in `AGENTS.md` (nothing in the new file
would show that the section is missing).

## R5. Keeping the copy in step

**Decision**: `//tools/repo:spec_template_test` removes the "Who Does What" section (its heading up to the
next `## ` heading) from the override and requires the rest to equal the bundled template byte for byte.
It fails if the section is missing or appears twice. Its message says how to fix it.

**Rationale**: an override always replaces the whole template, so changes from an upgrade would be hidden
silently. A version bump in `.mise.toml` alone does not change the bundled template; the test fails only
when someone runs the upgrade, which is when the copy needs attention.

**Alternatives considered**: generating the override from the bundled template (a generated file would be
committed, against constitution V); a checksum of the bundled template (says that it changed, not whether
the override was updated).

## R6. Where changes from the plan are written

**Decision**: a section "Changed from the plan" in the pull request template: what the plan said, what was
done instead, and why; "None" when there is nothing. When a change is made after the pull request is
ready, the agent updates the section and leaves a comment, because editing a description notifies nobody.

**Rationale**: a fixed place is harder to forget than a rule alone, and "None" shows it was considered.
Changes without a spec have no plan and leave the section out.

**Alternatives considered**: only a comment (hard to find later among other comments).

## R7. The agent container's instructions

**Decision**: "When asked for a new feature" starts with the picture, before moving to `origin/main`. The
existing "without asking" stays, and applies to the branch only.

**Rationale**: as written, the section goes to the branch at once, which would contradict `AGENTS.md`.

**Alternatives considered**: leaving it and relying on `AGENTS.md` (two documents that disagree; the
constitution says to ask a human then).
