# Local Kind cluster: the thin imperative seam around the declarative configs.
# `kind create` is the one step that can't be a file; everything it needs is in
# deploy/kind/cluster.yaml, and the in-cluster baseline is the Helm releases in
# deploy/helmfile.yaml.gotmpl. Targets are idempotent — safe to re-run.
#
#   make cluster-up      create the cluster (if absent) + load images + apply the baseline
#   make cluster-down    delete the cluster
#   make images          build the app and embeddings images and load them into the cluster
#   make app-archive     build the app image's archive only (.out/app.tar, for `docker load`)
#   make baseline        (re)apply deploy/helmfile.yaml.gotmpl onto a running cluster
#   make cluster-status  nodes + app/ingress pods
#
# APP and EMBEDDINGS each select where that component comes from (default `local`):
#   local   build the image + kind-load it; helmfile uses the in-repo chart/defaults.
#   remote  use the GHCR-published artifact — a smoke test of what the publish
#           workflows produced. The published images are linux/amd64, so rather
#           than have the node pull them (which fails on architecture on Apple
#           Silicon), they are *side-loaded* onto the nodes (docker pull
#           --platform=linux/amd64 + kind load) and run under qemu emulation:
#           By default each uses its moving chart version (the newest main):
#             APP=remote        app chart from oci://…/monorepo-public/charts/heptapedal-app,
#                               published from this repository (which pins its image);
#                               moving version 0.0.0-main; pin a build with
#                               APP_CHART_VERSION=<next>-dev.g<commit>, a release with X.Y.Z.
#             EMBEDDINGS=remote embeddings chart from oci://…/charts/heptapedal-embeddings,
#                               as the source repository published it (which pins its
#                               image); moving version `<ver>-dev`, where `<ver>` is the
#                               committed Chart.yaml `version:`.
#     e.g.  make cluster-up APP=remote EMBEDDINGS=remote
#           make baseline  APP=remote APP_CHART_VERSION=0.3.8-dev.gabc1234
#           make baseline  EMBEDDINGS=remote EMBEDDINGS_CHART_VERSION=0.2.0-dev.abc1234
#
# ROUTING selects the entry surface (default `ingress`):
#   ingress  ingress-nginx + the app's Ingress — the original local flow.
#   gateway  Envoy Gateway (Gateway API) + a local Gateway + the app's HTTPRoute,
#            for parity with production's Gateway-API routing. Reuses the same
#            host :8088 (Envoy binds the ingress-ready node's :80), so no cluster
#            recreation — switch a running cluster with `make baseline ROUTING=…`.
#     e.g.  make cluster-up ROUTING=gateway
#
# OAUTH=on also turns on OAuth for /mcp (issue #84): the app chart runs agent-auth
# alongside the app, on the same http://localhost:8088 origin. Needs
# AGENT_AUTH_SIGNING_KEY exported (see .envrc.example). Default `off`.
#     e.g.  make baseline OAUTH=on
#
# WEB=on also runs the Next frontend (specs/021-heptapedal-web-deploy): its image
# is built and loaded like the app's, and the app chart serves it on a host of its
# own, http://web.localhost:8088, beside the Leptos UI on http://localhost:8088.
# With either ROUTING. Not with APP=remote yet (its published image would need
# side-loading like the app's).
#     e.g.  make cluster-up WEB=on
#
# Any `remote` uses PRIVATE GHCR packages, so export credentials first (a GitHub
# username + a PAT with read:packages) — same idea as the Supabase env vars:
#   export GHCR_USERNAME=<github-username> GHCR_TOKEN=<pat-with-read:packages>
# The host logs both helm (OCI chart) and docker (images to side-load) into GHCR.
#
# Run from anywhere: paths resolve relative to this Makefile.

# Absolute dir of this Makefile, so targets work regardless of $PWD.
ROOT := $(patsubst %/,%,$(dir $(realpath $(lastword $(MAKEFILE_LIST)))))

# Cluster name — must match `name:` in deploy/kind/cluster.yaml.
CLUSTER ?= hepta-local
# Pin every kubectl call to this cluster's context (kind names it kind-<name>),
# so these targets never touch whatever context happens to be current.
KUBECTL := kubectl --context kind-$(CLUSTER)

