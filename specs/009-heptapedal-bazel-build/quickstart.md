# Quickstart: Checking This Change

## In the container or CI

1. `bazel test //...` passes. heptapedal's targets report 84 tests passed and 14 ignored in total:

   ```sh
   bazel test --test_output=all //projects/heptapedal/... | grep 'test result'
   ```

2. `bazel build --config=lint //...` passes. It fails after adding, one at a time, an unused variable
   and a badly formatted line to any native crate.
3. Change a version in the root `Cargo.toml` only:
   `bazel build --nobuild --lockfile_mode=error //...` fails. Revert.
4. Delete `; missing: ...` from heptapedal's README entry: `bazel test //tools/repo:projects_test`
   fails. Revert.
5. The browser half still compiles:

   ```sh
   rustup target add wasm32-unknown-unknown
   cargo clippy --locked -p hepta-frontend --target wasm32-unknown-unknown -- -D warnings
   ```

## On the host, once: local web development

Needs the prerequisites in heptapedal's README (`cargo-leptos`, the wasm target, a running Docker, a
filled-in `.envrc` in `projects/heptapedal/`, for example copied from the source's checkout). Check
out the pull request's branch and paste at the repository root:

```sh
rustup target add wasm32-unknown-unknown &&
(cd projects/heptapedal && . ./.envrc && docker compose up -d && sqlx migrate run &&
  cargo leptos --manifest-path ../../Cargo.toml watch)
```

When it is serving, paste in a second terminal. It fetches the login page and every bundle file the
page names:

```sh
page=$(curl -fsS http://127.0.0.1:3000/login) &&
for f in $(printf '%s' "$page" | grep -oE '/pkg/[A-Za-z0-9_.-]+' | sort -u); do
  curl -sS -o /dev/null -w "%{http_code} %{size_download} $f\n" "http://127.0.0.1:3000$f"
done
```

Expected: `200` and a size above 0 for one `.css`, one `.js` and one `.wasm` file. Then open
<http://127.0.0.1:3000/login>: the page is styled, and the browser console shows no error.

Stop with Ctrl-C. Report the output and what the page looked like.

## On the pull request

- CI's times for the test and lint steps, without a useful cache, go into the description.
- After the merge, the next ordinary pull request restores `main`'s cache, saves none, and finishes
  within 10 minutes.
