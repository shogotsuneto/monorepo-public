# Contract: `import.sh` with Drafts and Several Rule Files (delta)

This contract adds to `specs/005-import-procedure/contracts/import-cli.md` and
`specs/007-import-replacement/contracts/import-cli.md`. Everything not named here is unchanged.

## Usage

```text
tools/import/import.sh --source <path-or-url> --commit <rev> --name <name>
                       --visibility public|private [--history reachable|not-reachable]
                       [--reviewed] [--rules <rule-file>]... [--draft-rules <dir>]
```

| Option | Meaning |
|---|---|
| `--rules` | A rule file (007 format). May be given several times; files apply in the order given |
| `--draft-rules` | Draft mode: write draft rule files into `<dir>` instead of importing |

`--draft-rules` with `--reviewed` is a usage error (exit 2).

## Several rule files

- Each file is checked as in 007: a regular file, not a symlink, outside the checkout.
- Rules apply file by file in the order given, then in line order. The 007 checks run across all
  files ("matches nothing", value containing its string, string remaining, public URL).
- Two files with the same base name are refused (the same file given twice included).
- Messages name a rule `<base name> line <N>`; a malformed line is named the same way. They never
  show the string.
- A replace rule that matches nothing in the copy, but occurs in the path or content of an entry left
  out by an exclude rule, is accepted. The entry stays recorded as excluded only.

## Draft mode

Runs steps 1 to 6 with the same preconditions as an import and the given `--rules`, and prints the
review list. Then, instead of the confirmation prompt:

1. Checks `<dir>`: refused when it is a symlink, inside the checkout, or holds `secrets*.tsv` or
   `rules*.tsv`; created with mode 700 when missing.
2. Writes, with mode 600 and only when not empty:
   - `secrets.tsv`: one `replace<TAB><value><TAB>REDACTED` per distinct secret-scan finding that can
     be a rule (at least 3 bytes; no TAB, CR or newline; not inside `REDACTED`), after comment lines
     `# <path>:<line> <scanner rule>`;
   - `rules.tsv`: for a private source given as a URL, a replace rule per location form that occurs
     (`https://`, `ssh://git@`, `git@host:` and bare `host/owner/repo`, each with and without `.git`,
     longest first) with value `https://github.com/shogotsuneto/monorepo-public` (bare form:
     `github.com/shogotsuneto/monorepo-public`; `.git` kept); exclude rules in force for files with
     a `credentials?` or `personal-data?` marker and for files with a finding that cannot be a rule;
     notes naming files where a single name of the source still occurs (names in this repository's
     URL left out).
   A name already taken by a given `--rules` file gets `-2`, `-3`, ... before `.tsv`.
3. Prints the draft block (below) and exits 0. Nothing in the target changes, at any point.

Every drafted replace rule matches when the files are passed in the printed order: the draft
simulates that order over the copy (research R3).

Scan findings and `names-source` files do not stop the draft mode.

## Draft output (stderr)

```text
Draft written to <dir> (nothing was imported):
  secrets.tsv line 2   replace   config.toml:2 github-pat
  rules.tsv line 2     replace   location (https form): README.md, Cargo.toml
  rules.tsv line 4     exclude   .env.local [credentials?]
  rules.tsv line 5     note      a single name of the source occurs in: LICENSE
Import with: --rules <dir>/secrets.tsv --rules <dir>/rules.tsv
```

or `Nothing to draft (no file was written).` No drafted string appears.

## Refusals, additions

| Case | Message names |
|---|---|
| draft directory a symlink, inside the checkout, or holding drafts | the directory |
| `perl` not found in draft mode | the tool |
| two rule files with the same base name | the base name |

The refusal on scan findings (007) now ends: "Draft rules with --draft-rules <dir>, or replace or
exclude them with --rules."

## Exit status

As in 005 and 007; draft mode exits 0 after writing drafts or finding nothing to draft.
