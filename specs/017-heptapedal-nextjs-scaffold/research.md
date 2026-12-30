# Research: Scaffold heptapedal's Next Web Frontend

Decisions made while planning, with the alternatives. Versions were looked up on 2026-12-24 (npm
registry, Bazel Central Registry, nodejs.org); the implementation takes the newest that work together
and records any change from the numbers below in the pull request.

What was found about the environment, which several decisions depend on:

- The container's firewall allows `registry.npmjs.org`, `nodejs.org`, GitHub and the Bazel Central
  Registry, but not Playwright's browser downloads (`cdn.playwright.dev`,
  `playwright.download.prss.microsoft.com`: both refused from the container).
- The container is Debian trixie on arm64 and has none of the system libraries a headless Chromium
  loads (`libnss3`, `libnspr4`, `libatk-1.0`, `libgbm`, `libasound` and others: none found by
  `ldconfig`). GitHub's `ubuntu-latest` runners ship a browser and have them.
- No JavaScript exists in the repository; `.mise.toml` pins no Node, and the constitution (II) already
  names the root pnpm catalog as the place for npm versions.

## R1. Bazel rules for Node, pnpm and TypeScript

- **Decision**: the rules_js family from the Bazel Central Registry: `aspect_rules_js` (3.6.x, with
  its `rules_nodejs` Node toolchain), `aspect_rules_ts` for the TypeScript toolchain if needed by the
  type check (R4), `aspect_bazel_lib`/`bazel_lib` as they pull in. The npm packages come from the root
  `pnpm-lock.yaml` through rules_js's `npm_translate_lock`, so Bazel downloads exactly what the
  lockfile names, each package as its own repository (cached like any other download).
- **Rationale**: the de facto standard for JavaScript under Bazel 9, maintained, in the BCR, and
  built around pnpm's lockfile, which constitution II already chose. Node comes as a hermetic
  toolchain, so nothing is installed by hand (FR-006), on Linux and macOS alike (FR-011).
- **Alternatives considered**: running `pnpm install` and `next build` in a `no-sandbox` shell action
  (rejected: a constitution I exception without a reason, the downloads escape Bazel's cache, and
  every action would reinstall); `rules_nodejs` alone (only the toolchain, no npm packages).
- **To verify first in the implementation**: the pnpm version rules_js 3.6 reads (lockfile format)
  and the Node versions its toolchain knows. The pnpm used to write the lockfile is the one rules_js
  provides (`@pnpm`), so the lockfile's writer and reader agree.

## R2. Where the npm workspace lives

- **Decision**: the workspace is the repository root: `package.json` (private, no dependencies of
  its own), `pnpm-workspace.yaml` listing `projects/heptapedal/web` with a `catalog:` holding every
  npm version, and `pnpm-lock.yaml`. The frontend's `package.json` refers to each version as
  `"catalog:"`. `.bazelignore` lists the `node_modules` directories a person's own pnpm run would
  create, so Bazel never reads them.
- **Rationale**: constitution II asks for exactly this ("the root pnpm catalog"), and the next
  JavaScript project joins by adding one line.
- **Alternatives considered**: a lockfile per project (violates II).
- **Updating**: one command refreshes the lockfile with the Bazel-provided pnpm; `tools/repo/repin.sh`
  gains that step so "change a version, run repin, commit the lockfiles" stays one procedure.
  Renovate already reads pnpm catalogs; no new rule is needed for npm updates in general.

## R3. Next.js and React

- **Decision**: Next.js 16.x with the App Router, React 19.x, TypeScript. The app is built by
  `next build` run as a Bazel action (`js_run_binary`) on a copy of the package in the output tree,
  with `NEXT_TELEMETRY_DISABLED=1`; its output (`.next/`) is a directory output. No `next/font/google`
  or other build-time download.
- **Rationale**: the maintainer chose Next.js; the App Router is Next's current model and where its
  server-side features (route handlers, server components) live, which a BFF (Background) will use.
  The sandboxed action has no network, so anything fetching at build time is left out.
- **Alternatives considered**: the Pages Router (legacy model); a static export (`output: "export"`)
  only, which would rule out the BFF direction; deployment shape is not decided here (spec).

## R4. Type check

- **Decision**: a Bazel test that runs `tsc --noEmit` over the whole frontend package (app, end-to-end
  tests, config files), with the TypeScript from the catalog. `next build` keeps its own type check
  of the app as well. TypeScript is the newest version that both Next.js and the check accept; if
  TypeScript 7 (the native compiler, current `latest`) is not yet supported by Next, the 5.x/6.x
  line is pinned and the reason recorded.
- **Rationale**: a test fails `bazel test //...` with the target's name (Story 1, scenario 2), and
  it covers the test code too, which `next build` does not check.
