# Tasks: Deployment Preparation for heptapedal's Next Frontend

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md),
[data-model.md](data-model.md), [contracts/web-image.md](contracts/web-image.md),
[contracts/chart.md](contracts/chart.md), [contracts/publishing.md](contracts/publishing.md),
[quickstart.md](quickstart.md)

**Tests**: yes (constitution VI): the chart test's cases, the image check and the stamping test's new
case are written first and seen to fail before the change that makes them pass.

Paths are under `projects/heptapedal/` unless they start with `specs/`, `.github/` or are the root's
`MODULE.bazel`.

## Phase 1: Setup

- [X] T001 Open the draft pull request and ask for the go-ahead; ask the maintainer to add
  `get.helm.sh` to `.devcontainer/init-firewall.sh` and recreate the container (plan, "Steps that need
  the maintainer")

## Phase 2: Foundational — Helm in Bazel and the chart test's harness

- [X] T002 (done with `http_archive` pins instead of `rules_helm`: research, "Found during implementation") Add `rules_helm` with a pinned Helm version to the root `MODULE.bazel` (research R6);
  `bazel build //...` refreshes `MODULE.bazel.lock`
- [X] T003 Write `deploy/chart_test.sh` and its `sh_test` `:chart_test` in the project's `BUILD.bazel`,
  beside `:app_chart` (a `deploy/` package would cut the chart out of that glob): render
  `deploy/charts/heptapedal-app` with `helm template` for a named value set, list the objects by kind
  and name, and helpers to pull one object's YAML out; plus `helm lint` of the chart. First case:
  today's chart renders with the default values and with `httpRoute.enabled` (passes, proving the
  harness)

**Checkpoint**: `bazel test //projects/heptapedal:chart_test` passes in the container.

## Phase 3: User Story 2 — `/v1` answers only inside the cluster (Priority: P1)

**Goal**: issue #43: the public routes leave `/v1` out, frontend on or off.

**Independent Test**: the chart test's `/v1` cases; the host check's `/v1` lines.

- [X] T004 [US2] Add the `/v1` cases to `deploy/chart_test.sh` (contracts/chart.md, "Always"): the
  app's Ingress has path `/v1` `Prefix` → `app-no-route`, and that Service selects no pod's labels;
  the app's HTTPRoute has a `PathPrefix /v1` rule without `backendRefs`; the `/` path and rule are
  unchanged; with the frontend off, the only new object is `app-no-route`. Run: they fail
- [X] T005 [US2] Add `deploy/charts/heptapedal-app/templates/no-route-service.yaml` and the `/v1` path
  and rule in `templates/ingress.yaml` and `templates/httproute.yaml`, with a comment naming
  `specs/021-heptapedal-web-deploy/research.md`, R5 (research R5). Run: T004's cases pass

**Checkpoint**: the chart, as published today, no longer routes `/v1`.

## Phase 4: User Story 1 — the frontend runs beside the Leptos UI on the local cluster (Priority: P1) 🎯 MVP

**Goal**: the frontend's image and the chart's `web` part, and `WEB=on` on Kind.

**Independent Test**: the image check and the chart test's frontend cases; the host check's lines.

### Tests first

- [X] T006 [P] [US1] Write `build/check_web_image.sh` (contracts/web-image.md, every line): read the
  OCI layout's configuration (command, working directory, user, port, settings, label), unpack the
  layers, check the server, the static files and Node, and with `--start` start
  `/usr/local/bin/node server.js` with the image's own loader and libraries and expect `200` from
  `GET /login`; the `sh_test` `:image_test` in `web/BUILD.bazel` (Linux only). Run: fails (no image)
