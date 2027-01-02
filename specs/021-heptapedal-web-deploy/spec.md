# Feature Specification: Deployment Preparation for heptapedal's Next Frontend

**Feature Branch**: `feature/021-heptapedal-web-deploy`

**Created**: 2027-01-02

**Status**: Draft

**Input**: The maintainer's request in the conversation with the agent, 2027-01-02 (translated from
Japanese): "Let's move on to preparing the deployment" (step 2 of the plan in issue #37: deploy the
Next frontend so it can be seen running somewhere). The agent shared the picture below; the
maintainer answered: a subdomain, #43 included, #42 separate, and to go on.

## Background

- **Where things stand**: specs 017 and 019 built the Next frontend at `projects/heptapedal/web/`:
  sign-in with Supabase, a read-only `/browse`, sign-out, through the frontend's own server, which
  calls the core's JSON API (`/v1` on the `hepta` process) with the user's access token. It runs only
  on a developer's machine.
- **How the core is deployed today** (specs 015 and 016): Bazel builds one application image (the
  `hepta` server, the Leptos site, agent-auth and the migrations). The `heptapedal-app` Helm chart runs
  it; locally on a Kind cluster (an Ingress, at `http://localhost:8088`), in production through a
  Gateway API route managed with Argo CD outside this repository. A merge to `main` and a release tag
  publish the image and the chart. agent-auth is an optional part of the chart, switched on by a value,
  with a host and routes of its own.
- **Issue #43**: both public routes (Ingress and HTTPRoute) send every path to `hepta`, so `/v1`,
  which exists only for the frontend's server, answers from outside wherever an image with it is
  deployed. Since spec 019 merged, the development image from `main` carries it.
- **Issue #42**: the frontend's sign-in has no bot check, where the Leptos `/login` has one. Needed
  before the frontend is reachable from outside; a spec of its own, not this one.

## Clarifications

### Session 2027-01-02

- Q: Does the maintainer's macOS check run the local cluster with the Ingress only, or also with the
  Gateway API routing production uses? → A: Both: after the Ingress check, the block switches the same
  cluster to the Gateway routing and checks again that `/v1` is not reached and that both UIs answer;
  the browser questions are asked once.
- Viewpoints: who operates each step, how much is manual, which inputs are typed and where secrets
  pass are settled in "Who Does What" (from the picture and the maintainer's answers); nothing else
  was asked.

## Who Does What *(mandatory)*

| Step | Who | By hand or automatic |
|---|---|---|
| Write the frontend's image, its check, the chart's optional part, the route change for `/v1`, the local cluster switch, the tests and the documents | Agent in the container | Automatic, reviewed by the maintainer in the pull request |
| Change the publishing workflows so they also publish the frontend's image | Agent in the container writes the change; the maintainer pushes it (the agent's token cannot change `.github/workflows/`) | The maintainer applies a patch from the shared folder and pushes |
| Build, check and test everything on each pull request | CI | Automatic |
| Publish the frontend's image with the chart after a merge to `main` or a release tag | The publishing workflows | Automatic |
| Check once on the local cluster on macOS, with the Ingress and then with the Gateway API routing: Leptos on the usual address, the frontend on its own host name, sign-in and `/browse` there, `/v1` not reachable from outside | The maintainer | One paste-in block; three yes/no answers from the browser, asked once |
| Turn the frontend on in production | The maintainer, outside this repository (Argo CD values), after #42 | Not in this change |

**Worked example**: the maintainer runs the local cluster with the frontend switched on. Opening
`http://localhost:8088` shows the Leptos sign-in page as today. Opening the frontend's host name on the
same port (for example `http://web.localhost:8088`) shows the Next sign-in page; signing in with their
account shows their stories and prompts on `/browse`. Inside the cluster the frontend's server calls
the core at its internal address. `http://localhost:8088/v1/browse` from the browser or `curl` no
longer reaches the API. With the frontend switched off (the default), the chart renders what it
renders today, except that `/v1` is no longer routed.