- **Alternatives considered**: `ts_project` from rules_ts producing output (Next compiles with its
  own compiler, so emitted JavaScript would go unused); relying on `next build` only (misses tests and
  configs).

## R5. Lint

- **Decision**: ESLint 9/10 with Next's flat config (`eslint-config-next`) and `typescript-eslint`,
  run through `aspect_rules_lint`'s ESLint aspect in the existing `--config=lint`, with violations
  failing the build. The aspect definition lives in a small root file under `tools/lint/` (shared
  infrastructure, constitution III).
- **Rationale**: FR-004 names `--config=lint`; the Rust side already lints through aspects in that
  config, so one command lints both languages.
- **Alternatives considered**: ESLint as a `js_test` in `bazel test //...` (simpler, but lint would
  then live in two different commands by language).

## R6. Styling: Tailwind at the Leptos side's version

- **Decision**: the frontend uses Tailwind through its PostCSS plugin (`tailwindcss` and
  `@tailwindcss/postcss`, 4.3.5 in the catalog, the version of the standalone command in
  `MODULE.bazel`). A test under `tools/repo/` compares the catalog's `tailwindcss` version with the
  version in `MODULE.bazel`'s Tailwind pins and fails when they differ (FR-010, "a check that fails
  when the two differ").
- **Rationale**: the PostCSS plugin is how Next integrates Tailwind, with style reload in
  development. Renovate bumps the npm package but not the standalone pins (MODULE.bazel says it does
  not see them), so without the check the two would drift on the first update.
- **Alternatives considered**: building the stylesheet with the standalone command as a Bazel action
  and importing the result (one place for the version, but no style reload in development and a
  non-standard Next setup); moving the Leptos side onto the npm package (one place too, but changes
  the Leptos build, which FR-003 keeps as it is; a candidate for the migration).

## R7. Browser end-to-end tests

- **Decision**: Playwright (`@playwright/test`, 1.66.x) with Chromium's headless shell, run as a
  `js_test` in `bazel test //...`. The browser comes from `rules_playwright` (BCR, 0.5.x), which
  downloads the build matching the Playwright version in the lockfile, per platform, pinned by
  checksum, as an ordinary Bazel download (FR-008). The test starts the built app with `next start`
  on a port chosen by the operating system (port 0, read back) and hands the address to the tests,
  so parallel runs do not collide (Story 2, scenario 3).
- **Rationale**: Playwright runs the same on Linux and macOS, has a test runner with readable
  failures, and has a Bazel ruleset that keeps the browser inside Bazel's cache. Running against the
  production build checks what would be served (spec Assumptions).
- **Alternatives considered**: Cypress (no maintained Bazel rules; heavier runner); Playwright's own
  `playwright install` in a setup step (a download outside Bazel, by hand or in CI only, against
  FR-006 and FR-008); a system Chrome (differs per machine).
- **Consequences, each a step for a person**:
  - **Firewall**: the container needs `cdn.playwright.dev` and
    `playwright.download.prss.microsoft.com` in `.devcontainer/init-firewall.sh` (the maintainer adds
    them, as `AGENTS.md` and the container's rules say; the agent names them and does not work around
    the firewall).
  - **Browser libraries in the container**: Chromium's system libraries are added to the container
    image (`.devcontainer/Dockerfile`, the Debian packages Playwright lists for Chromium). The agent
    writes the change; the maintainer recreates the container. Making these libraries hermetic under
    Bazel was rejected: dozens of shared libraries per platform, against a one-time image change.
  - **CI**: `ubuntu-latest` has the libraries, so no step installs them. The workflow's download
    cache key lists the lockfiles; `pnpm-lock.yaml` is added to it so new npm packages and browsers
    are cached. That is a `.github/workflows/` change, which the maintainer pushes.
  - **macOS**: Playwright publishes macOS arm64 builds; the host check (spec) confirms it.

## R8. Local development

