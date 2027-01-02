# Quickstart: Sign In and Browse on heptapedal's Next Frontend

How to check this change. Pages, cookie and settings: [contracts/frontend.md](contracts/frontend.md);
the core's API: [contracts/core-api.md](contracts/core-api.md).

## 1. Automated (container and CI)

```bash
bazel test //...                    # includes //projects/heptapedal/web:e2e and :hepta_test
bazel build --config=lint //...
```

Expected:

- `//projects/heptapedal/web:e2e` passes: redirect without a session, sign-in to the list, the list's
  content against the fixture, an empty list, a wrong password, an expired session, sign-out, and the
  error message when the core fails (research R8).
- `//projects/heptapedal/crates/server:hepta_test` passes, with the `/v1` tests: `401` for no, bad,
  unknown-key, expired and OAuth-client tokens; `200` and the token's user for a valid one (R9).
- The Leptos UI's tests pass unchanged (spec SC-006).

## 2. A test that must fail (spec SC-005)

- Change one entry's text in what the fake core returns (not in what the test expects): `e2e` fails
  on that entry.
- Make the `/v1` router accept requests without a token: `hepta_test` fails.

Put both back.

## 3. Local run

In `projects/heptapedal/` with direnv (`.envrc` from `.envrc.example`, which now also has
`HEPTA_CORE_URL`):

```bash
docker compose up -d                                   # Postgres and the embeddings server
bazel run //projects/heptapedal:serve                  # the core and the Leptos UI, http://127.0.0.1:3000
bazel run //projects/heptapedal/web:dev                # the new frontend, http://localhost:3001 (another terminal)
```

Open `http://localhost:3001/browse`, sign in with your account, see your entries, sign out.

## 4. Host check (macOS, the maintainer)

Paste this block into a terminal at the root of the checkout, on this branch, with heptapedal's
`.envrc` filled in (it is read with `direnv exec`). It starts Postgres and the embeddings server if
they are not running (and leaves them running), starts the core and the new frontend, asks you to
check three things in the browser, and stops the two servers when it ends. Reply with the lines from
`== results` on.

The block loads no data. Before it, the local database has its migrations applied and your account
holds a few stories, prompts and links (entered by you); with nothing saved, both pages show only
"Nothing saved yet." and the comparison checks nothing.

```bash
bash <<'EOF'
set -u
# Each server started below gets a process group of its own, so that stopping it also stops what
# `bazel run` started under it.
set -m
cd "$(git rev-parse --show-toplevel)" || exit 1
results=""
check() { if [ "$2" -eq 0 ]; then results="$results
ok    $1"; else results="$results
FAIL  $1"; fi; }
ask() { answer=""; printf '%s [y/n] ' "$1"; read -r answer </dev/tty || true; [ "$answer" = y ]; }
hepta=projects/heptapedal
core_log=$(mktemp "${TMPDIR:-/tmp}/hepta-core.XXXXXX")
web_log=$(mktemp "${TMPDIR:-/tmp}/hepta-web.XXXXXX")
echo "Logs: core $core_log, frontend $web_log"
# Stop the two servers, however the block ends.
cleanup() { for p in ${core:-} ${web:-}; do kill -- "-$p" 2>/dev/null; done; }
trap cleanup EXIT

# 1. The frontend's tests (browser test included) and the core's tests, on macOS.
bazel test //projects/heptapedal/web/... //projects/heptapedal/crates/server:hepta_test </dev/null
check "bazel test: web and hepta_test" $?

# 2. Lint for the project.
bazel build --config=lint //projects/heptapedal/... </dev/null
check "lint build" $?

# 3. Services, the core (port 3000) and the frontend (port 3001), with heptapedal's .envrc.
# Through direnv, so that compose publishes Postgres on the port .envrc names (HEPTA_PG_PORT, the
# port in DATABASE_URL): a plain `docker compose` here does not see .envrc and uses 5432.
(cd "$hepta" && direnv exec . docker compose up -d </dev/null)
check "docker compose up" $?
# A Postgres just started takes a few seconds to accept connections, and the core stops if it
# cannot connect, so wait for it first (as scripts/preview.sh does).
printf 'waiting for Postgres '
pg=1
for i in $(seq 1 30); do
  if (cd "$hepta" && direnv exec . docker compose exec -T postgres pg_isready -U postgres -d hepta </dev/null >/dev/null 2>&1); then pg=0; break; fi
  printf .; sleep 2
done
echo
check "Postgres accepts connections" $pg
direnv exec "$hepta" bazel run //projects/heptapedal:serve </dev/null >"$core_log" 2>&1 &
core=$!
direnv exec "$hepta" sh -c 'HEPTA_CORE_URL="${HEPTA_CORE_URL:-http://127.0.0.1:3000}" exec bazel run //projects/heptapedal/web:dev' </dev/null >"$web_log" 2>&1 &
web=$!
# Wait up to 6 minutes for an answer, saying what it waits for; each request gives up after 10
# seconds, so a server that accepts but never answers does not stop the block. On failure, show the
# end of the log.
up() {
  printf 'waiting for %s ' "$1"
  for i in $(seq 1 36); do
    if curl -s -o /dev/null --max-time 10 "$1"; then echo " answered"; return 0; fi
    printf .; sleep 5
  done
  echo " no answer; end of $2:"; tail -20 "$2"; return 1
}
up http://127.0.0.1:3000/login "$core_log"
check "core answers (log: $core_log)" $?
up http://localhost:3001/login "$web_log"
check "frontend answers (log: $web_log)" $?

# 4. The core's API refuses a request without a token.
code=$(curl -s -o /dev/null --max-time 10 -w '%{http_code}' http://127.0.0.1:3000/v1/browse)
[ "$code" = 401 ]
check "GET /v1/browse without a token: $code" $?

# 5. In the browser.
echo "Open http://localhost:3001/browse and sign in; open http://127.0.0.1:3000/browse (Leptos) beside it."
ask "Same stories, prompts and links on both?"
check "new /browse matches the Leptos one" $?
ask "After Sign out, does http://localhost:3001/browse ask you to sign in again?"
check "sign-out" $?
ask "With a wrong password, does the sign-in page say it was not accepted?"
check "wrong password" $?

echo "== results$results"
EOF
```
