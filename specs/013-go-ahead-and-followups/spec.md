# Feature Specification: A go-ahead instead of an approval, and issues for work after the merge

**Feature Branch**: `feature/013-go-ahead-and-followups`

**Created**: 2026-12-18

**Status**: Draft

**Input**: User description: "Change the workflow rules so that the review before implementation is a go-ahead, not an approval, and so that work that can only finish after the merge is tracked in an issue." Confirmed in the conversation with the maintainer (2026-12-18, translated from Japanese).

## Who Does What *(mandatory)*

| Step | Who | By hand or automatic |
|---|---|---|
| Write the spec, plan and tasks; record the decisions made without asking | Agent in the container | Automatic |
| Open the draft pull request and ask, in a short message, whether to start implementing | Agent in the container | Automatic |
| Give the go-ahead | Person | A short reply. Reading the documents is not required |
| Overturn a decision, at any time | Person | A short message; the agent changes the work and records the change |
| Open an issue for each piece of work that can only be done after the merge, and link it from the pull request | Agent in the container | Automatic |
| Do that work later, write the result in the issue and close it | Agent in the container, or a person | Automatic, on the pull request where it becomes possible |

**Worked example**: Spec 012 had a task "after the merge: measure CI time with `main`'s cache". Its
box could never be checked, because merged specs are not edited. Under this change the agent does not
write that task: before marking the pull request ready it opens an issue ("Measure CI time with
main's cache…", as issue #21 was opened by hand), links it under "Not verified", and the result is
later written in the issue, which is closed. For the go-ahead: the agent writes "The draft pull
request is open. It builds the site with the build tool and replaces the old command. May I start
implementing?" The person answers "yes" without opening the plan. A week later the person says a
decision in the plan was wrong; the agent changes it and records what changed, and nobody refers to
the earlier "yes".

**Manual work left to a person**: None beyond short replies.

**Secrets and private strings**: none

## Clarifications

### Session 2026-12-18

- Q: Is the constitution's sentence about the review amended, or left and read as the go-ahead? → A: Amended.
- The four viewpoints (who operates, how much is manual, generated or typed inputs, secrets) were
  settled in the conversation before the spec; "Who Does What" records them. Secrets: none.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Starting implementation takes one short reply (Priority: P1)

The person is asked only whether implementation may start. They can answer without reading the spec
and the plan, and answering does not bind them to anything written there.

**Why this priority**: Being asked to approve documents made every review feel like an obligation to
read all of them, and made later corrections feel like breaking an agreement.

**Independent Test**: Read the rules an agent follows and the message it would write at the draft
pull request: the only thing waited for is permission to start, and nothing says that the answer
confirms a decision.

**Acceptance Scenarios**:

1. **Given** a draft pull request with a spec and a plan, **When** the agent asks for the review,
   **Then** it asks whether it may start implementing, in a short message that says what is about to
   be built, and does not ask the person to approve the documents or a list of decisions.
2. **Given** the person answered "yes" to that question, **When** the person later disagrees with a
   decision in the spec, the plan or the implementation, **Then** the agent changes it and records
   the change, without pointing to the earlier answer.
3. **Given** the rules as changed, **When** a reader searches them for what the go-ahead means,
   **Then** they find that it is permission to start, that every decision stays open, and that the
   documents are a record and not an agreement.

---

### User Story 2 - The agent does not move the approval into the conversation (Priority: P1)

The person is not sent long messages that list everything so that the content is confirmed there
instead of in the documents.

**Why this priority**: It is the same cost in another place; the first proposal for this change made
exactly this mistake.

**Independent Test**: Read the rules for the moments of the workflow: only real questions and the
go-ahead wait for an answer; the lists of decisions are kept as a record and are not something the
person must answer.

**Acceptance Scenarios**:

1. **Given** the agent chose defaults while writing a spec or made decisions while planning, **When**
   it reports, **Then** those are recorded where they are today (the spec's Assumptions, the plan's
   research, the pull request description) and the conversation does not wait for the person to
   confirm them.
2. **Given** a decision the agent cannot make (a real ambiguity), **When** it comes up, **Then** the
   agent still asks, as today: guessing is not allowed.
3. **Given** the implementation differs from the plan, **When** the pull request is marked ready,
   **Then** "Changed from the plan" still says what the plan said, what was done and why.

---

### User Story 3 - Work after the merge is tracked where it can be finished (Priority: P2)

Work that can only be done after the merge is an issue, linked from the pull request, and closed
with its result. A merged spec has no box that stays unchecked forever.

**Why this priority**: Unchecked boxes in merged specs look like forgotten work, and their results
end up in an unrelated pull request where nobody looks for them.

**Independent Test**: Take a change with such work: the task list has no checkbox for it, an open
issue exists and the pull request links it.

**Acceptance Scenarios**:

1. **Given** a change with work that can only be done after its merge, **When** its tasks are
   written, **Then** that work is not a checkbox task; the task list says an issue will be opened.
2. **Given** such a change, **When** its pull request is marked ready, **Then** an issue for the work
   exists in this repository and the pull request description links it.
3. **Given** the work is done later, **When** its result is known, **Then** the result is written in
   the issue and the issue is closed; the merged spec is not edited.

### Edge Cases

- The person gives the go-ahead and adds a correction: the correction is applied; the go-ahead holds.
- The person does not answer: the agent does not implement. Silence is still not a go-ahead.
- A decision is overturned after the merge: a new spec, a fix or a documentation change, as the
  existing rules say; merged specs are not edited.
- A change without a spec, or an update bot's pull request: unchanged, there is no go-ahead step.
- The agent's token cannot open an issue: the agent says so and gives the person the title and text
  to paste.
- Work found only after the merge: an issue as well, opened by whoever finds it.
- Specs 009 and 012 keep their unchecked boxes; issue #21 tracks 012's.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The rules MUST say that before implementation an agent asks only for permission to
  start, and waits for it.
- **FR-002**: The rules MUST say that this permission is not approval of the spec, the plan or any
  decision, and does not mean the person read them.
- **FR-003**: The rules MUST say that every decision stays open: a person may overturn it at any
  time, redoing work is acceptable, and an agent never answers an objection by pointing to an earlier
  go-ahead or to what a document says was agreed.
- **FR-004**: The rules MUST say that the spec, the plan, the pull request and the conversation are a
  record for finding decisions, not an agreement that protects whoever implemented.
- **FR-005**: The rules MUST NOT ask an agent to list decisions in the conversation and wait for the
  person to confirm them. The moments that do so today (after the spec, after the plan) become
  records without a wait; the message at the draft pull request is short and says what is about to be
  built.
- **FR-006**: The records MUST stay: the spec's Assumptions, the decisions in the plan's research,
  the pull request's list of decisions made without asking and "Changed from the plan".
- **FR-007**: Real questions MUST stay: an agent still asks about what it cannot decide, and never
  asks for a secret in the conversation.
- **FR-008**: The picture shared before a spec stays, and still waits for a reply, but the rules MUST
  say that the reply means "go on", not agreement with the picture's content.
- **FR-009**: The rules MUST say that work that can only be done after the merge is not written as a
  checkbox task; the agent opens an issue for it in this repository before marking the pull request
  ready, and links it from the description.
- **FR-010**: The rules MUST say that the result is written in the issue, which is then closed.
- **FR-011**: The pull request template MUST lead to FR-009 without the reader knowing the rule.
- **FR-012**: The constitution's sentence "A human reviews the spec and the plan before
  implementation starts" MUST be amended to say that a human gives the go-ahead before
  implementation starts, and what that go-ahead means.
- **FR-013**: Every document that describes the workflow (the agents' rules, the container's
  instructions, the README) MUST agree with the above after the change.

### Key Entities

- **Go-ahead**: a person's permission to start implementing. Carries no agreement with content.
- **Record**: the spec, plan, pull request and their lists of decisions. Used to find out why
  something is as it is.
- **Follow-up issue**: an issue for work that can only be done after a merge; linked from the pull
  request; closed with the result.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A person can let implementation start with one short reply, without opening a file.
- **SC-002**: In the rules, the workflow has exactly one moment that waits for permission (before
  implementation) besides the picture and real questions; no moment waits for a list to be confirmed.
- **SC-003**: The words that made the go-ahead binding ("approval … confirms them") appear nowhere in
  the rules in force.
- **SC-004**: From this change on, no merged task list holds an unchecked box for work that could
  only be done after the merge; each such piece of work has an issue linked from its pull request.
- **SC-005**: This change itself is run under its own rules: its draft pull request asks only for the
  go-ahead.

## Assumptions

- The picture before the spec keeps its wait: it is short, in the conversation, and avoids writing a
  whole spec for the wrong thing. Only its meaning changes (FR-008).
- After `/speckit-specify` the agent no longer waits on a list of defaults; it goes on to clarify,
  where real questions are asked.
- The four viewpoints that clarify settles (who operates, how much is manual, generated or typed
  inputs, where secrets pass) stay: they are questions, asked only when not already known.
- The constitution's sentence about manual work left to a person ("an explicit decision that a
  person confirmed") is not touched: it concerns one specific kind of decision, not the review.
- Import specs keep their own approval before the files are pushed (it guards publication, which
  cannot be undone); this change does not touch it.
- A human still reviews and merges the pull request.
- The follow-up issue is opened by the agent with its repository token; no label or template is
  introduced.
- Merged specs, including 010's, are not edited; this spec replaces the parts of 010 it changes.
- Checks that can read the rules (existing tests on templates and references) are extended where a
  rule can be checked mechanically; which ones is for the plan.
