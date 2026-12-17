# Quickstart: Checking the Shared Picture Rules

## Automatic

```sh
bazel test //...
bazel build --config=lint //...
```

`//tools/repo:spec_template_test` passes. To see it catch a missed upgrade, add a line to
`.specify/templates/spec-template.md`, run the test (it fails and says what to do), and undo the line.

## The template is picked up

```sh
.specify/scripts/bash/resolve-template.sh spec-template | grep '^## '
```

"Who Does What" comes first.

## By reading

Reading only `AGENTS.md`, the constitution and `.devcontainer/agent-bootstrap.md`, each case leads to:

| Case | Outcome |
|---|---|
| A new feature is requested | Picture in the conversation, then wait; no branch or file yet |
| "Go straight to the spec" | No picture; defaults and viewpoints still confirmed |
| The change was already pictured while discussing an issue | Not repeated |
| The person does not answer the list of defaults | The agent waits |
| Clarify has five stronger questions and nobody said who runs a step | Asked as well |
| Implementation departs from the plan | In "Changed from the plan"; the agent does not wait |
| Spec 007's request ("let the import replace strings") | The hand-written rule file comes up in the picture |
| A typo fix without a spec | None of these steps |

## After the merge

On the first feature that starts under these rules, check SC-001 to SC-003 and SC-005 of the spec.
