# Local Kubernetes (Kind)

A production-like local environment on [Kind](https://kind.sigs.k8s.io)
(Kubernetes-in-Docker), since production targets Kubernetes. This directory is
**declarative**: the only imperative step is `kind create cluster`, and even its
input is a config file — everything in-cluster is a set of Helm releases applied
with [helmfile](https://helmfile.readthedocs.io).

> The app's image is built by the repository's Bazel build (`//projects/heptapedal:image`);
> nothing is published from this repository yet. `APP=remote` uses an image published
> earlier by the repository this project was imported from
> ([below](#trying-the-ghcr-published-dev-artifacts-appremote--embeddingsremote)).

Production packages the app as a Helm chart and deploys it with **Argo CD**;
locally we apply the *same* charts + values with helmfile (the lightweight
applier), so there's one chart set shared across local and prod rather than two
parallel definitions.

This brings up the whole stack: a Kind cluster; ingress-nginx as the single
same-origin entry (the Kubernetes form of issue #11's "nginx front"); an
in-cluster pgvector Postgres and the embeddings server (TEI); and the app itself
(the `hepta` server) behind the Ingress, with a Job that applies the migrations.
Reach it at **http://localhost:8088**.

## Layout

```
deploy/
  kind/cluster.yaml             # cluster topology (control-plane + workers, host :8088/:8443 → ingress)
  helmfile.yaml.gotmpl           # in-cluster releases (default / remote envs — app from local chart vs GHCR OCI chart)
  values/
    ingress-nginx.local.yaml    # Kind overrides for the ingress-nginx chart
    metrics-server.local.yaml   # Kind override for metrics-server (insecure kubelet TLS)
  charts/
    postgres/                   # local chart: pgvector Postgres (parity with docker-compose)
    heptapedal-embeddings/      # TEI, using the model-baked image (published to GHCR as charts/heptapedal-embeddings)
    app-secret/                 # local chart: the app's Secret (DATABASE_URL + Supabase), and agent-auth's with OAUTH=on
    gateway/                    # local chart: Gateway API objects for ROUTING=gateway (GatewayClass + Gateway + Envoy Gateway EnvoyProxy)
    heptapedal-app/             # the hepta server + Ingress (local) / HTTPRoute (prod Gateway API) + migrate Job, and agent-auth with oauth.enabled (published to GHCR as charts/heptapedal-app)
  builder/Dockerfile            # macOS only: the Linux container Bazel runs in to build the app image
  build-image.sh                # builds the app image with Bazel and writes its archive (called by the Makefile)
  Makefile                      # the imperative seam: idempotent up / down / images / status
```

The images are built and loaded into the cluster by `make images`: the embeddings
image from `docker/embeddings/Dockerfile` (model baked in; shared with
docker-compose), the app image by Bazel (`//projects/heptapedal:image`, the same
server, site and migrations the tests use). On Linux `make` calls Bazel directly.
On macOS it runs the same build inside a Linux container (`builder/Dockerfile`),
because Bazel on macOS produces macOS programs; Bazel's cache lives on the Docker
volume `heptapedal-bazel-cache`, so only the first build is long. Remove the
volume (`docker volume rm heptapedal-bazel-cache`) to start clean.

After a code change, `make images` builds and loads the new image and restarts the
app's deployments. Migrations run when the chart is applied (`make baseline`).

## Prerequisites

- [Docker](https://www.docker.com/) running (Kind nodes are containers; on macOS
  the app image is also built in one). On Linux, the repository's Bazel
  (`bazelisk`, see the root `.mise.toml`) builds the app image directly.
- [`kind`](https://kind.sigs.k8s.io/docs/user/quick-start/#installation) and
  [`kubectl`](https://kubernetes.io/docs/tasks/tools/) on `PATH`
  (`brew install kind kubectl`).
- [`helm`](https://helm.sh) + [`helmfile`](https://helmfile.readthedocs.io) and
  the [helm-diff](https://github.com/databus23/helm-diff) plugin (which
  `helmfile apply` uses):

  ```bash
  brew install helm helmfile
  # On Helm 4, append --verify=false (the plugin isn't signed for Helm 4's
  # new plugin verification); on Helm 3 omit it.
  helm plugin install https://github.com/databus23/helm-diff --verify=false
  ```
- **Supabase config in your environment** — `SUPABASE_URL` and
  `SUPABASE_PUBLISHABLE_KEY` (the same ones the local server uses; see the project's
  README and `.envrc.example`). The `app-secret` release reads them from the
  environment at apply time and never stores them in git, so `direnv allow` (or
  `source .envrc`) before `make cluster-up`; without them it fails fast.

## Usage

```bash
cd deploy
make cluster-up      # create the cluster (if absent) + build/load images + apply the baseline
make cluster-status  # nodes + app/ingress pods
make cluster-down    # delete the cluster

open http://localhost:8088      # the app (redirects to /login)
```

`make` targets are idempotent and pin every `kubectl` call to the
`kind-hepta-local` context, so they never touch your other clusters. The first
`cluster-up` is slow: it builds the embeddings image (downloads the model,
~470 MB) and the app image (a full optimized build with Bazel) — both cached
thereafter.

## Postgres (dev database)

`make cluster-up` also installs an in-cluster pgvector Postgres (the `postgres`
release, in the `hepta` namespace) — the Kubernetes parity of the docker-compose
dev DB. Its `init.sql` installs the `vector` / `pgcrypto` / `pg_trgm` extensions
and creates `app_user`, exactly as `docker/init.sql` does. It is reachable
in-cluster at `postgres.hepta.svc:5432`; from the host, port-forward it:

```bash
kubectl --context kind-hepta-local -n hepta port-forward svc/postgres 5432:5432
psql postgresql://app_user:app_password@localhost:5432/hepta
```

Dev credentials (superuser `postgres` / `password`, app `app_user` /
`app_password`, database `hepta`) live in `charts/postgres/values.yaml` and
`charts/postgres/files/init.sql` — fine for a local cluster; a real deployment
would use a managed Postgres rather than this release.

## Embeddings (TEI)

The `embeddings` release runs [Text Embeddings Inference](https://github.com/huggingface/text-embeddings-inference)
in the `hepta` namespace, serving `intfloat/multilingual-e5-small`. It uses the
**model-baked image** (`docker/embeddings/Dockerfile`), so the pod starts with no
download and works offline — the same image docker-compose builds. `make images`
(run by `cluster-up`) builds it and `kind load`s it onto the nodes; the chart
pulls `IfNotPresent`, never from a registry. Reachable in-cluster at
`embeddings.hepta.svc:80`; from the host:

```bash
kubectl --context kind-hepta-local -n hepta port-forward svc/embeddings 8080:80
curl -s http://localhost:8080/embed -H 'Content-Type: application/json' \
  -d '{"inputs": "Tell me about a time you led a team."}' | jq '.[0] | length'   # 384
```

TEI's CPU image is x86_64-only, so on Apple Silicon it runs under emulation in
the Kind nodes. That makes model-load memory large and spiky, so the chart sets
no memory **limit** (a hard limit OOMKills it at startup); add one back on a
native amd64 cluster. (`kubectl top` below shows it sitting around 3 Gi under
emulation — which is why a 1–2 Gi limit can't hold it.)

## App

The `app` release runs the `hepta` server (Leptos SSR + `/api` + `/mcp`) in the
`hepta` namespace, from the image Bazel builds (`//projects/heptapedal:image` —
native arch, so no emulation). The **Ingress** routes every
path to it (issue #11's single same-origin entry), and the app self-serves the
static bundle; splitting `/pkg/*` to a dedicated front is the later #11 step.

- **Schema**: a Helm pre-install/pre-upgrade hook Job runs `sqlx migrate run`
  (the image ships sqlx-cli + the migrations) before the app rolls out. It's
  idempotent, and `needs:` ordering brings Postgres up first.
- **Config**: `HEPTA_EMBEDDER_URL` → `embeddings:80` and
  `HEPTA_COOKIE_SECURE=false` (plain http) as plain env; `DATABASE_URL` +
  Supabase come from a **Secret the app chart only consumes by name**
  (`secretName`, default `app-secrets`), never creates. Two per-deployment env
  values are empty by default and set by the deployment: `emailRedirectBase`
  (the app's public origin for confirmation/reset email links; empty → Supabase
  Site URL) and `mcpAllowedHosts` (the deployment's hostname(s) for the `/mcp`
  `Host` check; empty → rmcp loopback defaults). The local Kind stack fills the
  first via the helmfile; both are documented on the chart's `values.yaml`.
- **Secret provenance is decoupled**: locally the `app-secret` chart creates it
  (declarative via helmfile, Supabase from your env); in production the same-named
  Secret comes from Sealed Secrets / External Secrets Operator / … instead, and
  the app chart is unchanged. Because the Secret is a separate release applied
  first (`needs:`), it exists before the app's pre-install migrate hook runs.

Open http://localhost:8088 — unauthenticated requests redirect to `/login`.
Sign in / sign up against your Supabase project just like the local server.

### Gateway API routing (`ROUTING=gateway`)

Production has no Ingress controller — it routes with the **Gateway API** (a
Cilium Gateway). The app chart carries both an Ingress and an HTTPRoute
(independently switchable); locally you can exercise the HTTPRoute path instead
of the Ingress with `ROUTING=gateway`:

```bash
make cluster-up ROUTING=gateway      # or, on a running cluster:
make baseline   ROUTING=gateway      # helmfile swaps the releases in place
open http://localhost:8088           # same URL
```

In this mode helmfile skips ingress-nginx and instead installs **Envoy Gateway**
(the Gateway API standard-channel CRDs + controller) plus the local `gateway`
chart, and points the app at its HTTPRoute (`ingress.enabled=false` /
`httpRoute.enabled=true`). The `gateway` chart synthesizes, locally, the shared
Gateway that production manages outside the app chart: a `gateway` namespace
holding a Gateway named `heptapedal` that accepts routes from any namespace, so
the app's `httpRoute.parentRefs` resolve the same way local and prod. The URL is
unchanged — Envoy binds the ingress-ready node's `:80`, which Kind already
forwards host `:8088` into, so no cluster recreation is needed. Switch back with
`make baseline ROUTING=ingress` (helmfile uninstalls Envoy Gateway and restores
ingress-nginx).

Notes: our resources use only **standard-channel** Gateway API `…/v1` types
(HTTPRoute / Gateway — the same ones prod runs at v1.2.1 standard). The CRDs
themselves come from Envoy Gateway, which bundles the *experimental-channel
superset* (there's no toggle for the standard set) — a superset of
what we use, so local is representative even though the installed CRDs are the
wider bundle. The local Gateway is **plain http** (no TLS/cert-manager;
production terminates TLS at its Gateway). Inspect it with
`make cluster-status ROUTING=gateway`, `kubectl -n gateway get gateway`, and
`kubectl -n hepta get httproute`.

### OAuth for `/mcp` (`OAUTH=on`)

OAuth for `/mcp` (issue #84, [docs/agent-oauth.md](../docs/agent-oauth.md)) is
off by default. `OAUTH=on` turns it on: the app chart then also runs the agent
authorization server (`agent-auth`, from the same image) with its migrate Job,
and the `app-secret` release creates its Secret (`agent-auth-secrets`: its own
database URL, plus the signing key read from `AGENT_AUTH_SIGNING_KEY` in your
environment). Its database and role come from the postgres chart's `init.sql`;
on a volume created before that, add them by hand as `.envrc.example` shows.

```bash
export AGENT_AUTH_SIGNING_KEY="$(cat .secrets/agent-auth-signing.pem)"   # see .envrc.example
make baseline OAUTH=on
curl -s http://localhost:8088/.well-known/oauth-authorization-server | jq .issuer
```

Locally the issuer shares the app's origin (`http://localhost:8088`): agent-auth's
route claims only its four public paths (`/.well-known/oauth-authorization-server`,
`/.well-known/jwks.json`, `/authorize`, `/token`), so both fit behind the one
host port. In production it has a host of its own (`oauth.issuer`). Either way
the app reaches agent-auth's consent and grants APIs over the in-cluster Service,
never the public route. ChatGPT can't reach a local cluster, so this is for
checking the deployment shape; the consent page is previewed as in
docs/agent-oauth.md.

### Trying the GHCR-published dev artifacts (`APP=remote` / `EMBEDDINGS=remote`)

The workflows named here and under "Cutting a release" ran in the repository this
project was imported from. The links show them as imported; they do not run here.

The default flow above builds everything locally. To instead smoke-test what the
publish workflows pushed to GHCR, flip either component to `remote` — they're
independent, so you can do one or both:

- **`APP=remote`** — the app comes from the OCI chart
  `oci://ghcr.io/shogotsuneto/charts/heptapedal-app` (published by
  [`App dev publish`](https://github.com/shogotsuneto/monorepo-public/blob/20ff3980575db4aad8343727a9c3474898dfa65bc7c661bfa09bef8cf908bb01/projects/heptapedal/.github/workflows/app-publish.yml)), which already pins
  its matching `heptapedal-app` dev image and keeps the local-oriented defaults
  (`embeddings:80`, `app-secrets`, `cookieSecure:false`), so no value overrides
  are needed.
- **`EMBEDDINGS=remote`** — the embeddings pod comes from the OCI chart
  `oci://ghcr.io/shogotsuneto/charts/heptapedal-embeddings` (published by
  [`Embeddings image + chart`](https://github.com/shogotsuneto/monorepo-public/blob/20ff3980575db4aad8343727a9c3474898dfa65bc7c661bfa09bef8cf908bb01/projects/heptapedal/.github/workflows/embeddings-image.yml)), which
  likewise pins its matching `heptapedal-embeddings` image and keeps its
  local-oriented defaults — same shape as `APP=remote`.

The packages are **private**, so export GHCR credentials first (a GitHub username
+ a personal access token with the `read:packages` scope — a default `gh auth
token` does *not* carry it), the same way you already export the Supabase vars:

```bash
export GHCR_USERNAME=<github-username>
export GHCR_TOKEN=<PAT-with-read:packages>

make cluster-up APP=remote EMBEDDINGS=remote     # fresh cluster, both remote
make baseline   APP=remote                       # re-point just the app on a running one

# Pin specific builds instead of the moving pointers:
make baseline APP=remote        APP_CHART_VERSION=0.1.0-dev.<sha>
make baseline EMBEDDINGS=remote EMBEDDINGS_CHART_VERSION=0.1.0-dev.<sha>
```

Everything else — postgres, the `app-secret` release, ingress — is unchanged, and
the *local* build of whatever is `remote` is skipped. Switch back with a plain
`make baseline` (rebuild local images first with `make images` if you never have).

**Images are side-loaded, not pulled by the node — the same trick the embeddings
image already used locally.** The published images are `linux/amd64`, so on an
Apple Silicon Kind cluster (arm64 nodes) a node registry pull fails at manifest
selection (`no match for platform`) *before* emulation can help. So instead
`make … =remote` does, on the host, `docker pull --platform=linux/amd64` the exact
image and `kind load`s it onto the nodes; the chart's `pullPolicy: IfNotPresent`
then uses that local copy, and the amd64 binary runs under the Docker VM's qemu
emulation (slower, but it runs). For both, the ref is read straight from the
published chart's values, so it matches `APP_CHART_VERSION` /
`EMBEDDINGS_CHART_VERSION`.

The host logins use the same two env vars (nothing is made public): any `remote`
runs `helm registry login` (for a private OCI chart) and `docker login` (for the
amd64 images), failing fast if the vars aren't set. Override the charts with
`APP_CHART` / `APP_CHART_VERSION` / `EMBEDDINGS_CHART` / `EMBEDDINGS_CHART_VERSION`,
or the registry with `GHCR_REGISTRY`.

> On a **native amd64** cluster the emulation and side-load are unnecessary — the
> node can pull the image directly; you'd give it registry credentials
> (`imagePullSecrets` / a node pull secret) instead. This local flow targets the
> Apple Silicon dev machine.

### Cutting a release (immutable SemVer)

> No release is made from this repository yet. This describes how the source
> repository did it. Tags here will be `heptapedal/vX.Y.Z`.

The `*-dev` artifacts above move with `main`. A **release** is an immutable
SemVer version, cut from a git tag — the app and embeddings release on their own
tag namespaces (independent lifecycles):

```bash
# App: image + chart at 1.2.3 (also image 1.2 + latest), and a GitHub Release.
git tag v1.2.3 && git push origin v1.2.3

# Embeddings (changes rarely — only when the model / TEI base moves):
git tag embeddings-v1.0.0 && git push origin embeddings-v1.0.0
```

The tag is the source of truth for the version
([`App release`](https://github.com/shogotsuneto/monorepo-public/blob/20ff3980575db4aad8343727a9c3474898dfa65bc7c661bfa09bef8cf908bb01/projects/heptapedal/.github/workflows/app-release.yml) /
[`Embeddings release`](https://github.com/shogotsuneto/monorepo-public/blob/20ff3980575db4aad8343727a9c3474898dfa65bc7c661bfa09bef8cf908bb01/projects/heptapedal/.github/workflows/embeddings-release.yml)). The tag's
`X.Y.Z` must equal the chart's committed `version:` — a mismatch fails the run,
so the tag can never drift from the repo. The scheme ties together:

- The committed `Chart.yaml version:` names the **next** release you're working
  toward, so `main` dev builds are `<ver>-dev.<sha>` — prereleases sorting just
  below it.
- Tagging `v<ver>` publishes the immutable `<ver>` (the run refuses to overwrite
  an image or chart that already exists at that version).
- **After** a final release, the release workflow's `bump` job opens a PR raising
  `Chart.yaml version:` to the **next patch**, so dev builds resume as prereleases
  of *that* (the post-release version bump, automated so it isn't forgotten).
  Review and merge it — or, if the next release is a minor/major, edit the version
  in that PR before merging. (Prereleases like `v1.2.3-rc.1` don't open a bump PR;
  you're still working toward the same version.)

Consume a released chart the same way as a dev one, pinning the SemVer:

```bash
make baseline APP=remote        APP_CHART_VERSION=1.2.3
make baseline EMBEDDINGS=remote EMBEDDINGS_CHART_VERSION=1.0.0
```

## Resource usage (metrics-server)

[metrics-server](https://github.com/kubernetes-sigs/metrics-server) runs in
`kube-system` so `kubectl top` works:

```bash
kubectl --context kind-hepta-local top nodes
kubectl --context kind-hepta-local top pods -n hepta      # postgres + embeddings
```

On Kind it needs `--kubelet-insecure-tls` (the kubelet's serving cert is
self-signed); that's set in `values/metrics-server.local.yaml`. Metrics take
~15–30 s to populate after a fresh install.

## Pinned versions

Pinned for reproducibility; bump them deliberately:

- **Kubernetes / node image** — `kindest/node:` tag in `kind/cluster.yaml`. For
  an exact pin, append the `@sha256:` digest from the matching
  [kind release](https://github.com/kubernetes-sigs/kind/releases).
- **ingress-nginx** — the chart `version:` in `helmfile.yaml.gotmpl`. Current release:
  [kubernetes/ingress-nginx releases](https://github.com/kubernetes/ingress-nginx/releases)
  (the `ingress-nginx-X.Y.Z` chart tag).
- **metrics-server** — the chart `version:` in `helmfile.yaml.gotmpl`. Current release:
  [metrics-server releases](https://github.com/kubernetes-sigs/metrics-server/releases).
- **Postgres image** — `image.tag` in `charts/postgres/values.yaml`
  (`pgvector/pgvector:pg17`), kept in step with `docker-compose.yaml`.
- **Embeddings** — the TEI base image and model in
  `docker/embeddings/Dockerfile` (`TEI_IMAGE` / `MODEL_ID` build args). Pin
  `TEI_IMAGE` to a released tag for reproducible builds.
- **App** — the base image (`gcr.io/distroless/cc-debian13`, by digest) and the
  `sqlx` command's version are pinned in the repository's root (`MODULE.bazel`,
  `Cargo.toml`); the builder container for macOS in `builder/Dockerfile`.