**Manual work left to a person**: pushing the workflow change (the agent's token cannot), and the
one check on macOS, since the agent container has no Kubernetes cluster and no real Supabase.
Turning it on in production is the maintainer's decision, later.

**Secrets and private strings**: the frontend's server needs the Supabase project's address and its
publishable key, the same values the `hepta` server already reads from the chart's Secret, which the
local cluster fills from the person's environment at apply time. No new secret; nothing is committed.
The access token stays in the browser's cookie and the frontend's request to the core, as in spec 019.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The frontend runs beside the Leptos UI on the local cluster (Priority: P1)

The maintainer brings up the local cluster with the frontend switched on and uses both UIs side by
side: Leptos on the usual address, the Next frontend on its own host name, each with their own
sign-in, both showing the same entries.

**Why this priority**: it is the point of the change: seeing the frontend run in the same shape as
production, not only on a development server.

**Independent Test**: on the local cluster with the frontend on, sign in on the frontend's host name
and see `/browse`; the usual address still serves Leptos.

**Acceptance Scenarios**:

1. **Given** the local cluster is brought up with the frontend switched on, **When** the maintainer
   opens the frontend's host name, **Then** the Next sign-in page appears, and after signing in
   `/browse` lists their stories and prompts with their links, as on the Leptos `/browse`.
2. **Given** the same cluster, **When** the maintainer opens the usual address, **Then** the Leptos UI
   answers as before.
3. **Given** the frontend's pod, **When** it calls the core, **Then** it uses the core's address inside
   the cluster, not the public route.
4. **Given** the local cluster is brought up without the switch, **When** the chart is applied,
   **Then** no frontend pod, service or route exists.

---

### User Story 2 - `/v1` answers only inside the cluster (Priority: P1)

Whoever deploys the chart, with or without the frontend, gets a public route that does not reach the
core's `/v1`; the frontend's server still reaches it inside the cluster (issue #43).

**Why this priority**: the development image published from `main` already carries `/v1`, so the
chart as published routes it publicly today.

**Independent Test**: render the chart with each routing (Ingress and HTTPRoute) and check that no
public rule sends `/v1` to the core; on the local cluster, with the Ingress and with the Gateway API
routing, a request to `/v1/browse` from outside gets no answer from the core.

**Acceptance Scenarios**:

1. **Given** the chart with either routing, **When** a request for `/v1/browse` or any path under
   `/v1` arrives from outside, **Then** the core does not receive it.
2. **Given** the same chart, **When** a request for any other path arrives (`/`, `/login`, `/api/...`,
   `/mcp`, `/pkg/...`), **Then** it reaches the core as today; a path that only starts with the same
   letters (for example `/v1x`) is not affected.
3. **Given** the frontend's pod, **When** it calls `/v1/browse` at the core's internal address,
   **Then** the core answers as in spec 019.

---

### User Story 3 - The frontend's image is built, checked and published like the core's (Priority: P2)

Every pull request builds the frontend's image and checks it; a merge to `main` and a release tag
publish it with the chart, whose values then point at it, so a deployment pulls matching versions of
both.

**Why this priority**: production (later) pulls published images; without publishing, the chart's
optional part could only run locally built images.

**Independent Test**: the image's check passes in CI; after the merge, the registry has the
frontend's image under the names the contract gives, and the published chart's values name it.

**Acceptance Scenarios**:

1. **Given** a pull request, **When** CI runs, **Then** the frontend's image is built and its check
   confirms its files, its settings, its user, its port, and that the server starts and answers.
2. **Given** a merge to `main` that changes the project, **When** the publishing workflow runs,
   **Then** the frontend's image is pushed with the same kind of tags as the core's image, and the
   chart pushed in the same run names that image and tag.
3. **Given** a release tag, **When** the release workflow runs, **Then** the same holds with the
   release's version.

### Edge Cases

- **The frontend's pod starts before the core is ready**: sign-in works; `/browse` shows its error
  message until the core answers (spec 019's failure case), and recovers without a restart.
- **The Secret lacks the Supabase values**: the frontend's pod does not start (the chart requires the
  values), rather than serving a sign-in that always fails. [Default chosen by the agent; see
  Assumptions.]
- **A host name that is `localhost` itself**: the frontend needs a host of its own even locally, since
  the Leptos UI owns every path on the usual address; `*.localhost` names resolve to the machine
  without any setup on macOS and Linux.
- **Cookie on plain http locally**: the local cluster serves http, so the frontend's cookie is not
  Secure there; in production (https) it is.
- **Both routings on at once** (Ingress and HTTPRoute, as the chart allows): the frontend's host and
  the `/v1` exclusion hold for each.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The repository MUST build a container image of the frontend's production server with
  Bazel, holding only what the server needs to run, running as a non-root user, listening on one
  port, with no shell, and with its settings read from the environment when it starts.
- **FR-002**: A test MUST check the image's files, settings, user and port, and that its server
  starts and answers; it runs in `bazel test //...` (on Linux, where the image is built).
- **FR-003**: The `heptapedal-app` chart MUST gain an optional part for the frontend, off by default,
  switched on by one value: a Deployment and a Service for the frontend's server, and a route on its
  own host name for each routing the chart has (Ingress and HTTPRoute).
- **FR-004**: The frontend's server MUST reach the core through the core's Service inside the
  cluster, never through a public route.
- **FR-005**: The frontend's pod MUST get the Supabase project's address and publishable key from the
  same Secret the core uses, and its cookie's Secure flag from the same chart value as the core's
  cookie. No new secret.
- **FR-006**: With the frontend off, the chart MUST render what it renders today, except for FR-007.
- **FR-007**: The chart's public routes (Ingress and HTTPRoute) MUST NOT forward any request for
  `/v1` or a path under it to the core, whether or not the frontend is on; every other path keeps
  reaching the core as today (issue #43).
- **FR-008**: The local cluster MUST have a switch that builds the frontend's image, loads it into
  the cluster and turns the chart's part on, with a local host name for the frontend on the same port
  as the Leptos UI. Without the switch, the local cluster comes up as today.
- **FR-009**: The publishing workflows MUST also push the frontend's image after a merge to `main`
  that changes the project (the frontend's sources and npm lockfile included) and after a release tag,
  with the same kind of tags as the core's image, and the chart they publish MUST name that image and
  tag.
- **FR-010**: The change to `.github/workflows/` MUST be handed to the maintainer as a patch in the
  shared folder, with the files it changes and the command to apply it, and pushed by them.
- **FR-011**: The documents MUST say how to run the frontend on the local cluster, what the chart's
  values for it are, and that it is not to be turned on where it is reachable from outside before
  issue #42 (a bot check on sign-in) is done: the deploy README, the frontend's README and the
  chart's values file.
- **FR-012**: Automated tests MUST fail when the chart routes `/v1` publicly, when the frontend's part
  renders with the switch off, and when the frontend's pod is given the core's public address instead
  of its internal one. At least one of them is seen to fail before the change it checks.

### Key Entities

- **Frontend image**: the Next production server and its runtime files; published beside the core's
  image, under a name of its own.
- **Chart's frontend part**: the values that switch it on and set its host name, image and cookie
  setting; the Deployment, Service and routes it renders.
- **Public route**: the Ingress (local) or HTTPRoute (production) in front of the core and, when on,
  the frontend; where `/v1` is left out.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the local cluster with the frontend on, the maintainer signs in on the frontend's
  host name and sees the same stories, prompts and links as on the Leptos UI at the usual address, in
  one check run (three yes/no answers, all yes).
- **SC-002**: From outside the cluster, a request for `/v1/browse` gets no answer from the core, with
  or without the frontend on, on the local cluster with the Ingress and with the Gateway API routing;
  from the frontend's pod, the same request gets the core's answer.
- **SC-003**: With the frontend off, the rendered chart differs from today's only by the `/v1`
  exclusion (compared once before the pull request is ready; a test keeps the frontend's objects out
  of that render).
- **SC-004**: Every pull request builds and checks the frontend's image; after the first merge to
  `main` with this change, the registry holds the frontend's image and the chart names it, with no
  manual step beyond pushing the workflow change once.
- **SC-005**: The tests named in FR-012 fail when their case is broken on purpose (at least one seen
  before the change).

## Assumptions

- **Defaults chosen by the agent, open to change**:
  - The frontend is an optional part of the existing `heptapedal-app` chart (like agent-auth), not a
    chart of its own: one chart, one release and one version to deploy together, since the frontend
    and the core's `/v1` change together.
  - The frontend's host name is a chart value; locally `web.localhost` on the Ingress's port 8088. In
    production it is whatever the maintainer sets (a subdomain), outside this repository.
  - `/v1` is left out of the public routes for every deployment of the chart, frontend on or off: no
    public client uses it.
  - The image is built like the core's (Bazel, `rules_oci`, Linux only, checked by a test in
    `bazel test //...`), and published by the same workflows, in the same run, under
    `heptapedal-web` beside `heptapedal-app`.
  - A missing Supabase value stops the frontend's pod from starting instead of serving a sign-in that
    always fails.
  - One replica, like the core's default; resources requests like the core's, set in values.
- **Dependencies**: spec 015 (the image and its check), spec 016 (publishing and its contract), spec
  019 (the frontend, `/v1` and their settings), the chart's agent-auth part as the pattern for an
  optional part with a host of its own.
- **Out of scope**: turning the frontend on in production (the maintainer's Argo CD values, outside
  this repository, after issue #42); the bot check itself (issue #42); refresh tokens; the remaining
  screens; switching the served UI; a CDN or separate static front for the frontend's assets; the
  embeddings image's publishing.