- [X] T007 [P] [US1] Add the frontend cases to `deploy/chart_test.sh` (contracts/chart.md, "With
  `web.enabled: true`"; data-model.md, `web.enabled`, `web.host`, `web.image.repository`,
  `web.image.tag`, `web.httpRoute.parentRefs`): nothing named `app-web` with the default values;
  with `web.enabled=true, web.host=web.example.test` and each routing, the Deployment's image, port,
  `HOSTNAME=0.0.0.0`, `HEPTA_CORE_URL=http://app:<service.port>` (and not the host nor a public
  address), `HEPTA_COOKIE_SECURE` equal to `cookieSecure`, the two Supabase keys by `secretKeyRef`,
  no `envFrom`, the probes; the Service; the Ingress rule for the host; the HTTPRoute's host name and
  parents (its own, then the app's); `web.enabled` without `web.host` fails naming `web.host`. Run:
  they fail

### Implementation

- [X] T008 [US1] Set `output: "standalone"` in `web/next.config.ts`, with a comment naming
  `specs/021-heptapedal-web-deploy/research.md`, R1; the frontend's browser tests still pass
- [X] T009 [US1] Add `:image_layer`, `:image`, `:image_load` (`heptapedal/web:local`) and
  `:image_push` to `web/BUILD.bazel` (contracts/web-image.md; research R1, R2): the standalone tree
  at `/app`, `.next/static/` beside the server, Node from `@rules_nodejs//nodejs:current_node_runtime`
  at `/usr/local/bin/node`, base `@distroless_cc`, Linux only. Run: T006 passes
- [X] T010 [US1] Add `web` to `deploy/charts/heptapedal-app/values.yaml` (data-model.md: `web.enabled`,
  `web.host`, `web.image.repository`, `web.image.tag`, `web.image.pullPolicy`, `web.replicas`,
  `web.resources`, `web.httpRoute.parentRefs`, `web.httpRoute.annotations`), with a comment that it
  is not to be turned on where reachable from outside before issue #42; web labels and the
  `web.host` requirement in `templates/_helpers.tpl`
- [X] T011 [US1] Add `templates/web-deployment.yaml`, `templates/web-service.yaml` and
  `templates/web-route.yaml` (contracts/chart.md; research R2–R4). Run: T007 passes, T004 still passes
- [X] T012 [US1] Add `WEB=on` to `deploy/Makefile`, `deploy/build-image.sh` and
  `deploy/helmfile.yaml.gotmpl` (research R7): the script takes the target and the archive's name,
  the Makefile builds and `kind load`s `heptapedal/web:local` and restarts `app-web`, the helmfile sets
  `web.enabled`, `web.host: web.localhost` and the local image with both `ROUTING` modes; `WEB=on`
  with `APP=remote` stops with a message
- [X] T013 [US1] Run `deploy/build-image.sh` for both images in the container (the Makefile's Linux
  path) and check that each archive is written; `make -n cluster-up WEB=on` shows the build, the
  load and the restart (the container has no Kind); `helmfile template` is not run (no cluster)

**Checkpoint**: images and chart ready; the Kind run is the maintainer's (quickstart section 4).

## Phase 5: User Story 3 — the frontend's image is built, checked and published (Priority: P2)

**Goal**: publishing pushes `heptapedal-web` and the chart names it.

**Independent Test**: `stamp_chart_test`; after the merge, the registry (issue, below).

- [X] T014 [US3] Add the frontend's case to `deploy/publish/stamp_chart_test.sh` (contracts/publishing.md,
  `stamp_chart.sh`): the stamped chart has `web.image.repository` and `web.image.tag`, and the
  script exits 1 when the `web.image` lines are missing. Run: fails
- [X] T015 [US3] Extend `deploy/publish/stamp_chart.sh` with `WEB_IMAGE_REPOSITORY`. Run: T014 passes
- [X] T016 [US3] Write the patch for `.github/workflows/heptapedal-publish.yml` and
  `heptapedal-release.yml` (research R8): check and push the frontend's image before the chart, pass
  its name to `stamp_chart.sh`, add `pnpm-lock.yaml` and `pnpm-workspace.yaml` to the development
  workflow's paths; put it in `/host-share/container-to-host/` and tell the maintainer the files and
  the command; after they push it, pull the branch

## Phase 6: Polish and records

- [X] T017 [P] Update `deploy/README.md` (`WEB=on`, the frontend's host, `/v1` not routed, the
  published `heptapedal-web`), `web/README.md` (deploying: the chart's part, #42 before production)
  and the project's `README.md` and `CLAUDE.md` where they describe the image, the chart or `/v1`
- [X] T018 Run the checks: `bazel test //...`, `bazel build --config=lint //...`, `bazel build //...`
  (lockfile); break each case of quickstart section 2 once and see it fail, then put it back; for
  spec SC-003, diff `helm template` of the chart on `origin/main` and on this branch with the default
  values and with `httpRoute.enabled`, and record in the pull request that only the `/v1` lines and
  `app-no-route` differ (a kept copy of the old render would be a second chart to maintain)
- [X] T019 Run the host block's parts that need no cluster in the container (quickstart section 4:
  the syntax, and the script with stand-ins for `make`, `kubectl` and `curl` to see it reach its last
  line); record what was found in research.md ("Found during implementation")
- [ ] T020 Open the issue for the work after the merge (below) and link it under "Not verified";
  update the pull request's description (what changed, changed from the plan, verified, not
  verified) and mark it ready; update issue #37 (step 2) and comment on #43 (closed by the merge)

After the merge (not tasks, research R8 and plan "After the merge"): the first publishing run pushes
`heptapedal-web` and a chart naming it; the first production deployment with the frontend on checks
`/v1` once from outside. An issue for both is opened before the pull request is ready.

## Dependencies & Execution Order

- Phase 2 before everything (Helm and the harness). T001's firewall entry before T002's download in the
  container.
- US2 (Phase 3) needs only Phase 2; US1 (Phase 4) needs Phase 2; US3 (Phase 5) needs T009 and T010
  (the image target to push, the `web.image` lines to stamp).
- Within US1: T006 and T007 before T008–T011; T012–T013 after T011.
- T016's patch is pushed by the maintainer after the rest is pushed.

## Parallel Opportunities

- T006 and T007 (different files). T014 alongside Phase 4 once T010 exists. T017 alongside T018.

## Implementation Strategy

- US2 first: small, and it fixes what the published chart does today.
- Then US1 (the MVP for seeing the frontend run), then US3, then the records.
