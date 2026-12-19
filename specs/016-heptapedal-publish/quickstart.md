# Quickstart: checking the change

## In the agent container or CI

1. `bazel test //...` and `bazel build --config=lint //...` pass.
2. `bazel test --config=release //projects/heptapedal:image_test` passes.
3. `bazel build //projects/heptapedal:image_push` builds (it is not run here).

## On the host, once, before the merge: the TLS check

The real database is reachable only from inside the production cluster, so the check goes through
it: paste the block in `projects/heptapedal/deploy/README.md`, "Trying the image against a real
database". It needs Docker, `kubectl` pointing at that cluster, and the database's address exported
as `DATABASE_URL` in your shell. Nothing is changed in the database; the temporary pod is removed.

Expected: a list of migrations with "installed" or "pending", then `ok: connected over TLS`. Report
that, or the error message (without the address).

## After the merge (tracked in an issue)

1. Create the environment `heptapedal-publish` (Settings → Environments) and limit it to `main` and
   tags `heptapedal/v*`.
2. The first merge that changes the application publishes `sha-<commit>` and `0.0.0-main`; note the
   run's time (SC-001) and that both packages are private.
3. `make cluster-up APP=remote` with `GHCR_USERNAME` and `GHCR_TOKEN` set brings the cluster up from
   the published chart (SC-002).
4. A pre-release tag, `heptapedal/v0.3.7-rc.1`, publishes that version and a pre-release page;
   pushing the same tag's run again is refused.
