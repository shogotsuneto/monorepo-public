# macOS only: the Linux container in which the deploy Makefile runs Bazel to build the application
# image. Bazel on macOS produces macOS programs; the image needs Linux ones
# (specs/015-heptapedal-image-bazel/research.md, R6). On Linux the Makefile calls Bazel directly.
#
# Debian 13, like the image's base: the programs are linked against this container's C library, which
# must not be newer than the base's (research.md, R2).
FROM debian:trixie-slim

# build-essential: the C toolchain rules_rust links with. python3 and git: used by Bazel rules.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl git build-essential python3 \
    && rm -rf /var/lib/apt/lists/*

# bazelisk at the version of the repository's .mise.toml (//tools/repo:policy_test keeps the two
# equal: change the version and both checksums together); it reads .bazelversion for Bazel's.
ARG BAZELISK_VERSION=1.30.0
ARG BAZELISK_SHA256_ARM64=b2bcc040c213b44586b121bda6d983c35df121b917c3a7a66fb16f2fa0df1a4f
ARG BAZELISK_SHA256_AMD64=a248ae2b2b62b5baebb748f6fba7203bff1a27e5d01b55399a8406744cb539e8
RUN set -eu; \
    case "$(dpkg --print-architecture)" in \
      arm64) arch=arm64 sum=$BAZELISK_SHA256_ARM64 ;; \
      amd64) arch=amd64 sum=$BAZELISK_SHA256_AMD64 ;; \
      *) echo "unsupported architecture" >&2; exit 1 ;; \
    esac; \
    curl -fsSL -o /usr/local/bin/bazel \
      "https://github.com/bazelbuild/bazelisk/releases/download/v${BAZELISK_VERSION}/bazelisk-linux-${arch}"; \
    echo "${sum}  /usr/local/bin/bazel" | sha256sum -c -; \
    chmod 0755 /usr/local/bin/bazel

# Everything Bazel keeps lives on the cache volume the Makefile mounts at /cache.
ENV BAZELISK_HOME=/cache/bazelisk \
    HOME=/cache/home
WORKDIR /src
