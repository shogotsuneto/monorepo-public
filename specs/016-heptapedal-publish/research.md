# Research: publishing heptapedal's image and chart

## R1. Versions come from tags

- **Decision**: `version.sh` computes every version.
  - Release: the tag `heptapedal/vX.Y.Z` or `heptapedal/vX.Y.Z-<pre>` gives the version. Anything
    else is refused.
  - Development: `<next>-dev.g<commit>` where `<next>` is the patch after the highest final release
    among the repository's `heptapedal/v*` tags, and not lower than the chart's committed version
    (0.3.7 until the first release). The tags are read from the remote in the workflow and passed
    to the script, so the script needs no git and is tested with lists of tags.
  - Changed in review: the commit is written after a `g`. A pre-release part made only of digits
    may not start with `0` (semantic versioning), and Helm refuses it, so a commit such as
    `0123456…` (about 1 in 270) would have failed the publishing run at the chart, after the image
    was pushed. The letter makes the part never numeric. The same rule now also refuses release
    tags such as `heptapedal/v0.3.7-rc.01`, in `version.sh` and in `stamp_chart.sh`. Rejected:
    dropping the commit from the version (two merges would collide) or trimming leading zeros (two
    commits could give the same version).
  - The moving chart version is `0.0.0-main`: a constant, so that "the latest from `main`" needs no
    knowledge of releases. The moving image tag is `main`.
- **Rationale**: the source repository kept "the next version" in `Chart.yaml` and opened a pull
  request after each release to raise it. That pull request is a bot's change without a spec, which
  the constitution allows only for dependency updates, and CI (required to merge) does not start on
  pull requests opened with a run's own token. Asked of the maintainer, who chose tags.
- **Rejected**: the bump pull request with a third exception in the constitution; no automation, with
  an agent asked after each release. A moving `<next>-dev` chart version, as the source had: its
  name changes with every release, and the Makefile would need the tags to find it.
- The chart's committed `version` stays 0.3.7: it is what the local cluster shows and the floor for
  development versions. Raising it by hand (to 0.4.0) moves development versions without a release.

## R2. Pushing

- **Image**: `oci_push` (rules_oci) as `//projects/heptapedal:image_push`, run with
  `--config=release` and `--tag` arguments. It pushes by digest and then tags. It reads the
  registry login `docker login` leaves on the runner. A probe target built in the agent container
  (the tool it needs downloads through the firewall).
- **Chart**: `stamp_chart.sh` copies the chart and writes `version`, `appVersion`,
  `image.repository`, `image.tag` and `image.pullPolicy`; then `helm package` and `helm push`.
  The script uses `sed` on the lines the chart has today and fails if a line it expects is missing;
  its test runs on the real chart, so a change to the chart that breaks it fails in a pull request.
- **Image tags**: development `sha-<commit>` and `main`; release `X.Y.Z`. The chart points at
  `sha-<commit>` or `X.Y.Z`, never at a moving tag.
- **Package links**: the image carries the label `org.opencontainers.image.source` and the chart
  `sources:`, both the repository's address. GitHub links a package to the repository named there,
  which is what lets later runs write to it.
