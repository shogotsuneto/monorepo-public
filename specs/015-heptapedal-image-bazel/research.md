# Research: heptapedal's application image under Bazel

A prototype in the agent container (Linux arm64) built the image and ran the checks below.

## R1. Rules: rules_oci and rules_pkg

- **Decision**: `oci_image` (rules_oci 2.3.5) over one layer made by `pkg_tar` (rules_pkg 1.4.0);
  `oci_load`'s `tarball` output is the archive `kind load image-archive` takes.
- **Rationale**: no container runtime is needed to build or to inspect the result; the output is a
  directory in OCI layout that a test can read.
- **Rejected**: keeping a Dockerfile that copies Bazel's outputs (needs a runtime to build, and
  cannot be checked by `bazel test`); rules_img (younger, 0.3.x).

## R2. The base image

- **Decision**: `gcr.io/distroless/cc-debian13`, pinned by the digest of its index
  (`sha256:d3060f1f…`), for `linux/amd64` and `linux/arm64/v8`. The maintainer chose distroless over
  a third party's Debian image on ghcr.io and allowed `gcr.io` in the agent container's firewall
  (layers are served by `gcr.io` itself; no other host is needed).
- **Why Debian 13 and not 12**: the programs are linked against the build machine's C library. Built
  in the agent container (2.41) they ask for 2.38 (`sqlx`: 2.39); Debian 12 has 2.36 and would refuse
  them at start. Debian 13 has 2.41; CI's runners have 2.39.
- **Risk**: a build machine with a newer C library than the base produces an image that cannot start.
  R5's test catches it at build time. A fixed system root for the compiler would remove the risk; it
  is not done here.
- The programs need only the C library, `libgcc` and CA certificates (no OpenSSL since
  specs/009-heptapedal-bazel-build): `cc` is the smallest distroless image with them. It has no shell;
  the charts call programs directly, never through a shell.
- The source's image was `debian:bookworm-slim` with `libssl3`; neither is needed.

## R3. The sqlx command

- **Decision**: `tools/sqlx`, a crate of ours whose `main` calls the `sqlx-cli` library, pinned to
  `=0.8.6`, the `sqlx` library's version, with `postgres` and `rustls` only — the same pattern as
  `tools/wasm-bindgen` (specs/012-heptapedal-site-bazel/research.md R2). The version check of part 2
  is extended to this pair.
- 171 lines are added to `Cargo.lock`; no existing version changes (prototype).
- **Rejected**: downloading a prebuilt `sqlx`: upstream publishes none.

## R4. Always optimized

- **Decision**: a small rule, `opt_files`, whose inputs are built with `-c opt` through a
  configuration transition; the image takes the programs, `sqlx` and the site through it.
- **Cost**: CI builds the programs twice (tests in the default mode, the image optimized). Measured
  in implementation; SC-004 is checked after the merge.
- **Rejected**: an image that follows the build's mode: a person's `make images` would ship an
  unoptimized 11 MB wasm unless they remembered a flag.
- **Differs from the source's release build**: the root `Cargo.toml` has `[profile.release]` with
  `lto = true` and `codegen-units = 1`, which the removed Dockerfile used through
  `cargo leptos build --release`. rules_rust does not read Cargo profiles, so `-c opt` gives the
  optimization level without either. This was not a decision: it went unnoticed while planning and
  was found in review. rules_rust has settings for both (`@rules_rust//rust/settings:lto` and
  `:codegen_units`), which `opt_files`' transition could set. Their cost in build time and their
  effect on size and speed are not measured. Left for part 3b, which publishes the image; the same
  holds for the browser's wasm (part 2).

## R5. The image check

- **Decision**: `image_test` reads the OCI layout: the configuration (user, port, working directory,
  command, the `LEPTOS_*` settings), the files and their modes after unpacking all layers, that the
  site's names match `hash.txt` (part 2's `check_site.sh`), and that each program starts with the
  image's own loader and libraries: `sqlx --version` prints its version, and the two servers stop at
  their first missing setting rather than at a loader error.
- Prototype: all three start under the Debian 13 base; under Debian 12 they would not (R2).
- **Rejected**: container-structure-test (needs a runtime for commands); starting a database in CI
  to run the migrations (the host check runs them in the cluster).

## R6. macOS

- **Decision**: on macOS the Makefile runs the same Bazel command inside a Linux container
  (`deploy/builder/Dockerfile`: Debian 13, a C toolchain, bazelisk), with the repository mounted, a
  named volume for Bazel's cache, and `--symlink_prefix=/` so that no `bazel-*` link is written into
  the person's checkout. The archive is copied to an ignored directory and loaded with `kind`. On
  Linux the Makefile calls Bazel directly.
- **Rationale**: Docker is already required for Kind, so nothing new is installed. The container's
  processor type is the Mac's, which is the Kind nodes' type.
- **Rejected**: building for Linux from macOS: Rust can, but several crates compile C code and link
  against the C library, which needs a C toolchain and a system root for Linux on the Mac. That is a
  larger change with its own risks; it can replace the container later without changing the command.
- **Not tried here**: the agent container has no Docker. The first run is the maintainer's host check.

## R7. What stays, what goes

- Goes: `docker/app/Dockerfile` and `.dockerignore` (it only served that build).
- Stays: `docker/embeddings/`, `docker/init.sql`, the charts (comments updated), the Makefile's
  options for published artifacts.
- Part 3b: publishing, tags, registry names, processor types to publish, the TLS check against the
  real database (specs/009-heptapedal-bazel-build/research.md).

## R8. Reproducibility

- The layer and the image are deterministic given their inputs. The server binary is not byte-for-
  byte reproducible across clean builds (noted in part 2); so two clean builds give different image
  digests. This matters when digests are published (part 3b), not for a local cluster.

## R9. A rebuilt image in a running cluster

- The local tag does not change (`heptapedal/app:local`), so pods keep the image they started with
  after a new one is loaded. `make images` restarts the application's deployments when they exist,
  so that "build again, see the change" (spec, User Story 2) is one command.

## R10. Times and results (agent container, Linux arm64)

| What | Result |
|---|---|
| `bazel test //...`, no cache at all (part 2: 227 s) | 290 s, 35 tests pass |
| The image's archive after a one-line change in a page (`build-image.sh`) | 38 s |
| The image | 72 MB; archive 75 MB |

- The 63 s over part 2 are the second, optimized build of the programs and the `sqlx` command (R4).
- `image_test` failed on each deliberate break and passed after reverting: the agent authorization
  server's migrations left out of the layer; the user changed; `LEPTOS_HASH_FILES` changed; the base
  switched to Debian 12 (all three programs then fail to start, as R2 predicted).

### The maintainer's host check (macOS, Apple silicon, Docker Desktop)

| What | Result |
|---|---|
| `make cluster-up` from nothing (new cluster, new builder image, empty Bazel cache) | 7 min 39 s; Bazel's part 265 s |
| `make images baseline` after a one-line change in a page | 42 s; Bazel's part 35 s (SC-003: at most 5 minutes) |

- All pods ran; the login page loaded with its styles and the browser's console showed no error.
- The builder container needed no change. Nothing was written into the checkout except the ignored
  `deploy/.out/`.
