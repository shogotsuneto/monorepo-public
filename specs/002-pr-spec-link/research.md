# Research: Spec Links That Survive the Merge

## R1. Which link form

- **Decision**: Link the spec directory on the main branch:
  `https://github.com/shogotsuneto/monorepo-public/tree/main/specs/NNN-<slug>`.
  The template spells out the address with only the number and slug left to fill in.
- **Rationale**: once merged, the spec lives on `main` for good (specs are never removed), so the
  link resolves from then on, which is when readers arrive from the history. Before merge it
  answers 404, but reviewers read the spec in the pull request's changes anyway.
- **Alternatives considered**:
  - *Feature-branch link* (what PR #1 did): resolves during review, breaks when the branch is
    deleted after merge — the failure this change fixes.
  - *Link pinned to a commit* (`tree/<commit>/specs/...`): resolves before and after merge, since
    merge commits keep the branch's commits. But it shows the spec as of that commit, so it must be
    updated after every push that touches the spec, or it points at a stale draft.
  - *Keeping feature branches after merge*: the link keeps working, but branches pile up and the
    link still shows the branch's last state rather than what was merged.
  - *A relative link in the description*: GitHub does not resolve relative links in pull request
    descriptions against the repository.
