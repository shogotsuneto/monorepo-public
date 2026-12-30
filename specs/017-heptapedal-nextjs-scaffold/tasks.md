# Tasks: Scaffold heptapedal's Next Web Frontend

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md),
[contracts/targets.md](contracts/targets.md), [quickstart.md](quickstart.md)

**Tests**: yes (constitution VI): the end-to-end test, the type-check test and the Tailwind version
check are each written first and seen to fail.

## Phase 1: Setup

- [X] T001 Open the draft pull request and ask for the go-ahead
- [X] T002 Ask the maintainer for the container steps (research R7): allow `storage.googleapis.com` in `.devcontainer/init-firewall.sh` (the plan's two domains turned
  out not to be the ones needed: research, "Found during implementation", R7; the agent writes the
  change at the maintainer's request); then write the
  Chromium system libraries (the Debian packages Playwright lists for Chromium on Debian trixie) into
  `.devcontainer/Dockerfile`, push, and ask for the container to be recreated. Work on T003–T009
  goes on meanwhile

## Phase 2: Foundational — JavaScript under Bazel

- [X] T003 Add the rulesets and the Node toolchain to `MODULE.bazel` (`aspect_rules_js`,
  newest versions that resolve together, research R1; `aspect_rules_ts`, `aspect_rules_lint` and
  `rules_playwright` turned out not to be needed, see research "Found during implementation");
  confirm the pnpm version rules_js reads and the newest Node LTS its toolchain knows, and record both
  in research R1 if they differ from the plan
- [X] T004 Create the root workspace: `package.json` (private), `pnpm-workspace.yaml` (package
  `projects/heptapedal/web`, `catalog:` with every npm version), `REPO.bazel` ignoring `node_modules`
  directories (`ignore_directories`; `.bazelignore` cannot take `projects/` lines); wire
  `npm_translate_lock` in `MODULE.bazel` (research R2)
- [X] T005 Create `projects/heptapedal/web/package.json` (`@heptapedal/web`, private, only
  `"catalog:"` references: next, react, react-dom, typescript, @types/*, tailwindcss,
  @tailwindcss/postcss, @playwright/test, eslint, eslint-config-next, typescript-eslint); generate
  `pnpm-lock.yaml` with the Bazel-provided pnpm; choose the TypeScript line Next accepts (research R4)
- [X] T006 Add the lockfile step to `tools/repo/repin.sh` (refresh `pnpm-lock.yaml` with the
  Bazel-provided pnpm, then `MODULE.bazel.lock`) and its closing message (research R2)

## Phase 3: User Story 1 — built and checked with the rest of the repository (P1)

- [X] T007 [US1] Write `tools/repo/check_tailwind_version.sh`, its fixture test
  `check_tailwind_version_test.sh` and the targets `check_tailwind_version_test` and
  `tailwind_version_test` in `tools/repo/BUILD.bazel`: reads `tailwindcss` and `@tailwindcss/postcss`
  (added after review) from `pnpm-workspace.yaml`'s catalog and every
  Tailwind pin in `MODULE.bazel`, fails on any difference; see it fail with a mismatched catalog
  entry, then pass with 4.3.5 (research R6, FR-010)
- [X] T008 [US1] Write `projects/heptapedal/web/tsconfig.json`, `next.config.ts`,
  `postcss.config.mjs`, `app/globals.css` (`@import "tailwindcss"`), `app/layout.tsx` (title
  "Heptapedal") and a placeholder `app/page.tsx` without the heading yet (research R3)
- [X] T009 [US1] Write `projects/heptapedal/web/BUILD.bazel`: `npm_link_all_packages`, `:build`
  (`js_run_binary` of `next build`, `NEXT_TELEMETRY_DISABLED=1`, directory output `.next`) and a
  `build_test` so `bazel test //...` builds it; `:typecheck` (`tsc --noEmit` over the package as a
  test, with `next-env.d.ts` written by Bazel and listed in `.gitignore`); private visibility (contracts/targets.md, research R3, R4, R9)
- [X] T010 [US1] See `:typecheck` and `:build` fail on a deliberate type error in `app/page.tsx`,
  then pass; note it for the pull request (SC-002)
- [X] T011 [US1] Write `tools/lint/BUILD.bazel` and `tools/lint/linters.bzl` (an ESLint aspect of
  the repository's own; aspect_rules_lint was tried first, research "Found during implementation",
  R5), `projects/heptapedal/web/eslint.config.mjs` (Next's flat config with typescript-eslint), and
  add the aspect and its output group to `build:lint` in `.bazelrc` (research R5)
- [X] T012 [US1] See `bazel build --config=lint //...` fail on an unused variable in the frontend,
  then pass; confirm clippy and rustfmt still run (SC-002, FR-004)

## Phase 4: User Story 2 — browser end-to-end tests from day one (P1)

Needs T002 done (firewall and container libraries).

- [X] T013 [US2] Pin Chrome for Testing's headless shell per machine in `MODULE.bazel`
  (`http_archive`, Linux x86-64, Linux arm64, macOS arm64, sha256 each) and check its version
  against the locked `playwright-core` before the tests (`e2e/browser.ts`); rules_playwright does not
  fit Playwright 1.66 (research, "Found during implementation", R7; FR-008)
- [X] T014 [US2] Write `projects/heptapedal/web/playwright.config.ts`, `e2e/server.ts` (serves the
  `:build` output through Next's API inside the test process, on port 0, hands the address to the
  tests, stops the server afterwards), `e2e/browser.ts` and `e2e/setup.ts` (the headless shell's
  path and version check) and `e2e/home.spec.ts` (contracts/targets.md "The page": status 200, title,
  one level-1 heading "Heptapedal", one named `navigation` landmark holding no link other than `/`
  (the last added after review), no request off the origin)
- [X] T015 [US2] Add `:e2e` (`playwright_test` from the npm package's `bin`, with the headless shell
  and `:build` as data, the shell's path in `HEPTA_CHROME_HEADLESS_SHELL`) to `projects/heptapedal/web/BUILD.bazel`; run it and
  see it fail on the placeholder page (no heading)
- [X] T016 [US2] Write the heading and the empty `<nav aria-label=…>` in
  `projects/heptapedal/web/app/page.tsx` until `:e2e` passes; then change the heading text and see
  the failure message show expected and actual text; revert (SC-002)
- [X] T017 [US2] Run quickstart scenarios 3 and 4 (three parallel runs; warm-cache time under 60 s)
  and note the results for the pull request (Story 2 scenario 3, SC-003)
- [X] T018 [US2] Write the CI cache-key change (add `pnpm-lock.yaml` to the `hashFiles` of the
  download cache in `.github/workflows/ci.yml`, research R7) as a diff for the maintainer to push;
  keep it out of the agent's commits

## Phase 5: User Story 3 — local development with one command (P2)

- [X] T019 [US3] Pin `bazel-watcher` (ibazel) in `.mise.toml`, with a comment on its role (research
  R8)
- [X] T020 [US3] Add `:dev` (`js_run_devserver` of `next dev`, printing the address) to
  `projects/heptapedal/web/BUILD.bazel`; check `bazel run` starts it and serves the page, and that
  under `ibazel run` an edit to `app/page.tsx` shows after a reload, and that with its port taken it serves on another
  port and prints that address (quickstart scenario 6, FR-009, spec Edge Cases)

## Phase 6: Polish

- [X] T021 [P] Write `projects/heptapedal/web/README.md` (what it is for, the commands from
  contracts/targets.md, that the Leptos UI stays the served UI until the migration) and a short
  section in `projects/heptapedal/README.md` (FR-012)
- [X] T022 [P] Check the root `README.md` and `AGENTS.md` "Build and test" for places that list the
  repository's languages, lockfiles or update steps, and add the npm ones
- [X] T023 Run `bazel test //...` and `bazel build --config=lint //...` in the container; check that
  every npm version is written once, in the catalog, and the lockfile is deduplicated (quickstart
  scenario 5, SC-001, SC-005; enforced after review by `//tools/repo:npm_versions_test`); confirm the Leptos
  targets, `//projects/heptapedal:image_test` and the publish targets are unchanged and pass (FR-003,
  FR-013)
- [X] T024 Give the maintainer the host-check block (quickstart scenario 7: scenarios 1, 3 and 6 on
  macOS, one paste-in block) and fix what it finds (SC-004)
- [X] T025 Check that CI passes on the pull request and report it (SC-001); confirm `tasks.md`
  matches what was done; mark the pull request ready with the
  description from `.github/pull_request_template.md` (decisions made without asking, changes from
  the plan, the SC-002 failure checks)

Work that can only be done after the merge: the first CI run on `main` that saves the download cache
with `pnpm-lock.yaml` in its key (the next pull request's restore should hit it) — an issue, linked
under "Not verified" (issue #34).

## Dependencies

- T001 first; T002 runs alongside Phase 2 and Phase 3, waiting on the maintainer.
- Phase 2 (T003–T006) before every story.
- US1 (T007–T012) before US2: `:e2e` uses `:build`.
- US2 (T013–T018) needs T002 done.
- US3 (T019–T020) needs only Phase 2 and T008–T009; can go alongside US2 while T002 waits.
- Polish after all stories; T024 after T023.

## Parallel opportunities

- T007 (version check, `tools/repo/`) alongside T008 (app files).
- T011 (lint) alongside T010 once T009 is done.
- T019–T020 (dev server) alongside T013–T017 if the container steps are still pending.
- T021 and T022 together.

## Implementation strategy

MVP is US1: the frontend builds, type-checks and lints with the repository. US2 follows as soon as
the container steps are done; US3 fills the wait if they are not. Each story ends with its own
failure check seen once (SC-002).
