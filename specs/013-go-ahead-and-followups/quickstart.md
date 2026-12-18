# Quickstart: checking the change

1. `bazel test //...` and `bazel build --config=lint //...` pass.
2. Read `AGENTS.md`, "Development workflow" and "Talking with the person", against
   [contracts/rule-text.md](contracts/rule-text.md): exactly three things wait (the picture,
   questions, the go-ahead); the go-ahead's meaning is stated; the records are still required.
3. These find nothing in the rules in force:

   ```sh
   grep -n -i 'before approval\|confirms them\|Confirming with the person' \
     AGENTS.md README.md .devcontainer/agent-bootstrap.md .github/pull_request_template.md
   grep -n 'reviews the spec and the plan' .specify/memory/constitution.md
   ```

4. The constitution's version is 2.3.0 and its Sync Impact Report describes this amendment.
5. The pull request template mentions issues for work after the merge.
6. This change's draft pull request asked only for the go-ahead (SC-005).
