# Implementation Plan: Deployment Preparation for heptapedal's Next Frontend

**Branch**: `feature/021-heptapedal-web-deploy` | **Date**: 2027-01-02 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/021-heptapedal-web-deploy/spec.md`

## Summary

The Next build also writes Next's standalone server; a Bazel `oci_image` puts it, its static files
and the toolchain's Node on the core's distroless base, with a check in the style of spec 015's. The
`heptapedal-app` chart gains an optional `web` part (Deployment, Service, and an Ingress and an
HTTPRoute on `web.host`) that calls the core's Service inside the cluster, and its public routes gain a
`/v1` rule that reaches no backend (issue #43). Helm comes into Bazel (`rules_helm`) for a chart test
that renders the chart with several value sets. The local cluster gets `WEB=on`; the publishing
workflows push the frontend's image with the core's, and `stamp_chart.sh` writes its values into the
published chart (the workflow files as a patch for the maintainer). Choices and alternatives:
[research.md](research.md).

## Technical Context

**Language/Version**: Bash for the checks and scripts; Go templates (Helm) for the chart; TypeScript
only in `next.config.ts` (one line); Starlark for the targets

**Primary Dependencies**: `rules_oci`, `rules_pkg`, `rules_nodejs` (Node 24, the pinned toolchain),
`aspect_rules_js`, all existing; `rules_helm` with a pinned Helm, new (R6); Next.js 16.5's standalone
output (R1)

**Storage**: none

**Testing**: `sh_test`s: the frontend's image check (files, settings, start with the image's own
libraries), the chart test (`helm template` with value sets, `helm lint`), the extended
`stamp_chart_test`; the frontend's existing browser tests; the maintainer's host check on Kind

**Target Platform**: Kubernetes (Kind locally, with ingress-nginx or Envoy Gateway; production's
Cilium Gateway, not turned on here); images for Linux amd64 (CI, published) and arm64 (the
container, the Mac's builder container)

**Project Type**: build and deployment of an existing web application

**Performance Goals**: the image builds as part of `bazel test //...` with the build results cached;
the chart test in seconds

**Constraints**: no change to the served UI; chart output with the frontend off unchanged except
`/v1` (FR-006, SC-003); no new secret; `.github/workflows/` changed only by the maintainer (FR-010);
the Helm download needs `get.helm.sh` in the container's firewall (R6)

**Scale/Scope**: about twenty files: the image's targets and check, six chart templates and the values,
the chart test, the Makefile and helmfile, the stamping script and its test, two workflows (patch),
three READMEs

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Status |
|---|---|---|
| I. Bazel is the source of truth | The image, its check and the chart test are Bazel targets; Helm is pinned through Bazel for the tests. The Kind Makefile calls Bazel to build, as for the core's image. | Pass |
| II. One version rule | One Helm version, pinned in `MODULE.bazel`; Node from the one toolchain; no npm or crate change. | Pass |
| III. Self-contained projects | Everything under `projects/heptapedal/`, apart from `MODULE.bazel` (the tool) and the publishing workflows, which are the project's own. | Pass |
| IV. Publishable by design | No secret in the chart, the tests or the docs: Supabase's values come from the Secret filled at apply time; the published image and chart are private packages, the frontend off. | Pass |
| V. Lockfiles committed | `MODULE.bazel.lock` refreshed and committed with `rules_helm`. | Pass |
| VI. Test first | The chart test (the `/v1` rule, the frontend's objects and settings) and the image check are written first and seen to fail against today's chart and without the image. | Pass |
| Development workflow, roles | The workflow patch pushed by the maintainer, the host check on macOS and the firewall entry are in the spec's "Who Does What" and below. | Pass |

Re-checked after Phase 1: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/021-heptapedal-web-deploy/
├── plan.md
├── research.md
├── data-model.md          # the chart's values for the frontend
├── quickstart.md          # checks, the local run, the host block
├── contracts/
│   ├── web-image.md
│   ├── chart.md
│   └── publishing.md
└── tasks.md               # /speckit-tasks
```

### Source Code (repository root)

```text
MODULE.bazel                                  # rules_helm and the Helm version (R6)
projects/heptapedal/
├── BUILD.bazel                               # :chart_test, beside :app_chart (not a deploy/ package, which would cut the chart out of that glob)
├── build/check_web_image.sh                  # the frontend image's check (contract web-image.md)
├── web/
│   ├── next.config.ts                        # output: "standalone" (R1)
│   ├── BUILD.bazel                           # :image_layer, :image, :image_load, :image_push, :image_test
│   └── README.md                             # deploying: the chart's part, #42 before production
└── deploy/
    ├── chart_test.sh                         # helm template with value sets, checks (contract chart.md)
    ├── charts/heptapedal-app/
    │   ├── values.yaml                       # web.* (data-model.md)
    │   └── templates/
    │       ├── _helpers.tpl                  # web labels, web.host required
    │       ├── web-deployment.yaml
    │       ├── web-service.yaml
    │       ├── web-route.yaml                # Ingress and HTTPRoute for web.host
    │       ├── no-route-service.yaml         # the Service /v1 goes to on the Ingress (R5)
    │       ├── ingress.yaml                  # + /v1
    │       └── httproute.yaml                # + /v1
    ├── Makefile                              # WEB=on: build, kind load, restart (R7)
    ├── build-image.sh                        # the target and tag as arguments, both images
    ├── helmfile.yaml.gotmpl                  # web values with WEB=on
    ├── publish/stamp_chart.sh, stamp_chart_test.sh   # web.image values (contract publishing.md)
    └── README.md                             # WEB=on, /v1, the frontend's part
.github/workflows/heptapedal-publish.yml, heptapedal-release.yml   # patch for the maintainer (R8)
```

**Structure Decision**: the frontend's image targets live in `web/`, beside its build, as the core's
live beside its site; its check script in `build/` with the core's. The chart test's script lives in
`deploy/`, beside the chart; its target in the project's `BUILD.bazel`, where `:app_chart` already
gathers the chart's files.

## Steps that need the maintainer

- **Before implementing**: add `get.helm.sh` to `.devcontainer/init-firewall.sh` and recreate the
  agent container (R6), so the chart test runs in the container. Without it, the chart test can be
  written but only CI runs it.
- **During**: apply and push the workflow patch from the shared folder (R8), after the rest is pushed.
- **After implementing**: the host block (quickstart section 4).

## After the merge (not tasks)

- The first publishing run after the merge pushes `heptapedal-web` and a chart naming it (SC-004):
  checked on the registry, recorded in an issue opened before the pull request is ready.
- The first production deployment that turns the frontend on (after #42, outside this repository)
  checks `/v1` once from outside on the Cilium Gateway (R5): named in the same issue or in #42.

## Complexity Tracking

No constitution violation to justify.
