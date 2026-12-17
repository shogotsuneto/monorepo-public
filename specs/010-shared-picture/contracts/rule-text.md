# Contract: Proposed Rule Text

The wording to be reviewed with the plan. Small edits during implementation are fine; a change of meaning
is a change from the plan (FR-006a).

## `AGENTS.md`, new subsection "Confirming with the person"

> The documents are formal, and what was never said in plain words goes unnoticed. At these moments the
> agent speaks in the conversation, in the person's language, short and without jargon:
>
> - **Before the spec (wait for the answer)**: the first time a change goes to `/speckit-specify`, before
>   creating a branch or any file, share a picture of it: who does each step, by hand or automatically; a
>   worked example of what goes in and comes out; what the person sees. The person confirms it, discusses
>   it, or says to go straight to the spec. A picture already shared while discussing the change counts.
>   Do not save it as a file; record what was confirmed in the spec, in English, without private details.
> - **After `/speckit-specify` (wait for the answer)**: list every default you chose instead of asking (the
>   spec's Assumptions). What changes what a person does or sees comes first. Correct the spec before going on.
> - **In `/speckit-clarify`**: settle these four viewpoints whenever they apply, on top of the skill's
>   limit of five questions (this rule wins over the limit): who operates each step (a person, an agent in
>   the container, an agent on the host); how much is manual; which inputs are generated and which typed;
>   where secrets or private strings pass. Do not ask again what a person has confirmed; say in one line
>   which do not apply.
> - **After `/speckit-plan`**: in the message that asks for the draft pull request review, list the
>   decisions you made without asking, including questions clarify left out and the default used. Approval
>   of the review confirms them.
> - **When marking the pull request ready (do not wait)**: give that list again, with the decisions made
>   during implementation. Those that differ from the plan also go in the pull request, under "Changed from
>   the plan": what the plan said, what was done instead, and why. After that, add a comment as well.
>
> Silence is not a yes. If there is nothing to list, say so in one line. Never ask for a secret in the
> conversation.

## Constitution, "Roles of People and Agents", new bullet

> - Inputs a person would otherwise write (rule files, lists, configuration) are drafted by a tool or an
>   agent; the person reviews them and makes small corrections. A spec that leaves real manual work to a
>   person says so as an explicit decision that a person confirmed.

Added to the rationale:

> Work a person does by hand is slow and easy to get wrong, and an assumption that someone will do it is
> easy to miss in a formal document; a person's attention is best spent on judging a draft.

## Spec template, new section before "User Scenarios & Testing"

> ## Who Does What *(mandatory)*
>
> | Step | Who | By hand or automatic |
> |---|---|---|
> | [Step] | [Person / agent in the container / agent on the host / tool] | [Automatic, or what the person does] |
>
> **Worked example**: [What goes in, what comes out, what the person sees]
>
> **Manual work left to a person**: [None beyond reviews and short replies, or: what, why it stays manual, and when a person confirmed it]
>
> **Secrets and private strings**: [Where they pass, or "none"]

A comment in the template says that a small change may need only a line or two.

## Pull request template, new section after "What changed"

> ## Changed from the plan

with a comment: what the plan said, what was done instead, and why; "None" if nothing; remove the section
for a change without a spec.
