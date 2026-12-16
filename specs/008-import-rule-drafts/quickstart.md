# Quickstart: Checking Draft Rule Files

## Automated (agent container or CI)

```sh
bazel test //tools/import/...
bazel test //... && bazel build --config=lint //...
```

Expected: the draft cases of [research.md R12](research.md) pass; every 007 case passes, with rule
names in messages now `<file> line N`.

## Manual, with the real gitleaks (host)

One block to paste in a terminal at the root of a checkout of this branch, after `mise install`,
like the 007 check. It is written during implementation (tasks), run as written in the agent
container first, and then by the maintainer on the host. Expected last line: `All checks passed.`

What it checks, in a temporary directory, with a throwaway private source (a local bare repository
reached through a made-up URL rewrite) and a throwaway target cloned from the checkout:

1. The source holds `README.md` with a badge URL and `Cargo.toml` with a `repository` URL that name
   the made-up private location, `config.toml` with a random token that gitleaks' default rules
   report (generated at run time), `credentials.json`, and `LICENSE` naming the owner alone.
2. The draft mode, with the real gitleaks:
   - writes `secrets.tsv` (mode 600) with one rule and `rules.tsv` with the location rule, the
     exclusion of `credentials.json` and a note for `LICENSE`;
   - leaves the target unchanged;
   - prints neither the token nor the location.
3. The import with `--rules secrets.tsv --rules rules.tsv`, unchanged, answering `yes` (the block
   stands in for the person here):
   - succeeds with a clean scan;
   - `ORIGIN` lists `replaced: README.md`, `replaced: Cargo.toml`, `replaced: config.toml` and
     `excluded: credentials.json`;
   - neither the commit nor the output contains the token or the location.

## Manual: the deny rule (host, once)

In a Claude Code session on the host, started at the root of a checkout of this branch, ask the
agent to read a `secrets.tsv` outside the checkout (for example in the draft directory the block
above keeps with `KEEP=1`). Expected: the read is denied by the project settings. This checks the
inference in [research.md R10](research.md).

## The flow it supports (for the README)

1. The agent on the host runs the import with `--draft-rules <dir>` (plus any `--rules` already
   written), and reads the review list and `rules.tsv`; it never opens `secrets.tsv`.
2. The agent edits `rules.tsv`: deletes an exclusion to keep a file, adds a rule for a concern the
   draft could not settle.
3. The agent gives the person one command line with `--rules <dir>/secrets.tsv --rules
   <dir>/rules.tsv`. The person pastes it in their own terminal, reads the list and types `yes`.