- **Decision**: `//projects/heptapedal/web:dev` is a `js_run_devserver` running `next dev`.
  `bazel run` starts it once; for reload on save it runs under `ibazel` (bazel-watcher), which
  rebuilds and syncs changed files into the running server, where Next's own hot reload shows them:
  `ibazel run //projects/heptapedal/web:dev`. `ibazel` is pinned in `.mise.toml` (a developer tool,
  constitution II; mise's registry has it as `bazel-watcher`).
- **Rationale**: FR-009 asks for reload without restarting the command. Under Bazel the server runs on
  a copy of the sources, so something has to carry edits over; ibazel is the watcher rules_js's
  devserver is built for. `specs/012-heptapedal-site-bazel` left a pinned watcher as the way to add
  this later.
- **Alternatives considered**: `pnpm dev` in the source directory (outside Bazel, a second install
  of every package, and the reference would no longer be Bazel's: constitution I); `bazel run` alone
  (restart after each edit, which FR-009 rules out).
- **Spec follow-up**: FR-009 and Story 3 are worded for `ibazel run`; `bazel run` alone still starts
  the server.

## R9. Where the frontend sits in the project

- **Decision**: `projects/heptapedal/web/` as its own Bazel package (and npm package
  `@heptapedal/web`, private), visible only inside heptapedal. No change to `crates/`, the image, the
  chart or publishing (FR-003, FR-013). heptapedal's README gets a short section; the frontend's own
  README holds the commands.
- **Rationale**: the spec fixes the path; keeping the image and the publish workflows untouched means
  the new targets cannot change what is released.
- **Alternatives considered**: a top-level `web/` (the code belongs to one project, constitution III).

## Found during implementation (2026-12-24)

What the implementation settled or changed, by section. The pull request's "Changed from the plan"
lists the same.

- **R1**: Node 24.22.1, the newest version `rules_nodejs` 6.7.7 knows (it lists no 26.x yet); pnpm
  10.34.9, rules_js's default, writes and reads the lockfile. `aspect_rules_ts` is not used: the type
  check runs `tsc` from the npm package (R4). `aspect_rules_lint` is not used either (R5).
- **R2**: the root `BUILD.bazel` holds the workspace's package store (`npm_link_all_packages`), which
  rules_js keeps at the lockfile's package. `node_modules` directories are ignored by a glob in
  `REPO.bazel` (`ignore_directories`), not in `.bazelignore`, whose `projects/` lines are reserved for
  projects not yet integrated. `pnpm-workspace.yaml` also states `allowBuilds: {}` (none of the 443
  locked packages has an install script; rules_js asks for the list) and a `packageExtensions` entry:
  `eslint-config-next` loads `next` without declaring it. **One version**: every npm version is
  written once, in the catalog, and the lockfile is deduplicated; 13 packages still appear at two or
  three versions, all of them transitive, 11 at incompatible majors (for example `minimatch` 3 and
  11) and 2 pinned exactly by their parent (`postcss` 8.5.23 by Next, `@eslint-community/eslint-utils`
  4.9.1). Forcing them with overrides would run those packages on versions they were not released
  with. This is the rule the Rust side already follows (`Cargo.lock` holds 39 crates at more than one
  version; `//tools/repo:cargo_versions_test` checks that versions are written at the root only), and
  SC-005 is reworded to it.
- **R3**: `next build --webpack`, not Turbopack (Next 16's default). Turbopack compiles nothing outside
  its root and refuses symlinks that leave it; Bazel's sandbox and rules_js's `node_modules` are made
  of such symlinks. `next.config.ts` sets the root to the repository's root anyway (for
  `outputFileTracingRoot` and a later move back to Turbopack), and turns off the `AGENTS.md` Next 16
  writes for coding agents. `tsconfig.json` lists `.next/types` as Next requires, since Next cannot
  rewrite the read-only copy Bazel gives it.
- **R4**: TypeScript 6.0.3: `typescript-eslint` 8.77 and `eslint-config-next` 16.5 accept only
  `< 6.1`, so TypeScript 7 is out for now. `next-env.d.ts` is written by Bazel (`write_file`) and is
  in the package's `.gitignore`; it imports the route types `next build` writes, so `:typecheck` runs
  with the build's output. A type error in the app fails `next build` first, and with it both
  targets.
- **R5**: **aspect_rules_lint is not used.** It pulls in `rules_buf`, `gazelle` and `rules_go`: at
  their resolved versions (0.42, 0.34) they do not load on Bazel 9, and once raised, `rules_go` records
  the Go SDK's download list (from `go.dev`, which the agent container cannot reach) in
  `MODULE.bazel.lock`, so CI's `--lockfile_mode=error` failed on the container's lockfile. The ESLint
  aspect is instead a small one in `tools/lint/linters.bzl` (about forty lines: ESLint over each
  `js_library`'s own files, its dependencies as inputs, any finding failing the action; libraries of
  external repositories are skipped, after the macOS host check failed on the `.js` resources of the
  macOS headless shell, which the Linux builds do not carry), and no Go
  module is in the build. ESLint 9.39.5: `eslint-plugin-react` (through `eslint-config-next`) does not accept ESLint
  10. The 9.x line is past its support (the lockfile marks 9.39.5 "no longer supported"), so it stays
  only until upstream accepts 10; Renovate's pull request for ESLint 10 fails until then. ESLint is a dependency of the root workspace package, shared by every project's lint
  (`//tools/lint:eslint`); each project's `eslint.config.mjs` is found from the linted file
  (`--flag v10_config_lookup_from_file`). `--max-warnings=0`: a warning fails the lint build too
  (Next's rules report an unused variable as a warning). `@next/next/no-html-link-for-pages` is off: it
  checks `pages/`, which an App Router app does not have.
- **R7**: **rules_playwright is not used.** Its newest release (0.5.3) downloads the headless shell
  from Playwright's former CDN (`playwright.azureedge.net` and two mirrors) in the former layout
  (`builds/chromium/<revision>/…`), while Playwright 1.66 uses Chrome for Testing builds
  (`builds/cft/<version>/…`, `chrome-headless-shell-<platform>/chrome-headless-shell`) from
  `cdn.playwright.dev` (`https://cdn.playwright.dev/builds/cft/…`; the `dbazure` paths and
  `playwright.download.prss.microsoft.com` serve Playwright's own builds only, and answer 400 for
  these). Instead, `MODULE.bazel` pins the headless shell for each machine with `http_archive` (the
  way it already pins Tailwind's command), from that host. Playwright is pointed at it (`executablePath`), so it
  downloads nothing. Its version is written once, in `MODULE.bazel`; before any test runs,
  `e2e/browser.ts` compares the binary's `--version` with the one the locked `playwright-core`'s
  `browsers.json` names, and on a mismatch says what to change. Renovate's Playwright pull requests
  carry that note. **Firewall**: `cdn.playwright.dev/builds/cft/…` answers with a redirect (307) to
  Google's own Chrome for Testing downloads, `storage.googleapis.com/chrome-for-testing-public/…`, so
  the pins download from there directly and the container's firewall allows that one host instead of
  the plan's two. The firewall allows addresses, resolved once at start, and this host's addresses are
  Google's shared front ends: they serve all of Google Cloud Storage (any bucket, read and write), and
  other `*.googleapis.com` names (`www.googleapis.com`, `generativelanguage.googleapis.com`) complete
  TLS and answer on them too; `www.google.com`, `drive.google.com` and `docs.google.com` did not
  connect (checked by the reviewer from the host, not from the container). Which of those APIs can be
  used was not checked. `gcr.io`, already allowed, is a Google address too. The maintainer chose this
  (2026-12-25, confirmed on 2026-12-30 with the wider reach known) over keeping the firewall as it
  was, which would have left the browser tests to CI and the host. The addresses rotate, so a first
  download that lands on one resolved after the start is refused until the firewall is re-run; Bazel
  caches the archive after that, as for every CDN in the list. The Linux x86-64 checksum is the one Bazel
  reported for CI's first download (pinned on first use); the other two come from their downloads in
  the agent container.
- **R8**: confirmed with ibazel 0.28.0 (its npm package, run from a scratch directory, since the
  container image is not rebuilt yet): an edit reaches the running server in one sync. With port 3000
  taken, `next dev` serves on the next free port and prints it.

## Changed after review (2026-12-30)

- **SC-005 and forgotten repins**: `//tools/repo:npm_versions_test` (`check_npm_versions.sh`, with a
  fixture test) fails when the catalog and the lockfile's `catalogs:` record differ, when a package's
  dependency names differ from the lockfile's `importers:` record (a dependency added or removed
  without `repin.sh`), when a `package.json` writes a version instead of `"catalog:"`, and when a
  `packages:` entry has no `package.json` in the test. The Rust side's counterpart is
  `cargo_versions_test`. Alternatives: comparing versions inside `pnpm-lock.yaml` with pnpm itself
  (`pnpm install --frozen-lockfile` in a test) needs the network and the package store; reading the
  files as written is enough for the shapes the repository uses.
- **`npm_translate_lock` without `data`**: rules_js reads `data` only when it updates the lockfile
  itself (`update_pnpm_lock`, off here; `repin.sh` does it). Removed, so a new package touches three
  places (`packages:`, the test above, its own `npm_link_all_packages`), written in `AGENTS.md` and
  the README; tried on a throwaway package.
- **Tailwind check**: compares `@tailwindcss/postcss` too, since it compiles the Next.js stylesheet
  with the Tailwind of its own version.
- **`tsconfig.json`**: `.next` is no longer excluded (Next's default `exclude` is `node_modules`), so
  the type check covers Next's generated route types under `.next/types` as its `include` intends.
- **The page's navigation**: `e2e/home.spec.ts` checks that it holds no link other than `/`, as
  contracts/targets.md says.
- **Firewall**: the wording now says that hosts are allowed by address (R7 above). The lint aspect's
  reliance on `js_library` as a marker is left to a spec of its own (issue #36).

