# Quickstart: Checking This Change

## In the container or CI

1. `bazel test //...` and `bazel build --config=lint //...` pass.
2. The site is complete:

   ```sh
   bazel build //projects/heptapedal:site
   find bazel-bin/projects/heptapedal/site -type f; cat bazel-bin/projects/heptapedal/hash.txt
   ```

   Three hashed files under `pkg/`, `favicon.svg`, and three lines in `hash.txt`
   ([contracts/site.md](contracts/site.md)).
3. Each of these fails the checks, and passes again when reverted:
   - a line that compiles natively but not for wasm, in `hydrate`-only code of `app`: `bazel test //...`;
   - a lint violation in `frontend`, and one in `hydrate`-only code of `app`: the lint build;
   - a broken copy step in the site script: `//projects/heptapedal:site_test`;
   - `Cargo.wasm.lock` with one version changed: `//tools/repo:wasm_lockfile_test`.
4. The same sources give the same site: `bazel clean`, build again, and `hash.txt` is unchanged.
5. The server and the browser half name the server functions alike:

   ```sh
   names() { strings -n 6 "$1" | grep -oE '/api/[a-z_]+[0-9]{6,}' | sort -u; }
   diff <(names bazel-bin/projects/heptapedal/crates/server/hepta) \
        <(names "$(ls bazel-bin/projects/heptapedal/site/pkg/*.wasm)")
   ```

   No output.
6. Release-like build, once: `bazel build -c opt //projects/heptapedal:site`; the site check passes
   on it; the file sizes of both builds go into the pull request.
7. Rebuild time: after a one-line change in a page, `bazel build //projects/heptapedal:serve` takes at
   most 60 s.

## On the host, once (macOS)

Needs Docker running and `sqlx-cli`, and a filled-in `projects/heptapedal/.envrc`, as in part 1. No
Rust target or `cargo-leptos` is needed. Check out the pull request's branch and paste at the
repository root:

```sh
(cd projects/heptapedal && . ./.envrc && docker compose up -d && sqlx migrate run &&
  bazel run //projects/heptapedal:serve)
```

The first build takes several minutes. When it is serving, paste in a second terminal:

```sh
page=$(curl -fsS http://127.0.0.1:3000/login) &&
for f in $(printf '%s' "$page" | grep -oE '/pkg/[A-Za-z0-9_.-]+' | sort -u); do
  curl -sS -o /dev/null -w "%{http_code} %{size_download} $f\n" "http://127.0.0.1:3000$f"
done
```

Expected: `200` and a size above 0 for one `.css`, one `.js` and one `.wasm` file. Then open
<http://127.0.0.1:3000/login>: the page is styled, a form reacts (the browser half is running), and
the browser console shows no error. Stop with Ctrl-C and report the output.

## On the pull request

- CI's times for the test and lint steps go into the description, with the container's.
- After the merge, the next ordinary pull request's time with `main`'s cache (SC-004).
