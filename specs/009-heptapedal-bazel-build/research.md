# Research: Build and Test heptapedal's Native Crates with Bazel

"Tried" means tried in a throwaway clone in the agent container (Linux arm64) on 2026-12-17.

## R1. External crates under Bazel

- **Decision**: `crate_universe`'s `crate.from_cargo` reads the root `Cargo.toml`, the crates'
  manifests and `Cargo.lock`. It writes `cargo-bazel-lock.json`, which is committed.
- **Rationale**: Cargo and Bazel read the same versions (constitution II). It is part of
  `rules_rust`, already pinned here, and `MODULE.bazel` already names it as the plan.
- **Why the extra lockfile**: without it, the generated data goes into `MODULE.bazel.lock`, which
  grew to 1.8 MB. With it, that file is 51 KB and the new one 616 KB. Diffs of Bazel modules and of
  crates stay apart.
- **Stale lockfiles** (FR-010): tried. A version changed in `Cargo.toml` alone fails with
  `--lockfile_mode=error`, which CI uses. Found during implementation: a change to `Cargo.lock` alone
  does not fail. Bazel goes on building the versions in `cargo-bazel-lock.json`, so an update bot's
  pull request would pass without its new versions being tried. A test,
  `//tools/repo:crate_lockfiles_test`, therefore compares the crates in the two lockfiles.
- **Updating a crate**: edit the root `Cargo.toml`, then
  `CARGO_BAZEL_REPIN=1 bazel build --nobuild //...`, and commit the lockfiles.
- **Consequence for the update bot**: Renovate updates `Cargo.toml` and `Cargo.lock` but cannot run
  the command above. CI therefore fails on its crate pull requests, including the weekly lockfile
  refresh when it moves a crate, until a person or an agent runs the command on that branch. This is
  documented. Running it inside Renovate's workflow needs Bazel there and permission to run commands,
  so it is left as a follow-up.
- **Platforms**: Linux x86-64 and arm64, and macOS arm64. Part 2 adds wasm.
- **Alternatives considered**: vendoring crates (several hundred packages in a public repository);
  hand-written targets for external crates (not maintainable).

## R2. The root workspace

- **Decision**: the root `Cargo.toml` lists the eight crates by path and takes over
  `[workspace.dependencies]`, `[profile.release]` and, temporarily, the cargo-leptos settings with
  paths changed to `projects/heptapedal/...`. `Cargo.lock` moves unchanged.
- **Tried**: Cargo accepts the moved lockfile with `--locked`.
- **One exception to remove**: `app` names its own `uuid` version, to avoid the `v4` feature, which
  does not build for wasm. The root entry drops `v4`, and the crates that need it ask for it.
- **Check**: a new test fails when a `Cargo.lock` or a `[workspace]` exists outside the root, or when
  a crate names an external version. It skips projects Bazel does not load.
- **Alternatives considered**: a workspace per project (forbidden by constitution II).

## R3. OpenSSL

- **Finding**: only `sqlx`, for TLS to Postgres, needs OpenSSL. HTTP requests already use rustls. The
  build fails without the system's OpenSSL headers (tried).
- **Decision**: `sqlx` uses rustls with the operating system's certificate store:
  `runtime-tokio` and `tls-rustls-ring-native-roots` instead of `runtime-tokio-native-tls`.
- **Effect**: no crate is added to the lockfile. OpenSSL's crates and those only they needed
  disappear, and nothing from the system is needed. `sqlx` and `reqwest` each choose their own
  cryptography provider explicitly, so having two does not cause a failure at run time.
- **Risk**: this changes how the application connects to its database. As before, certificates are
  checked against the system's store when the connection asks for it. rustls is stricter: it has no
  TLS 1.1 or older, and refuses some old certificate forms. It was not tried against a Postgres
  server with TLS. No release is made from here before part 3, which must check it against the real
  database.
- **Alternatives considered**:
  - building OpenSSL from source with the crate's `vendored` option: no change for the application,
    but needs perl and make from the system, and slows every build without a cache;
  - OpenSSL from the Bazel registry: needs special wiring for one crate, and cargo builds would still
    use the system's;
  - installing the headers in CI and the container: against FR-004.

## R4. Keeping the server and browser features apart

- **Finding**: `crate_universe` resolves features for the whole workspace. `leptos` was built with
  both `ssr` and `hydrate`, because `frontend` asks for `hydrate` (tried). The two are meant to
  exclude each other, so the server would run code it never ran before.
- **Decision**: `frontend`'s dependencies move under `[target.'cfg(target_arch = "wasm32")']`, and
  its function is compiled only for wasm.
