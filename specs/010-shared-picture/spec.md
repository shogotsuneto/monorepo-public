# Feature Specification: Share a Plain Picture and Confirm Implicit Decisions Around Spec Kit Steps

**Feature Branch**: `feature/010-shared-picture`

**Created**: 2026-12-17

**Status**: Draft

**Input**: User description: GitHub issue #12, "Share a plain picture and confirm implicit decisions
around Spec Kit steps", with its comment. Summary: Spec Kit documents are formal enough that points
not explicitly confirmed with the maintainer do not stay in mind. Share a short plain picture in the
conversation before the spec; always ask four fixed viewpoints in clarify; have inputs a person would
write drafted by a tool or an agent; list the decisions made without asking. The direction (a picture
before the spec, what each step shows, where the rules go) was confirmed in the conversation with the
agent on 2026-12-17; see Clarifications.

## Background

Spec 007 (`specs/007-import-replacement/`) assumed that a person writes the import rule file by hand.
No question covered who does that work, and the maintainer noticed only after implementation. Spec 008
then added the drafting that was missing.

Two limits in the bundled Spec Kit skills make this easy to repeat:

- `/speckit-specify` keeps at most 3 open questions and fills every other gap with a default, recorded
  only under Assumptions.
- `/speckit-clarify` asks at most 5 questions, chosen by impact and uncertainty, and drops the rest
  without saying so.

Who operates a step, and how much of it is manual, rarely ranks high enough to be asked.

## Who Does What

| Step | Who | By hand or automatic |
|---|---|---|
| Draft the picture, the list of defaults and the summaries | Agent, in the conversation | Automatic |
| Confirm, correct or skip the picture | Person working with the agent | By hand: a short reply |
| Confirm or correct the defaults after specify | Person | By hand: a short reply |
| Ask the fixed viewpoints in clarify | Agent | Automatic |
| Answer them | Person | By hand: pick an option or a short reply |
| Check the summary after plan | Person | By hand: part of the draft pull request review they already do |
| Write decisions that differ from the plan in the pull request | Agent | Automatic |
| Check them | Person | By hand: part of the merge review they already do |
| Fill in this section in each new spec | Agent | Automatic; the person corrects it |

**Worked example**, replaying spec 007. Input: "let the import replace strings". The picture says
"Rule file: written by a person, by hand". The maintainer answers "draft it automatically". The spec
is then written with a drafted rule file, instead of a second spec after implementation.

**Secrets and private strings**: none are needed. The picture stays in the conversation, but the spec
that records what was confirmed is public, so private details are left out of it.

## Clarifications

### Session 2026-12-17 (in the conversation; translated)

- Q: What happens to the 5-question limit of clarify? → A: It stays. The four fixed viewpoints are
  asked outside it, whenever they apply.
- Q: Where does the agent wait for an answer? → A: Before the spec (the picture) and after specify
  (the defaults). After plan, the summary is checked together with the existing draft pull request
  review, without a separate stop.
- Q: Does the spec template get a section for who does what? → A: Yes.
- Q: Where do the rules go? → A: The steps in `AGENTS.md`, the principle about human work in the
  constitution, the section in a project override of the spec template. No self-made preset and no
  edits to the generated skill files.
- Q: After implementation, does the agent wait for an answer before marking the pull request ready?
  → A: No. But decisions made during implementation that differ from the plan are also written in the
  pull request, in its description or a comment.
- Q: Are the defaults listed under Assumptions right? → A: Yes, all of them as listed.
- Fixed viewpoints: who operates each step, how much is manual, and what is generated or typed were
  confirmed above. Where secrets pass does not apply: this change handles none.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See and correct the picture before the spec (Priority: P1)

A person asks for a change that needs a spec. Before writing anything, the agent shows a short, plain
picture of the change in the conversation, in the person's language: who does each step, by hand or
automatically, a worked example of what goes in and comes out, and what the person sees. The person
confirms it, discusses it, or chooses to go straight to the spec.

**Why this priority**: a wrong assumption is cheapest to fix here, before any document repeats it.

**Independent Test**: ask an agent for a new feature; before any branch or spec exists, a picture with
those points appears, and the agent waits.

**Acceptance Scenarios**:

1. **Given** a request for a new feature, **When** the agent starts, **Then** it shows the picture in
   the conversation, in the person's language, and waits; no branch, spec directory or file exists yet.
