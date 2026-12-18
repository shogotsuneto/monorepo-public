# The wording for the rules

What the documents say after this change. Small differences in wording are fine while the meaning
holds; a different meaning is a change from the plan.

## Constitution, "Development Workflow"

Replaces "A human reviews the spec and the plan before implementation starts.":

> A human gives the go-ahead before implementation starts. It is permission to start, not approval
> of the spec or the plan: every decision in them stays open to change, and they are a record, not an
> agreement.

Version 2.3.0; Sync Impact Report and "Last Amended" updated.

## AGENTS.md, "Development workflow (Spec Kit)"

- Step 1: "…Then `/speckit-specify` writes the spec; the defaults you chose are its Assumptions."
  (no list to wait on)
- Step 4: "Open a draft pull request and ask a human for the go-ahead ("The go-ahead" below). Do not
  implement before it."
- Step 6: "Mark the pull request ready for review. Its description follows
  `.github/pull_request_template.md`: the decisions you made without asking, what changed from the
  plan, and an issue for each piece of work that can only be done after the merge."

## AGENTS.md, "Talking with the person" (was "Confirming with the person")

> The documents are formal, and what was never said in plain words goes unnoticed. Speak in the
> conversation, in the person's language, short and without jargon. Three things wait for an answer;
> nothing else does.
>
> - **The picture, before the spec**: the first time a change goes to `/speckit-specify`, before
>   creating a branch or any file, share a picture of it: who does each step, by hand or
>   automatically; a worked example of what goes in and comes out; what the person sees. The person
>   says to go on, discusses it, or says to go straight to the spec (which skips only the picture). A
>   picture already shared while discussing the change counts. Do not save it as a file; record it in
>   the spec, in English, without private details.
> - **Questions**: what you cannot decide, you ask, in `/speckit-clarify` or whenever it comes up.
>   Clarify settles these four viewpoints whenever they apply, on top of the skill's limit of five
>   questions (this rule wins over the limit); do not ask again what the person already said, and say
>   in one line which do not apply: who operates each step; how much of it is manual; which inputs
>   are generated and which are typed; where secrets or private strings pass.
> - **The go-ahead, before implementing**: with the draft pull request open, say in a few lines what
>   is about to be built and ask whether you may start. Do not ask the person to read or approve the
>   spec and the plan, and do not list decisions for them to confirm.
>
> **What an answer means.** "Go on" and the go-ahead are permission to continue, nothing more. They
> are not approval of the picture, the spec, the plan or any decision, and they do not mean the
> person read anything. Every decision stays open: the person may overturn any of them at any time,
> also after it is implemented, and redoing the work is an accepted cost. Never answer an objection
> with what was approved, agreed or written down. The spec, the plan and the pull request are a
> record for finding out why something is as it is; they are not an agreement that protects whoever
> implemented.
>
> **Records, without waiting.** Defaults you chose go into the spec's Assumptions; decisions made
> while planning, with the alternatives, into `research.md`; the pull request description lists the
> decisions you made without asking, and under "Changed from the plan" what the plan said, what was
> done instead, and why. For a change made after the pull request is ready, update the section and
> add a comment as well. In the conversation, a line or two on what changes what the person does or
> sees is enough.
>
> Silence is not a go-ahead. Never ask for a secret in the conversation. (Why: `specs/010-shared-picture/`,
> `specs/013-go-ahead-and-followups/`.)

## AGENTS.md, "Development workflow", a new bullet after the steps

> - Work that can only be done after the merge (a measurement on `main`, a check on the next pull
>   request) is not a task with a checkbox: merged specs are not edited, so the box would never be
>   checked. `tasks.md` names it in a plain line. Before marking the pull request ready, open an
>   issue for it in this repository and link it under "Not verified". Whoever does the work writes
>   the result in the issue and closes it. If you cannot open the issue, give the person its title
>   and text.

## README.md, "How changes are made"

The sentence about the draft pull request and the lists becomes: the agent shares a short plain
picture before the spec, and asks for a go-ahead in a draft pull request before implementing; the
go-ahead is permission to start, not approval of the documents, and any decision can be changed
later.

## .devcontainer/agent-bootstrap.md

The reference `"Confirming with the person"` becomes `"Talking with the person"`.

## .github/pull_request_template.md

Under "Not verified", a comment: work that can only be done after the merge is an issue, linked here
(AGENTS.md).
