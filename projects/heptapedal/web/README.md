# heptapedal web (Next.js)

The next web frontend for heptapedal, meant to replace the Leptos UI (`crates/app`, `crates/frontend`)
in time and to grow features the Leptos UI does not have: flashcards, playing stories as audio, and
repeat-sentence speaking practice. Today it is a placeholder page: it reads no data and has no login.
**The served UI is still the Leptos one**; this frontend is not in the container image, the chart or
a release. The direction, not yet decided in detail: the Rust side is the core, and this frontend's
server is a backend-for-frontend in front of it. Spec:
[specs/017-heptapedal-nextjs-scaffold](../../../specs/017-heptapedal-nextjs-scaffold/).

Everything goes through Bazel, from any directory; Node, pnpm, the npm packages and the test browser
come with the build:

```sh
bazel test //projects/heptapedal/web/...            # build, type check, browser tests
bazel build --config=lint //projects/heptapedal/web/... # ESLint
ibazel run //projects/heptapedal/web:dev            # development server; edits reload
bazel run //projects/heptapedal/web:dev             # the same, without carrying edits over
```

The targets, and what the browser test checks:
[contracts/targets.md](../../../specs/017-heptapedal-nextjs-scaffold/contracts/targets.md).

- `app/`: the pages (Next.js App Router), styled with Tailwind (`app/globals.css`), at the same
  Tailwind version as the Leptos side.
- `e2e/`: the browser tests (Playwright). `e2e/setup.ts` checks the browser, then starts the
  production build on a free port (`e2e/server.ts`); the browser is Chrome for Testing's headless
  shell, pinned per machine in the root `MODULE.bazel`.
- Versions: in the root `pnpm-workspace.yaml` (README "Updating an npm package").

The build uses Next's webpack bundler rather than Turbopack, which refuses the links Bazel's sandbox
is made of (research.md, "Found during implementation", R3).