# Images built locally (model baked into embeddings; the app, by Bazel) and
# loaded into the cluster rather than pulled from a registry. Keep the tag in
# step with docker-compose and the charts' values.yaml.
EMBEDDINGS_IMAGE ?= heptapedal/embeddings:local
# The app image's tag, heptapedal/app:local, is not a variable here: it is set
# in //projects/heptapedal:image_load and is what the app chart's local values
# name. APP_ARCHIVE is that image's archive, written by build-image.sh; the
# builder is what the macOS build runs in.
REPO := $(abspath $(ROOT)/../../..)
APP_ARCHIVE := $(ROOT)/.out/app.tar
# The frontend's image, heptapedal/web:local (//projects/heptapedal/web:image_load), with WEB=on.
WEB_ARCHIVE := $(ROOT)/.out/web.tar
BUILDER_IMAGE ?= heptapedal/builder:local
BUILDER_CACHE ?= heptapedal-bazel-cache

# Where each component comes from: `local` (build + kind-load) or `remote` (GHCR
# artifact, side-loaded). See the header.
APP ?= local
EMBEDDINGS ?= local

# Entry surface: `ingress` (ingress-nginx + the app's Ingress — the default local
# flow) or `gateway` (Envoy Gateway + a local Gateway API Gateway + the app's
# HTTPRoute — parity with production's Gateway-API routing). Switchable on a live
# cluster with `make baseline ROUTING=gateway` (helmfile swaps the releases); the
# URL stays http://localhost:8088 either way. Read by helmfile via `env "ROUTING"`.
ROUTING ?= ingress
export ROUTING
# OAuth for /mcp + agent-auth (`on`) or not (`off`). Read by helmfile via `env "OAUTH"`.
OAUTH ?= off
export OAUTH
# The Next frontend (`on`) or not (`off`). Read by helmfile via `env "WEB"`.
WEB ?= off
export WEB
ifeq ($(WEB),on)
ifeq ($(APP),remote)
$(error WEB=on works only with APP=local for now: the published frontend image is not side-loaded)
endif
# The frontend's image is built in the same run as the app's.
WEB_BUILD := //projects/heptapedal/web:image_load
endif
# The published charts for APP=remote / EMBEDDINGS=remote (and the image each
# pins, read from it); helmfile.yaml.gotmpl has the same defaults. Override to
# pin a build (…_CHART_VERSION=…) or point elsewhere (…_CHART=…).
#
# The app is published from this repository (specs/016-heptapedal-publish):
# 0.0.0-main is the moving version that follows main; a build is
# <next>-dev.g<commit> and a release X.Y.Z.
#
# Embeddings are not published from here yet: these are the packages of the
# repository this project was imported from, whose moving version is the
# committed Chart.yaml `version:` with `-dev`.
chart_version = $(shell awk '$$1=="version:"{print $$2; exit}' $(1))
APP_CHART ?= oci://ghcr.io/shogotsuneto/monorepo-public/charts/heptapedal-app
APP_CHART_VERSION ?= 0.0.0-main
EMBEDDINGS_CHART ?= oci://ghcr.io/shogotsuneto/charts/heptapedal-embeddings
EMBEDDINGS_CHART_VERSION ?= $(call chart_version,$(ROOT)/charts/heptapedal-embeddings/Chart.yaml)-dev
# GHCR registry + credentials for any `remote` (the private chart/image). Username
# + token come from the environment; `?=` lets `GHCR_TOKEN=… make …` work too.
GHCR_REGISTRY ?= ghcr.io
GHCR_USERNAME ?=
GHCR_TOKEN ?=

# Side-load the selected `remote` images before helmfile applies, and tell
# helmfile (via env) which releases to repoint. The two axes accumulate
# independently, so APP and EMBEDDINGS can each be local or remote.
BASELINE_DEPS :=
ifeq ($(APP),remote)
APP_REMOTE := 1
BASELINE_DEPS += app-image
endif
ifeq ($(EMBEDDINGS),remote)
EMBEDDINGS_REMOTE := 1
BASELINE_DEPS += embeddings-image
endif
# helmfile reads these from the environment; export so they reach it whether set
# here, on the command line, or already in the shell.
export APP_REMOTE APP_CHART APP_CHART_VERSION
export EMBEDDINGS_REMOTE EMBEDDINGS_CHART EMBEDDINGS_CHART_VERSION

