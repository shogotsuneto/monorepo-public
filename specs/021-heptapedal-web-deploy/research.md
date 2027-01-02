# Research: Deployment Preparation for heptapedal's Next Frontend

Decisions made while planning, with the alternatives. Tried in the container on 2027-01-02 where a
line says so.

## R1. The image holds Next's standalone output and a Node binary, on the core's base image

**Decision**: `next.config.ts` sets `output: "standalone"`. The existing `:build` target then also
writes `.next/standalone/`: a `server.js` and only the npm files the server uses, traced by Next
(`outputFileTracingRoot` is already the repository's root, spec 017). The image's layer holds that
tree at `/app`, the build's `.next/static/` beside the server (standalone output leaves it out), and
the Node binary of the target platform from the Node toolchain (`@rules_nodejs//nodejs:current_node_runtime`,
the version pinned in `MODULE.bazel`). Base: `@distroless_cc` (Debian 13), already pulled for the
core's image; Node needs only the C and C++ libraries it has. User `10001:10001`, port `3000`, no
shell. Contract: [contracts/web-image.md](contracts/web-image.md).

**Tried**: with `output: "standalone"`, `bazel build //projects/heptapedal/web:build` wrote a 66 MB
`standalone/` whose 23 links are all relative and inside it. Copied out of Bazel's tree with
`.next/static/`, it ran with the toolchain's plain `node server.js`: `/login` answered 200,
`/browse` redirected to sign-in, the stylesheet answered 200. The links are resolved to files in the
layer (a handful of duplicated files, no link to break).

**Alternatives considered**:

- rules_js's `js_image_layer` around a `js_binary` running `next start`: the whole package's
  `node_modules` (the build tools and test packages included) and Bazel's runfiles layout in the
  image, several times larger, for nothing the server uses.
- A Dockerfile: outside Bazel (constitution I), and a second way to build what Bazel already builds.
- A static export: the frontend needs a server (server actions, the cookie, the call to the core).

## R2. `HOSTNAME` is set by the chart, not only by the image

**Decision**: the image sets `PORT=3000`, `HOSTNAME=0.0.0.0`, `NODE_ENV=production` and
`NEXT_TELEMETRY_DISABLED=1`; the chart sets `HOSTNAME=0.0.0.0` again in the pod's environment.

**Rationale**: the standalone server listens on the address in `HOSTNAME`. Kubernetes sets
`HOSTNAME` to the pod's name in every container, which a value in the image does not override, so a
server listening on the pod's name alone would not answer on the Service's address. A value in the pod
spec does override it.

## R3. The frontend is an optional part of `heptapedal-app`

**Decision**: values under `web:` (`enabled: false` by default, `host`, `image`, `resources`,
`httpRoute.parentRefs`). When on, the chart renders a Deployment and a Service named
`<release fullname>-web`, and a route for `web.host` per routing that is on. The pod gets
`SUPABASE_URL` and `SUPABASE_PUBLISHABLE_KEY` one by one from the app's Secret (`secretKeyRef`, so a
missing key stops the pod at `CreateContainerConfigError`, as for the core), `HEPTA_CORE_URL` as the
core's Service inside the cluster (`http://<fullname>:<service.port>`), and `HEPTA_COOKIE_SECURE`
from the chart's existing `cookieSecure`, the same value the core gets. Not `envFrom`: the
frontend's pod does not need `DATABASE_URL` or the other keys of the Secret. Readiness and liveness
probe `GET /login`. `web.host` is required when `web.enabled` (the render fails naming it).
Values: [data-model.md](data-model.md); objects: [contracts/chart.md](contracts/chart.md).

