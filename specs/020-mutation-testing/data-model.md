# Data Model: Mutation testing for the Rust unit tests

Nothing is stored. These are the things a run produces and a person reads.

## Mutant

One change the tool makes to the code, tested alone.

- **Location**: file (repository-relative), line, column.
- **Change**: what was done, for example `replace > with >=`, `replace f -> T with Default::default()`,
  `delete match arm X`.
- **Outcome**, exactly one:
  - **caught**: at least one test of the crate failed;
  - **missed**: every test passed (a gap, or code not built on this platform: research.md, R5);
  - **timeout**: the tests ran past the tool's limit and were stopped;
  - **unviable**: the changed code did not build (says nothing about the tests).

## Mutation report

The result of one run (`mutants.out/`).

- **Summary line**: counts per outcome and the total time.
- **`missed.txt`**: one missed mutant per line, `file:line:column: change`.
- **`timeout.txt`**, **`caught.txt`**, **`unviable.txt`**: the same for the other outcomes.
- **Scope**: a crate (`-p`) or a diff (`--in-diff`).

What the agent reports (spec FR-008): the summary line, then the entries of `missed.txt` (and
`timeout.txt`, if any), noting entries in code not built on Linux.

## Baseline issue

One per project with missed mutants (research.md, R8).

- **Title**: `Mutation testing baseline: <project>`.
- **Body**: the date and commit measured; per crate, the summary line and its missed mutants as
  `file:line: change`; the entries left out as not built on Linux, counted.
- **Closed by**: whoever has added the tests or decided the rest are not worth a test.