.PHONY: cluster-up cluster-down images app-archive baseline ghcr-login app-image embeddings-image cluster-status help

help:
	@sed -n 's/^#   //p' $(lastword $(MAKEFILE_LIST))

cluster-up:
	@if kind get clusters 2>/dev/null | grep -qx $(CLUSTER); then \
		echo "cluster '$(CLUSTER)' already exists — skipping create"; \
	else \
		kind create cluster --config $(ROOT)/kind/cluster.yaml; \
	fi
	@echo "waiting for nodes to be Ready..."
	$(KUBECTL) wait --for=condition=Ready nodes --all --timeout=120s
	@$(MAKE) -s images
	@$(MAKE) -s baseline
	@echo "cluster '$(CLUSTER)' is up — try: curl -i http://localhost:8088"

# Build the local images and load them into the cluster's nodes (Kind can't pull
# local images). The first build is slow: the embeddings layer downloads the
# model (~470 MB), and the app image is a full optimized build.
#
# The app image is built by Bazel (//projects/heptapedal:image, see
# specs/015-heptapedal-image-bazel): directly on Linux; on macOS inside a Linux
# container (deploy/builder), because Bazel on macOS produces macOS programs. That
# container keeps Bazel's cache on the Docker volume $(BUILDER_CACHE), so later
# builds are incremental. The tag never changes, so the app's deployments are
# restarted to pick the new image up (a no-op before the first `baseline`; `app`
# is the release's name in helmfile.yaml.gotmpl).
ifneq ($(APP),remote)
images: app-archive
endif
images:
ifneq ($(EMBEDDINGS),remote)
	docker build --platform=linux/amd64 -t $(EMBEDDINGS_IMAGE) $(ROOT)/../docker/embeddings
	kind load docker-image $(EMBEDDINGS_IMAGE) --name $(CLUSTER)
endif
ifneq ($(APP),remote)
	kind load image-archive $(APP_ARCHIVE) --name $(CLUSTER)
ifeq ($(WEB),on)
	kind load image-archive $(WEB_ARCHIVE) --name $(CLUSTER)
endif
	-$(KUBECTL) -n hepta rollout restart deployment -l app.kubernetes.io/instance=app
endif

# The app image's archive alone, without a cluster: `docker load -i .out/app.tar` gives
# heptapedal/app:local (used to try the image against a real database, see the README).
# With WEB=on, also the frontend's, .out/web.tar (heptapedal/web:local); both archives
# are in .out/, the directory the builder container writes to.
app-archive:
ifeq ($(shell uname -s),Darwin)
	docker build -t $(BUILDER_IMAGE) $(ROOT)/builder
	@mkdir -p $(dir $(APP_ARCHIVE))
	docker run --rm \
		-v $(REPO):/src -v $(BUILDER_CACHE):/cache -v $(dir $(APP_ARCHIVE)):/out \
		-e HEPTA_BAZEL_STARTUP=--output_user_root=/cache/bazel \
		-e HEPTA_BAZEL_FLAGS=--symlink_prefix=/ \
		$(BUILDER_IMAGE) projects/heptapedal/deploy/build-image.sh /out/$(notdir $(APP_ARCHIVE)) \
		$(if $(WEB_BUILD),$(WEB_BUILD) /out/$(notdir $(WEB_ARCHIVE)))
else
	$(ROOT)/build-image.sh $(APP_ARCHIVE) $(if $(WEB_BUILD),$(WEB_BUILD) $(WEB_ARCHIVE))
endif

# Log the host into GHCR — helm (to pull the private OCI chart) and docker (to
# pull the amd64 images it side-loads). Guarded on the credentials; a prerequisite
# of the image side-loads whenever something is `remote`.
ghcr-login:
	@test -n "$(GHCR_USERNAME)" && test -n "$(GHCR_TOKEN)" || { \
		echo "a remote build needs GHCR_USERNAME and GHCR_TOKEN (a PAT with read:packages) exported"; exit 1; }
	@printf '%s' '$(GHCR_TOKEN)' | helm registry login $(GHCR_REGISTRY) -u '$(GHCR_USERNAME)' --password-stdin
	@printf '%s' '$(GHCR_TOKEN)' | docker login $(GHCR_REGISTRY) -u '$(GHCR_USERNAME)' --password-stdin

