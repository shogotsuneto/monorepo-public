# Contract: the frontend's commands and targets

What people, agents and CI rely on. Target names are stable; how they are implemented is not.

| Command | What it does | Passes when |
|---|---|---|
| `bazel test //...` | Includes every target below except `:dev` | All pass |
| `bazel build //projects/heptapedal/web:build` | Production build (`next build`); output is a directory | Build succeeds (fails on a type error in the app) |
| `bazel test //projects/heptapedal/web:typecheck` | `tsc --noEmit` over the whole package | No type error |
| `bazel test //projects/heptapedal/web:e2e` | Starts the production build on a free port; Chromium opens `/` | Heading "Heptapedal" and a `navigation` landmark are visible |
| `bazel build --config=lint //...` | ESLint over the frontend, clippy and rustfmt over Rust | No violation |
| `bazel test //tools/repo:tailwind_version_test` | Compares Tailwind in the pnpm catalog with `MODULE.bazel` | Versions equal |
| `bazel run //projects/heptapedal/web:dev` | Starts `next dev`, prints the address | Page loads; no reload on edit |
| `ibazel run //projects/heptapedal/web:dev` | Same, and carries edits into the running server | An edit shows after a browser reload |
| `tools/repo/repin.sh` | Refreshes every lockfile, `pnpm-lock.yaml` included | Commit the lockfiles it lists |

## The page (what the end-to-end test checks)

- `GET /` returns 200 with a document whose `<title>` is "Heptapedal".
- The page has one level-1 heading with the text "Heptapedal".
- The page has one `<nav>` (role `navigation`) with an accessible name, empty or holding only a link
  to `/`.
- No request from the page leaves the app's own origin.
