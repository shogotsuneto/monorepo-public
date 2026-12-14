# Contract: The heptapedal Import Run

The command, its options and its output are defined by
`specs/005-import-procedure/contracts/import-cli.md`. This contract fixes the arguments for this
import, so the run on the host matches what was approved.

## Invocation (host, from the repository root, on `feature/006-heptapedal-import`)

```sh
tools/import/import.sh \
  --source <private source, given only here> \
  --commit 99bb63657300b453d1bb728e5af6f7d504b87bb8 \
  --name heptapedal \
  --visibility private
```

| Option | Value | Why |
|---|---|---|
| `--source` | the private source's location, as the maintainer's own git can clone it | FR-001; never written down here |
| `--commit` | `99bb63657300b453d1bb728e5af6f7d504b87bb8` | FR-002, research R2 |
| `--name` | `heptapedal` | the spec's project name; matches the branch |
| `--visibility` | `private` | FR-001, research R1 |
| `--history` | omitted (`not-reachable` by default for private) | FR-003 |
| `--reviewed` | not used: the review is interactive | research R4 |

## Expected outcome

- Before any write: the scan reports no finding, and the review list is read in full (quickstart
  step 4). If either fails, the run is cancelled and FR-004 applies.
- After confirmation: exactly one new commit, as described in `../data-model.md`.
- Expected warnings that are accepted: no top-level `LICENSE` (research R3) or `README` (FR-005), if the source has none.
  Any other warning stops the run until it is understood; one that needs a decision is brought back
  to this spec.