2. **Given** the picture, **When** the person corrects a point, **Then** the spec is written from the
   corrected version, and records what was confirmed.
3. **Given** the picture or the request itself, **When** the person says to go straight to the spec,
   **Then** the agent does so without asking again.

---

### User Story 2 - Confirm what the agent decided without asking (Priority: P1)

After specify, after plan, and when the pull request is marked ready, the agent lists in plain words
what it decided without asking. The person sees the choices without reading the formal documents.

**Why this priority**: the picture cannot cover choices that come up only while writing; these are the
ones that went unnoticed in spec 007.

**Independent Test**: run specify and plan for a feature; each ends with a plain list in the
conversation, and each entry can be found in the spec or the plan's records.

**Acceptance Scenarios**:

1. **Given** a finished spec, **When** the agent reports it, **Then** it lists every default it chose
   instead of asking, and waits for the person before going on to clarify or plan.
2. **Given** the person corrects a default, **When** the agent continues, **Then** the spec is changed
   first.
3. **Given** a finished plan, **When** the agent asks for the draft pull request review, **Then** the
   same message has the plain summary of decisions made without asking.
4. **Given** a finished implementation, **When** the agent marks the pull request ready, **Then** it
   gives the summary again, including decisions made during implementation, without waiting for an answer.
5. **Given** a decision made during implementation that differs from the plan, **When** the pull request
   is marked ready, **Then** the pull request itself says what changed from the plan and why.

---

### User Story 3 - Clarify always covers who works, and how (Priority: P2)

In clarify, the agent always settles four viewpoints that apply to the change: who operates each step,
how much is manual, which inputs are generated or typed, and where secrets or private strings pass.

**Why this priority**: a safety net for when the picture was skipped or left a point out.

**Independent Test**: run clarify on a spec that has a manual step and no stated operator; the question
is asked even when five other questions rank higher.

**Acceptance Scenarios**:

1. **Given** a viewpoint applies and no person has confirmed it, **When** clarify runs, **Then** it is
   asked, and does not count toward the limit of five.
2. **Given** a viewpoint was confirmed earlier (in the picture or as a default), **When** clarify runs,
   **Then** it is not asked again.
3. **Given** a viewpoint does not apply, **When** clarify runs, **Then** the agent says so in one line.

---

### User Story 4 - People review drafts instead of writing inputs (Priority: P2)

When a change needs an input such as a rule file, a list or a configuration, a tool or an agent drafts
it, and the person reviews it and makes small corrections. If real manual work remains, the spec says
so, and a person has confirmed it.

**Why this priority**: it sets the default that spec 007 lacked; the other stories make departures
from it visible.

**Independent Test**: read the constitution and a new spec's "Who Does What" section; every step done
by hand is either a review or short reply, or is marked as confirmed manual work.

**Acceptance Scenarios**:

1. **Given** a new spec, **When** it is created from the template, **Then** it has a "Who Does What"
   section to fill in.
2. **Given** a spec that leaves manual work to a person, **When** the person reviews it, **Then** the
   section names the work, why it stays manual, and that it was confirmed.

---

### Edge Cases

- **The picture was already shared while discussing an issue** (as for this spec): it counts; the agent
  does not repeat it.
- **Specify is run again for the same change**: no new picture, unless the change itself is different.
- **The person skips the picture**: only the picture is skipped. The defaults and the fixed viewpoints
  still apply.
- **No answer**: the agent waits. Silence is not a confirmation.
- **Nothing was decided without asking**: the agent says so in one line.
- **Many small defaults**: the ones that change what a person does or sees come first; the rest are
  grouped, but none is left out.
- **A correction after plan or implementation**: the spec and plan are corrected before the work goes
  on, as for any review comment.
- **Changes without a spec and dependency updates**: not affected; they run no Spec Kit steps.
- **Some inputs only a person can give** (a secret value, a judgement): typed by the person; the spec
  says so as confirmed manual work, and the agent never asks for a secret in the conversation.
- **A Spec Kit upgrade changes the bundled spec template**: the project's override would hide the
  change, so a check reports it (FR-013).

## Requirements *(mandatory)*

### Functional Requirements

**Before the spec**

- **FR-001**: The working rules MUST say that, the first time a change goes to specify, the agent shares
  a picture in the conversation before creating a branch, a spec directory or any file, and waits for
  the person to confirm it, discuss it, or choose to go straight to the spec.
