# Implementation Plan: Build heptapedal's Application Image with Bazel

**Branch**: `feature/015-heptapedal-image-bazel` | **Date**: 2026-12-18 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/015-heptapedal-image-bazel/spec.md`

## Summary

`//projects/heptapedal:image` assembles the application image from the repository's build outputs
(the two programs and the site built with `-c opt`, the migrations, an `sqlx` command built from
crates.io) on Google's distroless base, pinned by digest. A test unpacks the image and checks its
files and settings, and starts each program with the image's own loader and libraries. The deploy
Makefile builds the image's archive with Bazel (inside a Linux container on macOS) and loads it into
the Kind cluster. The old Dockerfile goes. A prototype built the image and passed these checks in the
agent container ([research.md](research.md)).

## Technical Context

**Language/Version**: Starlark (Bazel 9.3.3), Bash, Make; Rust 1.96.0 for the `sqlx` command

**Primary Dependencies**: rules_oci 2.3.5, rules_pkg 1.4.0, sqlx-cli =0.8.6 (the library's version),
`gcr.io/distroless/cc-debian13` by digest

**Storage**: N/A

**Testing**: `bazel test //...` (image check, unit test of the check script); the maintainer's host
check for the cluster

**Target Platform**: Linux arm64 and x86-64 images; built on Linux, or on macOS through a Linux
container

**Project Type**: build rules and local deployment tooling

**Performance Goals**: SC-003 (a change into the running cluster in 5 minutes, warm), SC-004 (CI
under 10 minutes with `main`'s cache)

**Constraints**: no container runtime in CI's tests or the agent container; the image's interface to
the charts does not change ([contracts/image.md](contracts/image.md))

**Scale/Scope**: one image (about 72 MB), one new tool crate, one Makefile

## Constitution Check

- **I. Bazel decides**: the image is a Bazel target and its check a Bazel test. The Makefile only
  calls Bazel and `kind`; it adds no build logic of its own.
- **II. One version**: `sqlx-cli` is pinned to the `sqlx` library's version in the root `Cargo.toml`;
  a test keeps them equal, as for wasm-bindgen. The base image is pinned by digest in `MODULE.bazel`.
- **III. Projects are separate**: targets live in `projects/heptapedal/`; the tool crate in `tools/`,
  like wasm-bindgen's.
- **IV. Public**: nothing private is added. Registry names of the source's published artifacts stay
  as they are in the Makefile (part 3b decides them).
- **V. No generated code; lockfiles committed**: `Cargo.lock`, `cargo-bazel-lock.json`,
  `MODULE.bazel.lock` change and are committed.
- **VI. Test first**: the check script gets a unit test seen to fail first; the image test is seen to
  fail on deliberate breaks (a missing file, a wrong user, a wrong base).
- **Roles**: the host check is manual work a person confirmed (spec, "Who Does What").

No deviation.

## Project Structure

```text
MODULE.bazel                          # rules_oci, rules_pkg, the base image; tools/sqlx manifest
Cargo.toml, Cargo.lock, cargo-bazel-lock.json, MODULE.bazel.lock
.devcontainer/init-firewall.sh        # gcr.io (done, with the maintainer)
tools/sqlx/                           # the sqlx command, as tools/wasm-bindgen
tools/repo/                           # the version check extended to sqlx-cli
projects/heptapedal/
├── BUILD.bazel                       # image, image_load, image_test
├── build/opt.bzl                     # files built with -c opt whatever the build's mode
├── build/check_image.sh (+ test)     # the image check
├── crates/agent-auth/BUILD.bazel     # its migrations as a filegroup
├── deploy/Makefile                   # images: Bazel instead of docker build
├── deploy/builder/Dockerfile         # macOS only: the Linux container Bazel runs in
├── deploy/README.md, README.md, CLAUDE.md
└── docker/app/, .dockerignore        # removed
README.md                             # roadmap
```

## Complexity Tracking

| What | Why | Simpler alternative rejected because |
|---|---|---|
| The programs are built a second time with `-c opt` for the image | The image must hold optimized programs whatever mode the tests use | Building everything with `-c opt` slows every test run and loses debug assertions |
| A Linux container for the build on macOS | Bazel on macOS produces macOS programs | Cross-compiling needs a C toolchain and system libraries for Linux on the Mac (research R6) |