- **Rejected**: building with Docker in the workflow (the source's way): a second build made another
  way, which part 3a removed. Pinning the chart to the image's digest: the chart's templates take a
  tag, and changing them is a change to the chart's interface.

## R3. Link-time optimization, in the published build only

- **Measured** (agent container, Linux arm64, no cache, `bazel build //projects/heptapedal:image`):

| | as today | `lto=fat`, `codegen_units=1` |
|---|---|---|
| Time | 259 s | 398 s |
| `hepta` | 40.5 MB | 25.5 MB |
| `hepta-agent-auth` | 14.8 MB | 10.7 MB |
| `sqlx` | 6.6 MB | 4.5 MB |
| The site's wasm, after `wasm-opt` | 2.01 MB | 2.29 MB |

- **Decision** (the maintainer's): a `release` configuration in `.bazelrc` sets rules_rust's `lto`
  and `codegen_units`; only the publishing workflows use it. They run `image_test` with it before
  pushing, so what is published was checked, even though pull requests check the build without it.
- The wasm gets larger with these settings. The transition that builds the browser half sets both
  back to their defaults, so the site is the same in every build. Checked: with `--config=release`
  the site's wasm has the same name (the hash of its contents) as without, the three programs have
  the sizes above, and `image_test` passes (285 s without a cache).
- **Rejected**: everywhere (pull requests' CI is close to 10 minutes already; a one-line change
  would relink everything with full optimization); nowhere.
- Effect on speed: not measured.

## R4. Refusing to replace a release, and reruns

- The order is image, chart, release page. The run looks at what exists first (`docker manifest
  inspect`, `helm show chart`, `gh release view`) and does only what is missing: an image that
  exists is not pushed again, a chart that exists is neither built nor pushed. If the chart and the
  page both exist, the run fails: the release is complete. So a failed release can be started
  again, and a finished one cannot be replaced.
- A lookup that fails for another reason than "not there" (the registry is down) reads as "not
  there"; the push that follows then fails for the same reason.
- The tagged commit must be on `main`, so that only what was merged is released.
- Development versions carry the commit; pushing the same commit again replaces like with like.
- Concurrency: development runs cancel older ones; a release run is never cancelled.

## R5. Permissions and the environment

- `heptapedal-publish.yml`: `on: push` to `main` with path filters, and manual start;
  `permissions: contents: read, packages: write`.
- `heptapedal-release.yml`: `on: push` of tags `heptapedal/v*`; `contents: write` (the release
  page), `packages: write`.
- Both jobs name the environment `heptapedal-publish`. The maintainer creates it and limits it to
  `main` and tags `heptapedal/v*` (Settings → Environments). Without that step GitHub creates the
  environment unrestricted on first use and the workflows still run.
- What the environment does and does not do: it stops these jobs from running for another branch or
  tag. It does not stop someone with push access from adding another workflow that asks for
  `packages: write`; forks cannot (their token is read-only), and agents cannot push workflow
  files. With no stored secret there is nothing else to guard; the constitution asks for the
  environment and it is where a secret would go.
- The release page is made with `gh release create --generate-notes`.
- Changed in review: the release job checks that the tagged commit is on `main` before it runs any
  file from the checkout. The checkout is the tagged commit, so `version.sh` from an unmerged commit
  used to run first, in a job that can write releases and packages. Both workflows also check out
  with `persist-credentials: false`, so that scripts do not find the token in git's settings; the
  repository is public, so `git fetch` and `git ls-remote` need none.
- What that does not close: for a tag, GitHub runs the workflow file as it is in the tagged commit.
  Commits of this change's branch hold the release workflow with the old order, and stay in the
  history after the merge. Someone who can push branches and tags can build on one of them without
  touching a workflow file. No rule in the repository restricts creating tags. Closing it takes a
  setting outside the files, such as an environment for releases that waits for a person's approval.
  Left open, the maintainer's decision: a release here publishes an image and a chart and does not
  reach production by itself, so an approval on every release is not worth its cost.

## R6. Tools on the runner

- `helm`, `docker` and `gh` come with GitHub's runner image and are not pinned here. They package
  and upload; what goes into the artifacts is decided by Bazel and the tested scripts.
- **Rejected for now**: pinning `helm` in `.mise.toml` and installing it in the workflow: one more
  download per run for a tool whose output format is stable. Can be added if a runner update breaks
  a run.

## R7. Cache and time

- The publishing run restores `main`'s build cache and saves none of its own. The optimized link is
  redone in full on every run whatever the cache holds; the rest mostly comes from the cache.
- Expected from the measurements: 8 to 12 minutes on a runner. Measured after the merge (an issue);
  if it is over 15 minutes (SC-001), a cache of its own is the first thing to try.

## R8. The local cluster's option for published artifacts

- `APP_CHART` becomes `oci://ghcr.io/shogotsuneto/monorepo-public/charts/heptapedal-app` and
  `APP_CHART_VERSION` defaults to `0.0.0-main`, in the Makefile and in `helmfile.yaml.gotmpl`.
- The embeddings option is unchanged and keeps the source's packages.
- Until the first publication from `main`, `APP=remote` has nothing to fetch under the new name.

## R9. The TLS check

- Since part 1, `sqlx` connects with rustls and the system's certificates instead of OpenSSL. The
  image's own `sqlx` command uses the same library and the image's certificates, so running it
  against the real database from the locally built image checks what matters, before the merge:
  `docker load` the archive `make images` writes, then `sqlx migrate info`, which connects and
  lists, and changes nothing.
- The connection must really use TLS: the library's default (`prefer`) falls back to an unencrypted
  connection without saying so. The block sets `PGSSLMODE=require`, which the library reads
  (`sqlx-postgres` 0.8.6, `options/mod.rs`); `sslmode` in the address wins over it.
- The address is a secret and stays in the maintainer's shell; the block passes the variable by
  name. The maintainer reports "connected" or the error message, not the address.
- Changed while implementing (the maintainer's request): the real database is reachable only from
  inside the production cluster. Taking the locally built image there would need a registry, which
  is what this change is about to add. So the block starts a temporary pod in the application's
  namespace that passes TCP on to the database (`socat`), forwards it to the host with
  `kubectl port-forward`, and removes both at the end. TLS is still end to end between the image's
  `sqlx` and the database: the pod sees only the encrypted bytes.
  - The address is used unchanged: the container maps its host name to the host (`--add-host
    …:host-gateway`) and the forward listens on the database's own port, so the name sent in the
    TLS handshake is the real one. Rewriting the address to `localhost` was rejected: it changes
    that name, which some hosted databases route by, and it means editing a secret string.
  - The host and port are parsed from the variable in the block and written into the pod's
    definition, in a cluster that already holds the address as a Secret; they are not printed.
    Rejected: having the pod read the Secret itself, which needs a shell in the proxy image and
    still leaves the host needing the address for `sqlx`.
  - The proxy image (`alpine/socat`) is not pinned: it runs once, by hand, and sees only
    ciphertext. `require` encrypts but does not verify the server's certificate.
  - Checked in the container with stand-ins for `kubectl`, `docker` and `make` (the order of the
    commands, the parsing with and without a port, the cleanup on success and on failure). The
    real run is the maintainer's.
- Result (2026-12-20, the maintainer, on macOS against the production cluster): the image's `sqlx`
  connected with `PGSSLMODE=require` and listed five migrations, all installed; the block printed
  `ok: connected over TLS`. SC-006 is met.
