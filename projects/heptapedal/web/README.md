# heptapedal web (Next.js)

The next web frontend for heptapedal, meant to replace the Leptos UI (`crates/app`, `crates/frontend`)
in time and to grow features the Leptos UI does not have: flashcards, playing stories as audio, and
repeat-sentence speaking practice. **The served UI is still the Leptos one**; this frontend is not in
the container image, the chart or a release.

The Rust side is the core, and this frontend's server is a backend-for-frontend in front of it: the
browser talks only to this server, which signs the user in with Supabase and calls the core's JSON
API (`/v1` on the `hepta` server) with the user's access token. Specs:
[017](../../../specs/017-heptapedal-nextjs-scaffold/) (the scaffold),
[019](../../../specs/019-heptapedal-web-browse/) (sign-in and `/browse`).

Everything goes through Bazel, from any directory; Node, pnpm, the npm packages and the test browser
come with the build:

```sh
bazel test //projects/heptapedal/web/...            # build, type check, browser tests
bazel build --config=lint //projects/heptapedal/web/... # ESLint
ibazel run //projects/heptapedal/web:dev            # development server on port 3001; edits reload
bazel run //projects/heptapedal/web:dev             # the same, without carrying edits over
```

## Pages

- `/`: the placeholder home page, with a link to `/browse`.
- `/login`: email and password, checked with Supabase by this server; the session is kept in an
  HttpOnly cookie (`hepta_web_session`, `__Host-hepta_web_session` when Secure).
- `/browse`: your stories and prompts with their links, as the Leptos `/browse` shows them, and a
  sign-out button.

What each page shows and the cookie's attributes:
[contracts/frontend.md](../../../specs/019-heptapedal-web-browse/contracts/frontend.md).

## Before it is reachable from outside

Sign-in here has **no bot check**. The Leptos `/login` verifies a Cloudflare Turnstile token before it
calls Supabase, against credential stuffing (Supabase sees only this server's address, so its own
limits do not slow a bot). Before this frontend is deployed anywhere reachable, its sign-in needs a
bot check or a limit of its own:
[monorepo-public issue 42](https://github.com/shogotsuneto/monorepo-public/issues/42).

## Running it locally

The development server needs the core running and four settings, read from its environment on each
request (none reaches the browser). In `projects/heptapedal/`, `.envrc` (from `.envrc.example`) has
them all, under the names the `hepta` server reads:

| Variable | Meaning |
|---|---|
| `SUPABASE_URL`, `SUPABASE_PUBLISHABLE_KEY` | The Supabase project the core also uses |
| `HEPTA_CORE_URL` | The `hepta` server, `http://127.0.0.1:3000` locally |
| `HEPTA_COOKIE_SECURE` | `false` for local plain http |

```sh
cd projects/heptapedal
bazel run //projects/heptapedal:serve        # the core, port 3000 (after docker compose up -d)
bazel run //projects/heptapedal/web:dev      # in another terminal; open http://localhost:3001/browse
```

## Layout

- `app/`: the pages (Next.js App Router), styled with Tailwind (`app/globals.css`), at the same
  Tailwind version as the Leptos side. Sign-in and sign-out are server actions (`actions.ts`).
- `lib/`: server-only code shared by the pages: the settings, the session cookie, the core's client.
  A file there imports `server-only` (or `next/headers`), so importing it from client code fails the
  build.
- `e2e/`: the browser tests (Playwright). `e2e/setup.ts` checks the browser, starts stand-ins for
  Supabase's sign-in and the core (`fake-supabase.ts`, `fake-core.ts`, with made-up accounts and
  entries in `fixture.ts`), then the production build on a free port (`e2e/server.ts`); the browser
  is Chrome for Testing's headless shell, pinned per machine in the root `MODULE.bazel`. The real core
  is tested in `//projects/heptapedal/crates/server:hepta_test`.
- Versions: in the root `pnpm-workspace.yaml` (README "Updating an npm package").

The build uses Next's webpack bundler rather than Turbopack, which refuses the links Bazel's sandbox
is made of (specs/017-heptapedal-nextjs-scaffold/research.md, "Found during implementation", R3).