# Side-load the published amd64 app image onto the Kind nodes, exactly like the
# embeddings image (docker pull --platform=linux/amd64 + kind load) — the node
# never pulls it, so the amd64 image runs under the Docker VM's qemu emulation on
# Apple Silicon (a node registry pull would fail 'no match for platform'). The ref
# is whatever the published chart pins, read straight from its values, so it
# tracks APP_CHART_VERSION automatically.
app-image: ghcr-login
	@set -e; \
	ref=$$(helm show values $(APP_CHART) --version $(APP_CHART_VERSION) \
		| awk '$$1=="repository:"{gsub(/"/,"",$$2);r=$$2} $$1=="tag:"{gsub(/"/,"",$$2);t=$$2} END{print r":"t}'); \
	test -n "$$ref" -a "$$ref" != ":" || { echo "could not resolve the app image from $(APP_CHART):$(APP_CHART_VERSION)"; exit 1; }; \
	echo "side-loading $$ref (linux/amd64) into $(CLUSTER)..."; \
	docker pull --platform=linux/amd64 "$$ref"; \
	kind load docker-image "$$ref" --name $(CLUSTER)

# Side-load the published amd64 embeddings image, the same way as app-image: the
# ref is whatever the published embeddings chart pins, read from its values, so it
# tracks EMBEDDINGS_CHART_VERSION automatically.
embeddings-image: ghcr-login
	@set -e; \
	ref=$$(helm show values $(EMBEDDINGS_CHART) --version $(EMBEDDINGS_CHART_VERSION) \
		| awk '$$1=="repository:"{gsub(/"/,"",$$2);r=$$2} $$1=="tag:"{gsub(/"/,"",$$2);t=$$2} END{print r":"t}'); \
	test -n "$$ref" -a "$$ref" != ":" || { echo "could not resolve the embeddings image from $(EMBEDDINGS_CHART):$(EMBEDDINGS_CHART_VERSION)"; exit 1; }; \
	echo "side-loading $$ref (linux/amd64) into $(CLUSTER)..."; \
	docker pull --platform=linux/amd64 "$$ref"; \
	kind load docker-image "$$ref" --name $(CLUSTER)

# Apply the declarative Helm releases and block until they're ready (the
# releases set `wait: true`). Idempotent: helmfile reconciles to the declared
# state via helm-diff, so re-running is a no-op when nothing changed (e.g. after
# bumping a pinned chart version). Requires helm + helmfile + the helm-diff
# plugin (see README). Any `remote` first side-loads the published image(s).
#
# --skip-diff-on-install: helmfile diffs every release up front, before syncing
# any. In ROUTING=gateway mode the `app`/`gateway` releases carry Gateway API
# objects (HTTPRoute, Gateway, EnvoyProxy) whose CRDs the `envoy-gateway` release
# installs — but on a fresh cluster those CRDs don't exist yet at diff time, so
# the diff fails "no matches for kind HTTPRoute … ensure CRDs are installed".
# `needs:` orders the *sync* correctly (CRDs first), and this skips the pre-sync
# diff for not-yet-installed releases so the CRD/CR chicken-and-egg can't trip it.
# Harmless otherwise: it only skips the (empty) diff of brand-new releases.
baseline: $(BASELINE_DEPS)
	helmfile --kube-context kind-$(CLUSTER) -f $(ROOT)/helmfile.yaml.gotmpl apply --skip-diff-on-install

cluster-down:
	kind delete cluster --name $(CLUSTER)

# Routing namespaces to show in cluster-status, per ROUTING.
ifeq ($(ROUTING),gateway)
ROUTING_NS := envoy-gateway-system gateway
else
ROUTING_NS := ingress-nginx
endif

cluster-status:
	$(KUBECTL) get nodes -o wide
	$(KUBECTL) get pods --namespace hepta
	@for ns in $(ROUTING_NS); do echo "--- $$ns ---"; $(KUBECTL) get pods --namespace $$ns; done