**Rationale**: one chart, one version and one release for the core and the frontend, which change
together (the frontend's calls and `/v1`); the same shape as agent-auth's part (`oauth.enabled`, a
host of its own, the app's Secret).

**Alternatives considered**:

- A chart of its own (`heptapedal-web`): a second version to keep in step with the core's API, a
  second publishing line, and the Secret shared across releases.
- `envFrom` the whole Secret, as the core does: hands the database address to a pod that never uses
  it.
- A separate cookie value for the frontend: both are served over the same scheme in each deployment,
  so one value cannot drift from the other.

## R4. The frontend's host: its own Ingress and HTTPRoute, winning by host name

**Decision**: an Ingress `<fullname>-web` with a rule for `web.host` (all paths to the frontend's
Service), when `ingress.enabled`; an HTTPRoute `<fullname>-web` with `hostnames: [web.host]`, when
`httpRoute.enabled`, attached to `web.httpRoute.parentRefs` or else the app's. The app's routes are
unchanged apart from R5. Locally `web.host` is `web.localhost`.

**Rationale**: the app's Ingress rule has no host and its HTTPRoute locally no host names, so both
match every host; ingress-nginx serves a rule with the request's host before the host-less one, and
the Gateway API gives precedence to the most specific host name match. Names under `.localhost`
resolve to the machine in Chrome, Firefox and curl without editing `/etc/hosts`; the local Gateway's
listener accepts any host name.

**Alternatives considered**: a path on the app's host (the maintainer chose a subdomain in the
conversation: the frontend owns `/login` and `/browse`, as Leptos does).

## R5. `/v1` is left out of the public routes by a rule that does not reach the core

**Decision**:

- **HTTPRoute** (production): the app's route gains a rule matching `PathPrefix /v1` with no
  `backendRefs`. Such a rule forwards nothing: the Gateway answers it with an error of its own (the
  Gateway API names 500 where a rule has no valid backend); the longer prefix takes precedence over
  `/`. Checked on the local Envoy Gateway in the host check; production's Cilium Gateway is not in
  this change's checks (the chart is not turned on there by it), so the first production deployment
  checks `/v1` once from outside.
- **Ingress** (local): the app's Ingress gains a path `/v1` (`Prefix`) to a Service
  `<fullname>-no-route` that selects no pod; ingress-nginx answers `503` for a Service without
  endpoints. An Ingress path needs a backend, so this is the nearest to "no backend".

Both are rendered whether or not the frontend is on (spec FR-007). `Prefix` and `PathPrefix` match
whole path elements: `/v1` and `/v1/browse`, not `/v1x`. The frontend's server calls the core's
Service directly and never passes a route. Checks: a response to `/v1/browse` from outside that is
not the core's `401` (the core answers with `WWW-Authenticate: Bearer` and `{"error":"unauthorized"}`).

**Alternatives considered**:

- Listing the core's paths instead of `/`: every new Leptos page or asset path would need a route;
  forgetting one breaks the UI.
- ingress-nginx annotations that deny a location (`denylist-source-range` on a separate Ingress):
  they fail open if the controller ignores the annotation, and they exist only for ingress-nginx.
- Serving `/v1` on a port of its own inside the `hepta` process and exposing it only in the cluster
  (with a `NetworkPolicy` limiting it to the frontend's pods): the firmest, but a change to the
  server's listeners; issue #43 names it as the other way. Left for later if the route rule proves
  not enough.

## R6. Chart tests render the chart with Helm, pinned in Bazel

**Decision**: add `rules_helm` (Bazel Central Registry) to `MODULE.bazel` with a pinned Helm
version, and an `sh_test` (`//projects/heptapedal:chart_test`, script `deploy/chart_test.sh`, over the existing `:app_chart` files) that runs `helm template` on
the chart with several value sets and checks the output: with the frontend off, no object of the
frontend, only `<fullname>-no-route` new, and the `/v1` rules in both routings; with it on, the host
rules, `HEPTA_CORE_URL` pointing at the core's Service and not at a public address, `HOSTNAME`, the
Secret keys one by one, and a render that fails without `web.host`. A `helm lint` of the chart with the
frontend on runs as well.

**Constraint**: the Helm toolchain is downloaded from `get.helm.sh`, which the agent container's
firewall does not allow today (tried: connection refused). The maintainer adds it to
`.devcontainer/init-firewall.sh` before the implementation; CI's runners reach it already.

**Alternatives considered**: checking the templates as text without rendering (misses what Helm
makes of them); a Helm found on `PATH` (not pinned, absent in CI's Bazel sandbox).

## R7. The local cluster: `WEB=on`

**Decision**: `make cluster-up WEB=on` (and `make baseline WEB=on`) builds the frontend's image with
Bazel (on macOS in the same Linux builder container as the app's image), loads it into Kind as
`heptapedal/web:local`, and the helmfile sets `web.enabled: true`, `web.host: web.localhost` and that
image on the app's release. Works with both `ROUTING` modes. Without `WEB=on` nothing changes. With
`APP=remote`, `WEB=on` is refused with a message for now: the published image is `linux/amd64` and
would need side-loading like the app's; left for when someone needs it.

## R8. Publishing: the same runs push `heptapedal-web`, and the chart names it

**Decision**: `heptapedal-publish.yml` and `heptapedal-release.yml` also run
`//projects/heptapedal/web:image_test` and push `//projects/heptapedal/web:image_push` to
`ghcr.io/shogotsuneto/monorepo-public/heptapedal-web` with the same tags as the core's image, before
the chart. `stamp_chart.sh` also writes `web.image.repository` and `web.image.tag`, with its test.
The development workflow's path filter adds `pnpm-lock.yaml` and `pnpm-workspace.yaml`, so a change
to the frontend's npm packages publishes too (the frontend's sources are already under
`projects/heptapedal/**`). Contract: [contracts/publishing.md](contracts/publishing.md).

The workflow files are changed by the maintainer: the agent writes the patch to
`/host-share/container-to-host/` and says which files it changes and how to apply it (README
"Changing `.github/workflows/`"). The rest of the change (the image, the script, the chart) is pushed
by the agent and is tested in CI before the workflow change lands.

**Alternatives considered**: a separate workflow for the frontend: two runs racing to publish a chart
that must name both images.

## R9. The host check covers both routings on one cluster

**Decision** (the maintainer's answer in clarify): the block brings the cluster up with `WEB=on` and
the Ingress, checks, re-applies with `ROUTING=gateway`, and checks again. The checks are `curl`s
from the Mac (the Leptos and the frontend sign-in pages, `/v1/browse` on both hosts), one request from
inside the frontend's pod with the image's own Node (`kubectl exec … node -e 'fetch(…)'`: the core's
`401` for a request without a token, through `HEPTA_CORE_URL`), and three yes/no questions in the
browser, asked once, with the Ingress: sign in on the frontend's host, the same entries as on Leptos,
sign-out. The cluster stays up at the end (`make cluster-down` removes it). Its database is the
cluster's own, empty until the maintainer enters data.

## Found during implementation

- **Helm is pinned with `http_archive`, not `rules_helm`** (R6). `rules_helm` brings `rules_go`,
  Gazelle and a Go SDK into the module graph to deliver one binary. Helm 4.3.3 is instead three
  `http_archive`s in the root `MODULE.bazel` (the archives from `get.helm.sh`, by SHA-256), chosen by
  platform in `projects/heptapedal/build/BUILD.bazel` like Tailwind and Binaryen. `MODULE.bazel.lock`
  does not change: those repositories are not from a module extension.
- **Next's traced npm packages are copied to one `node_modules`** (R1). Standalone output under
  rules_js keeps the traced packages in rules_js's store, where each finds its dependencies through
  links beside it. A layer holds no links, and resolving them in place lost the packages next to
  `next` (`@swc/helpers` was not found when the server started). `build/web_root.bzl` copies each
  store entry's package once to `/app/node_modules/<name>`, where Node finds it by walking up from any
  file; the repository has one version of each package, and the rule stops if a name comes twice. The
  image's layer is 179 MB, of which Node is 123 MB.
- **The image check starts the server read-only**: the chart runs the pod with a read-only root
  filesystem, so the check removes write permission from `/app` before starting it. It starts and
  answers `/login` with 200.
- **Helm logs followed links at level INFO** (Bazel's runfiles are links), which buried the error of
  a render that failed; the chart test leaves those lines out of its message.
- **A header comment before a template's condition is rendered even when the part is off**, as a
  document of comments only. The new templates have their condition first.
- **SC-003**: `helm template` of the chart on `origin/main` and on this branch, with the default values
  and with `httpRoute.enabled`, differ only in `Service/app-no-route`, the Ingress's `/v1` path, the
  HTTPRoute's `/v1` rule, and comments.
- **The host block, tried in the container** with stand-ins for `make`, `kubectl`, `curl`, `bazel`
  and `direnv`: its syntax passes and it reaches its last line. It also found a fault of its own: in
  `check "... ($(code URL))" $?`, the command substitution ran first and replaced `$?`, so the two
  `/v1` checks passed whatever the answer was. Each now keeps its result before `check`; with a
  stand-in that answers `/v1` as the core does, they fail.
- **The workflows must change with `stamp_chart.sh`**: the script now takes six arguments, and the
  workflows on `main` pass five. The patch has to be on this branch before the merge, or the first
  publishing run after it fails at the chart (it fails before pushing a chart, not after).
- **The host check's gateway half runs on a new cluster** (R9 said one cluster, re-applied). On the
  maintainer's Mac, `make baseline WEB=on ROUTING=gateway` on the running Ingress cluster failed
  before applying anything: helmfile's diff of the installed app release renders the HTTPRoute, whose
  type the cluster does not have until the Envoy Gateway release installs it. That happens on `main`
  too, with or without `WEB=on`; the later "gateway" checks had gone through ingress-nginx again.
  A cluster created with `ROUTING=gateway` skips the diff for releases not yet installed, so the block
  now deletes the cluster and creates it with the Gateway API routing, checks that the frontend's
  HTTPRoute exists, and asks the browser questions only on the Ingress half. Fixing the switch on a
  running cluster is not part of this spec: issue 46 of shogotsuneto/monorepo-public.
- **The host check passed on macOS**: on the Ingress, all checks and the three browser questions; on
  the new Gateway API cluster, all checks. `/v1/browse` on the Leptos host answers 503 through
  ingress-nginx and 500 through Envoy Gateway; on the frontend's host, 404 from the Next server.
  Inside the cluster the frontend's pod gets 401 from the core.