- **FR-002**: The picture MUST be short, in plain words and in the language of the person working with
  the agent, and MUST cover who does each step, by hand or automatically, a worked example of inputs
  and outputs, and what the person sees. It is not saved as a file.
- **FR-003**: What the person confirmed MUST be recorded in the spec, in English and without private
  details.

**After specify, after plan, when marked ready**

- **FR-004**: After specify, the agent MUST list in the conversation every default it chose instead of
  asking, and wait for the person to confirm or correct them before clarify or plan.
- **FR-005**: After plan, the agent MUST give a plain summary of the decisions made without asking, in
  the same message that asks for the draft pull request review. Approval of that review confirms them.
  Questions that clarify left out because of its limit are part of this summary, with the default used.
- **FR-006**: After implementation, when marking the pull request ready, the agent MUST give the summary
  again, including decisions made during implementation. It does not wait for an answer; the person
  checks the summary at the merge review.
- **FR-006a**: Decisions made during implementation that differ from the plan MUST also be written in
  the pull request (its description or a comment): what the plan said, what was done instead, and why.

**Clarify**

- **FR-007**: In clarify, the agent MUST settle four viewpoints whenever they apply: who operates each
  step (a person, an agent in the container, an agent on the host); how much of it is manual; which
  inputs are generated and which are typed; where secrets or private strings pass.
- **FR-008**: Questions on these viewpoints MUST NOT count toward the bundled skill's limit of five, and
  the rules MUST say that they take precedence over that limit. A viewpoint a person has already
  confirmed is not asked again; one that does not apply is reported in one line.

**Human work**

- **FR-009**: The constitution MUST state the principle: inputs a person would otherwise write are
  drafted by a tool or an agent, and the person reviews them and makes small corrections; a spec that
  leaves real manual work to a person says so as an explicit, confirmed decision. It MUST give the
  reason, and its version MUST rise by a MINOR step.
- **FR-010**: New specs MUST have a "Who Does What" section, before the user scenarios, covering each step, who does it, by
  hand or automatically, a worked example, and where secrets or private strings pass.

**Placement**

- **FR-011**: The steps MUST be in `AGENTS.md`, so that every coding agent used here follows them. The
  agent container's instructions and the README MUST agree with them; in particular, the container's
  steps for a new feature MUST place the picture before the branch is created.
- **FR-012**: The change MUST NOT edit files generated by Spec Kit, and MUST NOT add a preset or extension.
- **FR-013**: A check in `bazel test //...` MUST fail when the project's spec template no longer equals
  the bundled one plus the added section, so that an upgrade's changes are taken in on purpose.

### Key Entities

- **Picture**: a short description of a change, in the conversation only. What it settles is recorded in
  the spec.
- **Decision made without asking**: a choice the agent made that no person confirmed. Recorded in the
  spec's Assumptions or the plan's research, and listed in the conversation.
- **Fixed viewpoint**: one of the four points in FR-007.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For the first feature started after this change, the person sees the picture before any
  branch or file exists, and can answer it with one short reply.
- **SC-002**: For that feature, every entry in the spec's Assumptions was listed in the conversation
  before planning started.
- **SC-003**: For that feature, all four viewpoints are confirmed or reported as not applying before
  planning starts.
- **SC-004**: Replaying the request of spec 007 under the new rules, the hand-written rule file comes up
  before the spec is written.
- **SC-005**: Every spec created after this change has a filled-in "Who Does What" section.
- **SC-006**: The new stops are two short replies per feature (the picture and the defaults).
- **SC-007**: A reviewer who reads only the pull request learns every decision that differs from the plan.

## Assumptions

Defaults the agent chose without asking; confirmed by the maintainer on 2026-12-17:

- A picture already shared while discussing the issue counts as the picture.
- The picture comes before the branch, so that a dropped idea uses up no spec number.
- A viewpoint already confirmed is not asked again in clarify.
- Skipping the picture skips only the picture.
- "Who Does What" is filled in for every spec, however small; a small one may need only a line or two.
- The check in FR-013 is added because a project's template replaces the bundled one entirely, and would
  otherwise silently hide changes made by an upgrade.
- Whether agents follow these steps is not tested automatically: they happen in a conversation. People
  notice through the steps themselves and at review.
- Merged specs are not changed to add the new section.
- Issue #9 (handing over host-side steps as one block to paste) stays separate.