- **Tried**: native builds then get `ssr` only, and `frontend` still passes clippy for wasm.
- **Alternatives considered**: leaving `frontend` out of the workspace (cargo-leptos needs it there);
  a second set of crates (two versions of the dependency graph to keep).

## R5. Test keys

- **Decision**: tests generate P-256 keys with the `p256` crate, once per test run, and take the
  public values from them. `server` gets `p256` and `base64` as test dependencies; both are already
  in the workspace.
- **Tried**: all 84 tests pass. Only inputs changed, no assertion.
- **The `jwks` test helper**: `agent-auth` and `server` tests need `jwks` with its `test-util`
  feature. A second, test-only target provides it, so the helper never reaches a binary.
- **Alternatives considered**: a key file made by a build step (more parts, and a key on disk);
  committing new keys (the secret scan would need an exception).

## R6. Saying that a project is half integrated

- **Decision**: a README entry has one of two forms
  ([contract](contracts/not-yet-integrated-list.md)). A project in `.bazelignore` has today's form. A
  project Bazel loads adds `; missing: <what>`.
- **Limit**: the check cannot notice that a half-integrated project's entry was deleted, because an
  integrated project has none. Review covers that.
- **Alternatives considered**: a second marker file (one more place to keep equal).

## R7. Local web development until part 2

- **What changes**: the settings are at the root, so `cargo leptos` gets `--manifest-path`. Changing to
  the root instead would make direnv unload the project's `.envrc`; `scripts/preview.sh` can, because
  direnv does not act inside a script. The wasm target must be added for this repository's Rust version
  (both found in the first host check). Migrations still run in the project.
- **Needed once or repeatedly** (FR-019a): once. This change moves the settings, and part 2 replaces
  them. The maintainer pastes one block on the host ([quickstart](quickstart.md)).
- **The repeated part runs in the container today**: until part 2, a change to `app`, `frontend` or
  their dependencies can break the browser half without Bazel noticing. This command finds compile
  errors and lint, as the source's CI did, and took 21 s (tried). It needs only the Rust wasm target,
  from a host that is already allowed:
  `cargo clippy --locked -p hepta-frontend --target wasm32-unknown-unknown -- -D warnings`.
  `CLAUDE.md` asks for it after such changes.
- **No change to the network limits is proposed.** If part 2 is delayed and the full check is needed
  often, the proposal is to pin `cargo-leptos` in `.mise.agent.toml`, so that the image brings it.
- **Checked on the host** (macOS): `cargo leptos` with the settings at the root serves the page and its
  style, script and wasm files, with no error in the browser console. It could not be tried in the
  container, where the agent's permission check refused to download and run its release binary.

## R8. CI time and cache

Measured on Linux arm64 with 4 parallel jobs. CI's x86-64 machine will differ, so the pull request
records its real times (FR-021).

| Run | Test | Lint |
|---|---|---|
| no cache | 3 min 9 s | 3 s |
| `main`'s cache, one line changed in `core` | 18 s | 3 s |

Downloads were already cached locally, so they are not in these times. The build cache is 1.4 GB,
about 0.5 GB compressed.

- **Decision**: no remote cache. Even if CI is several times slower, an ordinary pull request stays
  well under 10 minutes.
- **Two caches**, both restored everywhere and saved only on `main`:
  - downloads: keyed by the lockfiles, with no fallback, so that old downloads do not pile up. Only the
    files as downloaded (0.5 GB): Bazel's unpacked copies next to them are 2.3 GB, and unpacking again
    takes a few seconds;
  - build results: one per commit on `main`, falling back to the latest.
- **Size limit**: after the build on `main`, files the build did not use are deleted, so the cache
  holds one build. Tried: after trimming, the next build still found everything. If the build cache is
  still over 3 GB, it is not saved and the run shows a warning.
- **Why not Bazel's own size limit**: it trims only when the Bazel server is idle, which CI never is.
- **Until the workflow is pushed**: the current one works but saves a larger cache per commit, so the
  diff is handed over with the implementation, not after it.

## R9. Files, documents and update-bot rules

- **Deleted**: `.github/` and `renovate.json5` in the project.
- **Update-bot rules moved to the root**: `leptos` with `wasm-bindgen` as one group, `rmcp` alone with
  its note, non-major crate updates as one group, no updates for the project's own images, and none
  for the Postgres image, whose next tag is a data migration.
- **Documents**: commands run from the root, or say where they run. The deployment README's links to
  workflows point to the import commit, and it says that the local application image cannot be built
  until part 3. `APP=remote`, which uses images published earlier by the source, is not affected.
- **Licence**: the root's `LICENSE` text.
