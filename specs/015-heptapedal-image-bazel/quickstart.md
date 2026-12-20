# Quickstart: checking the change

## In the agent container or CI

1. `bazel test //...` and `bazel build --config=lint //...` pass.
2. `bazel test //projects/heptapedal:image_test` fails after each of these, one at a time, and passes
   after reverting: remove a migration directory from the layer; change the user; change a `LEPTOS_*`
   setting; point the base at the Debian 12 image.
3. Change `sqlx-cli`'s version in the root `Cargo.toml`: the version check fails. Revert.

## On the host, once (macOS)

Needs Docker, `kind`, `kubectl`, `helm`, `helmfile` (deploy/README.md) and the Supabase settings in
the environment.

```sh
(cd projects/heptapedal && . ./.envrc && cd deploy && time make cluster-up && make cluster-status)
```

Expected: the cluster comes up, the migrate job completes, and <http://localhost:8088> shows the
login page, styled, with no error in the browser console. Then change one line of a page and run:

```sh
(cd projects/heptapedal && . ./.envrc && cd deploy && time make images baseline)
```

Expected: under 5 minutes, and the page shows the change. Report both outputs. `make cluster-down`
removes the cluster.
