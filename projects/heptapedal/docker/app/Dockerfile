# Does not build from this repository yet: it copies the project directory, and the Cargo workspace is
# now in the repository's root (specs/009-heptapedal-bazel-build, FR-019).
#
# The Heptapedal app (the `hepta` server: Leptos SSR + /api + /mcp), built with
# cargo-leptos. Multi-stage: a Rust builder compiles the native binary, the wasm
# hydrate bundle, and the Tailwind CSS (cargo-leptos drives all three), then a
# slim runtime ships just the binary + site assets. The image also carries
# sqlx-cli + the migrations so a migrate Job (see the chart) can apply the schema.
#
# The same image carries the agent authorization server (`hepta-agent-auth`,
# issue #84) and its own migrations: a separate process with its own database,
# run by the chart as a separate Deployment, but released in step with hepta
# (the two sides of the OAuth contract change together).
#
# Built for the host architecture (arm64 on Apple Silicon) — unlike the embeddings
# image, the Rust binary compiles natively, so it runs in Kind without emulation.
FROM rust:1-bookworm AS builder

# openssl-sys (reqwest default-tls) needs these at build time.
RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config libssl-dev \
    && rm -rf /var/lib/apt/lists/*

# The two build tools, installed before copying sources so they stay cached
# across code changes. cargo-leptos drives the full-stack build; sqlx-cli runs
# the migrations from the runtime image (rustls feature avoids an openssl dep).
RUN rustup target add wasm32-unknown-unknown
RUN cargo install cargo-leptos --locked
RUN cargo install sqlx-cli --no-default-features --features postgres,rustls --locked

WORKDIR /app
COPY . .
# Produces target/release/hepta (bin-exe-name) and target/site (site-root).
RUN cargo leptos build --release
RUN cargo build --release -p hepta-agent-auth

FROM debian:bookworm-slim AS runtime
# ca-certificates + libssl3 for the runtime TLS (reqwest → Supabase JWKS/GoTrue).
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /app/target/release/hepta /app/hepta
# hash.txt records the content hashes of the bundle (js/wasm/css). leptos reads
# it from *next to the binary* (current_exe().parent()), so it must sit beside
# /app/hepta — and LEPTOS_HASH_FILES=true below must be set, or leptos emits the
# unhashed `/pkg/hepta.{js,wasm,css}` names that don't exist on disk (404).
COPY --from=builder /app/target/release/hash.txt /app/hash.txt
COPY --from=builder /app/target/site /app/site
COPY --from=builder /usr/local/cargo/bin/sqlx /usr/local/bin/sqlx
COPY --from=builder /app/migrations /app/migrations
COPY --from=builder /app/target/release/hepta-agent-auth /app/hepta-agent-auth
COPY --from=builder /app/crates/agent-auth/migrations /app/agent-auth/migrations

# Leptos reads its runtime config from these (there's no Cargo.toml in the
# image), matching the [[workspace.metadata.leptos]] values. Listen on all
# interfaces so the Service can reach it; LEPTOS_HASH_FILES mirrors the build's
# `hash-files = true` so the emitted asset URLs match the hashed filenames.
ENV LEPTOS_OUTPUT_NAME=hepta \
    LEPTOS_SITE_ROOT=site \
    LEPTOS_SITE_PKG_DIR=pkg \
    LEPTOS_SITE_ADDR=0.0.0.0:3000 \
    LEPTOS_ENV=PROD \
    LEPTOS_HASH_FILES=true

# Not root: nothing here needs it (port 3000, no writes to disk). Numeric, so
# Kubernetes' `runAsNonRoot` can verify it; the chart sets the same uid.
USER 10001:10001

EXPOSE 3000
CMD ["/app/hepta"]
