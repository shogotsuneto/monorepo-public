# Contract: The heptapedal Import Run

The command, its options and its output are defined by
`specs/005-import-procedure/contracts/import-cli.md`, `specs/007-import-replacement/contracts/import-cli.md`
and `specs/008-import-rule-drafts/contracts/import-cli.md`. This contract fixes the arguments for
this import, so the runs on the host match what was approved. Both run from the repository root, on
`feature/006-heptapedal-import`, with a clean checkout.

## 1. Draft (agent on the host, each action confirmed, or the maintainer)

```sh
tools/import/import.sh \
  --source <private source, given only here> \
  --commit 99bb63657300b453d1bb728e5af6f7d504b87bb8 \
  --name heptapedal \
  --visibility private \
  --draft-rules ~/import-drafts/heptapedal
```

## 2. Import (the maintainer, in their own terminal)

The command the draft prints after `Import with:`, with the same first four options:

```sh
tools/import/import.sh \
  --source <private source, given only here> \
  --commit 99bb63657300b453d1bb728e5af6f7d504b87bb8 \
  --name heptapedal \
  --visibility private \
  --rules ~/import-drafts/heptapedal/secrets.tsv \
  --rules ~/import-drafts/heptapedal/rules.tsv
```

| Option | Value | Why |
|---|---|---|
| `--source` | the private source's location, as the maintainer's own git can clone it | FR-001; never written down here |
| `--commit` | `99bb63657300b453d1bb728e5af6f7d504b87bb8` | FR-002, research R2 |
| `--name` | `heptapedal` | the spec's project name; matches the branch |
| `--visibility` | `private` | FR-001, research R1 |
| `--history` | omitted (`not-reachable` by default for private) | FR-003 |
| `--draft-rules` | `~/import-drafts/heptapedal`, draft only | FR-012, research R9 |
| `--rules` | the files the draft wrote, in the printed order (a file not written is left out) | FR-004, research R4 |
| `--reviewed` | never: the maintainer reads the list and types `yes` | FR-007a |

## Expected outcome

- Draft: exit 0, nothing in the checkout changed; the output lists the drafted lines by file and
  line, with no secret and no location.
- Import, before `yes`: the scan of the result is clean; the list shows `replaced`, `renamed`
  markers and the "Left out" block as the drafts and corrections intend (quickstart step 4).
- After `yes`: exactly one new commit, as described in `../data-model.md`.
- Expected warnings that are accepted: no top-level `LICENSE` (research R3) or `README` (FR-005), if
  the source has none. Any other warning stops the run until it is understood; one that needs a
  decision is brought back to this spec.
