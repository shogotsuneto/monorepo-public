# Local Kubernetes (Kind)

A production-like local environment on [Kind](https://kind.sigs.k8s.io)
(Kubernetes-in-Docker), since production targets Kubernetes. This directory is
**declarative**: the only imperative step is `kind create cluster`, and even its
input is a config file — everything in-cluster is a set of Helm releases applied
with [helmfile](https://helmfile.readthedocs.io).

> The app's image is built by the repository's Bazel build (`//projects/heptapedal:image`) and
> published, with its chart, from `main` and from release tags
> ([below](#how-the-app-is-published)). The embeddings image is not published from this repository
> yet; `EMBEDDINGS=remote` uses what the repository this project was imported from published.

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
    heptapedal-app/             # the hepta server + Ingress (local) / HTTPRoute (prod Gateway API) + migrate Job, agent-auth with oauth.enabled, the Next frontend with web.enabled (published as monorepo-public/charts/heptapedal-app)
  builder/Dockerfile            # macOS only: the Linux container Bazel runs in to build the app image
  build-image.sh                # builds the app image with Bazel and writes its archive (called by the Makefile)
  publish/                      # what the publishing workflows decide, as tested scripts: versions from tags, the chart as published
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
path but `/v1` to it (issue #11's single same-origin entry), and the app self-serves the
static bundle; splitting `/pkg/*` to a dedicated front is the later #11 step.

- **`/v1` is not routed**: the core's JSON API is for the Next frontend's server,
  inside the cluster. The Ingress sends `/v1` and `/v1/…` to `app-no-route`, a
  Service with no pods (ingress-nginx answers 503); the HTTPRoute has a `/v1`
  rule with no backend. Inside the cluster `http://app/v1/…` answers as before
  ([spec 021, research R5](../../../specs/021-heptapedal-web-deploy/research.md)).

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

### The Next frontend (`WEB=on`)

The Next frontend ([`../web/`](../web/README.md)) is off by default. `WEB=on`
builds its image (`//projects/heptapedal/web:image`, in the same Bazel run as the
app's, on macOS in the same builder container), loads it as `heptapedal/web:local`,
and turns on the app chart's frontend part (`web.enabled`, `web.host:
web.localhost`). It then serves on a host of its own, beside the Leptos UI:

```bash
make cluster-up WEB=on                  # or, on a running cluster: make baseline WEB=on
open http://web.localhost:8088/browse   # the Next frontend; http://localhost:8088 stays Leptos
```

Browsers resolve `*.localhost` to this machine; for `curl`, add
`-H 'Host: web.localhost'` to `http://localhost:8088`. Works with either `ROUTING`;
not with `APP=remote` yet (refused: the published frontend image would need
side-loading). Its server calls the core over the in-cluster Service
(`http://app:80`) and reads `SUPABASE_URL` and `SUPABASE_PUBLISHABLE_KEY` from the
app's Secret; it has no bot check on sign-in yet, so it is not for a deployment
reachable from outside
([issue 42](https://github.com/shogotsuneto/monorepo-public/issues/42)). What the
chart renders is checked by `bazel test //projects/heptapedal:chart_test`
([contracts/chart.md](../../../specs/021-heptapedal-web-deploy/contracts/chart.md)).

### Trying the published artifacts (`APP=remote` / `EMBEDDINGS=remote`)

The default flow above builds everything locally. To instead try what was published to GitHub's
container registry, flip either component to `remote` — they're independent, so you can do one or
both:

- **`APP=remote`** — the app comes from the chart this repository publishes,
  `oci://ghcr.io/shogotsuneto/monorepo-public/charts/heptapedal-app`
  ([how it is published](#how-the-app-is-published)). The chart points at the image published with
  it and keeps the local-oriented defaults (`embeddings:80`, `app-secrets`, `cookieSecure:false`),
  so no value overrides are needed. The default version is `0.0.0-main`, which follows `main`.
- **`EMBEDDINGS=remote`** — the embeddings pod comes from
  `oci://ghcr.io/shogotsuneto/charts/heptapedal-embeddings`, published by the repository this
  project was imported from. Embeddings are not published from this repository yet.

The packages are **private**, so export credentials first (a GitHub username + a personal access
token with the `read:packages` scope — a default `gh auth token` does *not* carry it), the same way
you already export the Supabase vars:

```bash
export GHCR_USERNAME=<github-username>
export GHCR_TOKEN=<PAT-with-read:packages>

make cluster-up APP=remote EMBEDDINGS=remote     # fresh cluster, both remote
make baseline   APP=remote                       # re-point just the app on a running one

# Pin a build or a release instead of the moving version:
make baseline APP=remote        APP_CHART_VERSION=0.3.8-dev.g<commit>
make baseline APP=remote        APP_CHART_VERSION=0.3.7
make baseline EMBEDDINGS=remote EMBEDDINGS_CHART_VERSION=0.2.1-dev.<sha>
```

Everything else — postgres, the `app-secret` release, ingress — is unchanged, and
the *local* build of whatever is `remote` is skipped. Switch back with a plain
`make baseline` (rebuild local images first with `make images` if you never have).

**Images are side-loaded, not pulled by the node.** The published images are `linux/amd64`, so on an
Apple Silicon Kind cluster (arm64 nodes) a node registry pull fails at manifest
selection (`no match for platform`) *before* emulation can help. So instead
`make … =remote` does, on the host, `docker pull --platform=linux/amd64` the exact
image and `kind load`s it onto the nodes; the chart's `pullPolicy: IfNotPresent`
then uses that local copy, and the amd64 binary runs under the Docker VM's qemu
emulation (slower, but it runs). For both, the ref is read straight from the
published chart's values, so it matches `APP_CHART_VERSION` /
`EMBEDDINGS_CHART_VERSION`.

The host logins use the same two env vars: any `remote`
runs `helm registry login` (for a private OCI chart) and `docker login` (for the
amd64 images), failing fast if the vars aren't set. Override the charts with
`APP_CHART` / `APP_CHART_VERSION` / `EMBEDDINGS_CHART` / `EMBEDDINGS_CHART_VERSION`,
or the registry with `GHCR_REGISTRY`.

> On a **native amd64** cluster the emulation and side-load are unnecessary — the
> node can pull the image directly; you'd give it registry credentials
> (`imagePullSecrets` / a node pull secret) instead. This local flow targets the
> Apple Silicon dev machine.

### How the app is published

Two workflows publish the app's images and chart
([what and under which names](../../../specs/016-heptapedal-publish/contracts/publishing.md); the
frontend's image, [spec 021](../../../specs/021-heptapedal-web-deploy/contracts/publishing.md)).
Nothing a pull request starts can publish.

| When | Images `…/monorepo-public/heptapedal-app`, `…/heptapedal-web` | Chart `…/monorepo-public/charts/heptapedal-app` |
|---|---|---|
| A merge to `main` that changes the app ([`heptapedal-publish.yml`](../../../.github/workflows/heptapedal-publish.yml)) | `sha-<commit>`, and `main` (moves) | `<next>-dev.g<commit>`, and `0.0.0-main` (moves) |
| A tag `heptapedal/vX.Y.Z` ([`heptapedal-release.yml`](../../../.github/workflows/heptapedal-release.yml)) | `X.Y.Z` | `X.Y.Z` |

- The images are `//projects/heptapedal:image` and `//projects/heptapedal/web:image`, built with
  `--config=release` (link-time optimization for the server programs) and checked by their
  `image_test` in the same run before they are pushed.
- A chart always points at the images of its own run, by a tag that does not move. It names the
  frontend's image but leaves the frontend off (`web.enabled: false`).
- `<next>` is the patch after the highest release tag: after `heptapedal/v0.3.7`, builds are
  `0.3.8-dev.g<commit>`. Before the first release it is the chart's committed `version:` (0.3.7).
  The rules are in [`publish/version.sh`](publish/version.sh), with tests.
- The workflows use the token GitHub gives each run; there is no stored secret. Both jobs name the
  environment `heptapedal-publish`, which the repository's settings limit to `main` and the release
  tags.

### Cutting a release

A release is one tag on a commit of `main`:

```bash
git fetch origin
git tag heptapedal/v0.3.7 origin/main && git push origin heptapedal/v0.3.7
```

- The tag is the version. There is no version to edit before or after: the chart's committed
  `version:` is what the local cluster shows, and the floor for development versions. To work
  toward `0.4.0` instead of the next patch, tag `heptapedal/v0.4.0` when it is ready; to have
  development versions say `0.4.0-dev` before that, raise the committed `version:` in a pull request.
- A pre-release, `heptapedal/v0.4.0-rc.1`, is published the same way and marked as one; it does not
  change what development versions are called.
- A release is not replaced. Starting the run again for a version that is complete fails without
  publishing; a run that failed half-way can be started again and finishes what is missing.
- The tagged commit must be on `main`; a tag elsewhere publishes nothing.
- The embeddings image and chart are not released from here yet.

Use a released chart like any other version:

```bash
make baseline APP=remote APP_CHART_VERSION=0.3.7
```

### Trying the image against a real database

The image's `sqlx` command connects with the same library and certificates as the server. This
block shows that the locally built image can reach a database over TLS, when the database is only
reachable from inside a cluster you have `kubectl` access to. It changes nothing in the database
(it lists the migrations), and the image is not taken to the cluster: a temporary pod in the
namespace (`hepta`, or `NAMESPACE`) passes the connection on, `kubectl port-forward` brings it to
this machine, and both are removed at the end.

It needs Docker Desktop, `kubectl` pointing at that cluster, and the database's address exported as
`DATABASE_URL` in your shell (for example from the application's Secret:
`export DATABASE_URL="$(kubectl -n hepta get secret app-secrets -o jsonpath='{.data.DATABASE_URL}' | base64 -d)"`).
The address is not printed; its host and port are written into the temporary pod's definition in
the cluster.

```bash
bash <<'EOF'
# 1. Settings: the address must be exported; the namespace defaults to hepta.
set -eu
: "${DATABASE_URL:?export DATABASE_URL first}"
ns=${NAMESPACE:-hepta}
cd "$(git rev-parse --show-toplevel)/projects/heptapedal/deploy"

# 2. Take the database's host and port out of the address (user:password@host:port/db?...),
#    without printing them, and stop if this machine already uses that port.
rest=${DATABASE_URL#*://}; authority=${rest%%[/?]*}; hostport=${authority##*@}
host=${hostport%%:*}; port=5432
case $hostport in *:*) port=${hostport##*:} ;; esac
if (exec 3<>"/dev/tcp/127.0.0.1/$port") 2>/dev/null; then
  echo "FAIL: something on this machine already listens on the database's port; stop it first"; exit 1
fi

# 3. Whatever happens next, stop the port-forward and delete the pod on the way out.
pod=tls-check-$$; pf=
cleanup() {
  [ -z "$pf" ] || kill "$pf" 2>/dev/null || true
  kubectl -n "$ns" delete pod "$pod" --ignore-not-found --wait=false >/dev/null 2>&1 || true
}
trap cleanup EXIT

# 4. Build the image here and load it into Docker as heptapedal/app:local.
make app-archive && docker load -i .out/app.tar

# 5. Start a pod in the cluster that only passes bytes on to the database (TLS stays between
#    sqlx and the database), and wait until it runs.
kubectl -n "$ns" create -f - <<YAML
apiVersion: v1
kind: Pod
metadata:
  name: $pod
spec:
  restartPolicy: Never
  securityContext:
    runAsNonRoot: true
    runAsUser: 65534
    seccompProfile: {type: RuntimeDefault}
  containers:
    - name: proxy
      image: ${PROXY_IMAGE:-alpine/socat}
      args: ["TCP-LISTEN:5432,fork,reuseaddr", "TCP:$host:$port"]
      securityContext:
        allowPrivilegeEscalation: false
        capabilities: {drop: [ALL]}
YAML
kubectl -n "$ns" wait --for=condition=Ready "pod/$pod" --timeout=120s
# 6. Forward the database's port on this machine to the pod, and wait until it answers.
kubectl -n "$ns" port-forward "pod/$pod" "$port:5432" >/dev/null &
pf=$!
n=0
until (exec 3<>"/dev/tcp/127.0.0.1/$port") 2>/dev/null; do
  n=$((n + 1)); [ "$n" -lt 20 ] || { echo "FAIL: the port-forward did not start"; exit 1; }
  sleep 1
done

# 7. Run the image's sqlx, which must connect over TLS; it only lists the migrations. The address
#    is used as it is: inside the container its host name points at this machine.
if docker run --rm --add-host "$host:host-gateway" -e DATABASE_URL -e PGSSLMODE=require \
     heptapedal/app:local sqlx migrate info --source /app/migrations; then
  echo "ok: connected over TLS"
else
  echo "FAIL: see the message above"; exit 1
fi
EOF
```

It lists the migrations as installed or pending and ends with `ok`. `PGSSLMODE=require` makes the
connection fail instead of falling back to an unencrypted one; a setting in the address itself wins
over it. The proxy image is not pinned (`PROXY_IMAGE` chooses another): it only sees the encrypted
connection. With a Docker other than Docker Desktop, `host-gateway` may not reach a port that
listens on this machine's loopback address.

When the database is reachable from this machine, the last command alone is enough:

```bash
docker run --rm -e DATABASE_URL -e PGSSLMODE=require heptapedal/app:local \
  sqlx migrate info --source /app/migrations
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
