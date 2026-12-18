# Research: Build heptapedal's Browser Bundle with Bazel

Tried in a throwaway work tree before this plan was written (agent container, Linux arm64, 6 jobs).
Everything below marked "tried" was built there; the stylesheet and the optimizer were not, see R6
and R7.

## R1. Two crate universes: the root one and a browser-only one

- **Decision**: the browser half (`app` with `hydrate`, and `frontend`) takes its external crates from
  a second `crate_universe` repository, `@crates_wasm`. It is generated with `crate.from_specs` from a
  short list of the browser half's direct dependencies, and has its own lockfiles,
  `Cargo.wasm.lock` and `cargo-bazel-lock-wasm.json`. `Cargo.wasm.lock` is made from a copy of the root
  `Cargo.lock`, so Cargo keeps the root's versions; a test checks that every package in it has the
  same version in `Cargo.lock` (R9).
- **Why**: some of the browser half's dependencies are macros that run at compile time. They are
  compiled once, for the machine that builds, and their features come from the whole workspace.
  `server_fn_macro` with the server's `ssr` feature writes server code into every `#[server]`
  function, so the browser half did not compile (tried). Cargo avoids this because `cargo-leptos`
  builds the browser half in a separate Cargo run. A second universe resolves only the browser
  half's graph, so its macros get `hydrate` alone (tried: `leptos_macro` has only `hydrate`,
  `server_fn` only `browser` and `form-redirects`).
- **Alternatives tried**:
  - adding the wasm platform to the root universe: `leptos` got `ssr` and `hydrate` together on
    wasm;
  - in addition, limiting the native crates' dependencies to non-wasm targets: 28 crates with wrong
    features went down to 11, but the compile-time macros kept `ssr`;
  - `crate.from_cargo` over the two browser manifests only: fails, because they inherit versions from
    the root workspace (`foo.workspace = true`);
  - the same with the root `Cargo.lock` and `skip_cargo_lockfile_overwrite`: fails inside
    `crate_universe` while it resolves the compile-time macros.
- **Cost**: the browser half's direct dependencies are listed twice, in their `Cargo.toml` (for Cargo
  and IDEs) and as `crate_wasm.spec` lines in `MODULE.bazel`. A missing line fails the build with an
  unresolved label, and a second test (`//tools/repo:wasm_specs_test`, added during the review of the
  plan) compares the names with the crates' `Cargo.toml`: `app`'s non-optional dependencies and
  `frontend`'s wasm dependencies. Versions are not written there (`"0.8"`-style requirements); they
  come from `Cargo.lock`. Macros, build scripts and their dependencies (`syn`, `quote`, …) are built
  for the build machine in both universes: 94 crates on the browser side in the prototype, most of
  them identical to the root universe's. That is paid once per cold build and then cached.
- **Updating a crate**: one script, `tools/repo/repin.sh`, runs the existing repin, copies
  `Cargo.lock` to `Cargo.wasm.lock`, and repins again. README "Updating a crate" and the test's
  failure message name it.

## R2. The wasm-bindgen command at the library's version

- **Decision**: build the command from source, from the root workspace. A small crate,
  `tools/wasm-bindgen/`, depends on `wasm-bindgen-cli` (`=0.2.130`, without default features) and
  calls its `run_cli_with_args`. The root `Cargo.toml` writes the version next to `wasm-bindgen`'s.
- **Why**: `rules_rust`'s own wasm-bindgen rules pin the command at 0.2.121; the library here is
  0.2.130, and the two must be equal. This keeps the version in one file and the command's
  dependencies in the one `Cargo.lock` (constitution II).
- **Tried**: `Cargo.lock` gains 63 packages; no existing version changes. The command reports
  `wasm-bindgen 0.2.130` and turns the wasm into `hepta.js` and `hepta_bg.wasm` in 3 s.
- **Mismatch** (FR-005): both crates require the same exact `wasm-bindgen-shared`, so Cargo refuses a
  lockfile where they differ. A test also compares the two versions in `Cargo.lock` and names both
  in its message (R9).
- **Alternatives**: the official prebuilt command from GitHub (fast, but a second place for the
  version, and a download permission, see R6); `rules_rust_wasm_bindgen` with our own toolchain (an
  extra module with browser-test downloads we do not use; its rule is replaced by R5's).

## R3. Server function names must not depend on the build directory

- **Found while trying**: each `#[server]` function's URL ends in a hash of the crate directory's
  absolute path and the module path. Bazel compiles each crate in its own sandbox, so the path
  differs between builds and between the server and the browser half. The browser would call names
  the server does not know (every call answers 404), and the wasm differed on every clean build.
- **Decision**: `server_fn` reads a fixed key instead of the path when `SERVER_FN_OVERRIDE_KEY` is
  set: an annotation sets it while `server_fn_macro` is compiled, and both `app` targets set the same
  value (`hepta-app`).
- **Tried**: two clean builds give the same wasm; the server and the browser half carry the same 12
  names.
- **Also seen**: the native server binary still differs between clean builds. Nothing consumes it
  yet; part 3 (images) is where it would matter, and is noted there.

## R4. One crate needs a Cargo variable Bazel does not set

`wasm_split_helpers` (pulled in by `leptos`) reads `CARGO_MANIFEST_PATH` while compiling. An
annotation sets a fixed value for it in `@crates_wasm` (tried).

## R5. The site rule

- **Decision**: a Starlark rule in the project, `leptos_site` (`projects/heptapedal/build/site.bzl`),
  with a shell script that assembles the directory:
  1. a transition builds `frontend` for `wasm32-unknown-unknown`;
  2. wasm-bindgen (`--target web`) writes the script and the WebAssembly;
  3. Tailwind writes the stylesheet from `style/input.css` (R6);
  4. each of the three files gets the first 16 hex digits of its SHA-256 in its name, and
     `hash.txt` gets one line per file (`js: …`, `wasm: …`, `css: …`), the format the server reads
     (`leptos` 0.8.23, `leptos_meta` 0.8.7);
  5. the static files from `public/` are copied.

  With `-c opt`, step 2 is followed by the optimizer (R7) and Tailwind minifies.
- **Outputs**: the directory `site/` and `hash.txt` next to it (contract: [site.md](contracts/site.md)).
- **Lint**: the rule applies `rules_rust`'s clippy and rustfmt aspects to `frontend` and `app_hydrate`
  in the wasm configuration, and passes their checks on in the output groups the lint build asks for.
  So `bazel build --config=lint //...` covers them with no change to CI (tried: a lint violation in
  `frontend`, and one in `hydrate`-only code of `app`, each fail the lint build).
- **Wasm-only targets**: `frontend` and `app_hydrate` are marked compatible with wasm only, so `//...`
  does not also build them natively. This needs `bazel_dep(name = "platforms")`, already in the graph
  at 1.1.0.
- **Tried**: the directory without the stylesheet, in 49 s from a cold cache.

## R6. Tailwind's command

- **Decision**: Tailwind's standalone command (v4, the major version `style/input.css` is written for; the latest v4 release at implementation), downloaded per
  platform (Linux x64 and arm64, macOS arm64) with `http_file` and a SHA-256 in `MODULE.bazel`.
  It is a tool Bazel downloads for a build step, so its version goes in `MODULE.bazel` with the
  modules and toolchains (constitution II), not in `.mise.toml`, which pins what people run.
  `@source "../crates"` in `style/input.css` is relative, so the rule gives the action the crates'
  sources at their usual paths.
- **Permission needed**: it is published only as a GitHub release of Tailwind's repository. The
  firewall already allows GitHub's release domains, but the agent's rules forbid using GitHub for any
  repository other than this one unless a person asks. The agent asks the maintainer to allow reading
  that release page (version and checksums) and the downloads by Bazel. Not tried until then.
- **Updates**: the update bot cannot change a checksum, so the pin's comment says how to update it.
- **Alternatives**: the npm packages (`@tailwindcss/cli`) need Node.js rules in Bazel; building
  Tailwind's Rust core from source does not give the command.

## R7. The optimizer for the release-like build

- **Decision**: Binaryen's `wasm-opt` (`-Oz`), run only with `-c opt`, as a prebuilt release from
  GitHub pinned like Tailwind (same permission).
- **Fallback**: the `wasm-opt` crate (0.133.0) builds Binaryen from C++ source through Cargo; it
  avoids GitHub but compiles for minutes and needs a C++ compiler on the host.
- **Measured without it** (tried): `-c opt` builds the wasm in 38 s from a warm native cache; after
  wasm-bindgen it is 3.6 MB (0.80 MB gzipped), against 10.9 MB for the default build. The optimizer's
  effect is measured once in the container (SC-006).

## R8. Running the site locally

- **Decision**: `bazel run //projects/heptapedal:serve`, an `sh_binary` whose script starts the server
  from the build with:
  `LEPTOS_OUTPUT_NAME=hepta`, `LEPTOS_SITE_ROOT` = the built `site/`, `LEPTOS_SITE_PKG_DIR=pkg`,
  `LEPTOS_HASH_FILES=true`, `LEPTOS_HASH_FILE_NAME` = the absolute path of `hash.txt`, and
  `LEPTOS_SITE_ADDR` defaulting to `127.0.0.1:3000`. Each can be overridden from the shell.
- **Why these**: the server reads its settings from the environment (`get_configuration(None)`), and
  looks for `hash.txt` next to its own binary unless given an absolute path; `cargo-leptos` set these.
- **Environment**: `bazel run` passes the shell's environment to the program (tried), so `.envrc`
  provides `DATABASE_URL` and `RUST_LOG` as before.
- **Build modes**: `-c dbg` and `-c opt` work as for any target.
- **Watching**: none now. If wanted later, pin `watchexec` (or `ibazel`) in `.mise.toml` and run, for
  example, `watchexec -r -w projects/heptapedal -- bazel run //projects/heptapedal:serve`. The project
  README says so.
- **Database**: unchanged (Docker Compose, then `sqlx migrate run` in the project).

## R9. Checks

| Check | What it fails on | Seen failing first by |
|---|---|---|
| `//projects/heptapedal:site_test` | a missing or empty file, a name that does not match `hash.txt`, a hash that does not match the contents | test cases on hand-made directories, then a broken copy step |
| `//tools/repo:wasm_lockfile_test` | a package in `Cargo.wasm.lock` absent from `Cargo.lock` or at another version; `wasm-bindgen` and `wasm-bindgen-cli` at different versions | test cases on small lockfiles |
| `bazel test //...` | the browser half does not compile for wasm | a wasm-only compile error |
| `bazel build --config=lint //...` | clippy or rustfmt in `frontend` or `app_hydrate` | a lint violation in each (tried) |

The workflow file does not change: both commands are already in CI.

## R10. Times (agent container)

| What | Time |
|---|---|
| `bazel test //...`, no cache at all (part 1: 164 s) | 224 s, without the stylesheet; 227 s with everything, at the end |
| `bazel build --config=lint //...` afterwards | 5 s; 6 s at the end |
| after a one-line change in `app`: wasm, server | 5 s, 18 s |
| wasm-bindgen | 3 s |
| `-c opt` wasm, warm | 38 s |

- **CI**: in part 1, CI without a cache took 3.0 times the container's time. With that ratio a run
  without a cache would take about 11 minutes. SC-004 is about an ordinary pull request with `main`'s
  cache; it is measured after the merge, as in part 1. If it is over 10 minutes, the remote cache
  becomes the next step (part 1's rule).
- **Local**: one check of an agent's change costs about half a minute of building (SC-003: 60 s).

## R11. Network and permissions

- New downloads: crates from crates.io (allowed), Tailwind and Binaryen from GitHub releases
  (domains allowed; permission asked, R6). No firewall change.
- macOS: the browser universe lists `aarch64-apple-darwin`; the script hashes with `shasum` where
  `sha256sum` is missing. The first macOS build is the maintainer's host check.

## R12. What is removed or changed besides the build

- The `[[workspace.metadata.leptos]]` section of the root `Cargo.toml`.
- `cargo-leptos` instructions in the project README, `CLAUDE.md`, `docs/dev-preview.md`,
  `scripts/preview.sh`; the manual wasm clippy step.
- The README's not-yet-integrated entry and roadmap row.
- The update bot's `leptos` group in `renovate.json5`: its comment names `cargo-leptos`; it also takes
  `wasm-bindgen-cli`, so the library and the command move together.
- Kept for part 3: `docker/`, `deploy/`, `.dockerignore`, whose `cargo-leptos` lines describe the
  image build, already marked as not building here.

## R13. macOS: no strip on the build machine's side (found in the host check)

- Found: the first macOS build (macOS 27.2, Apple clang 21, ld-27200) failed in a tool of rules_rust itself,
  built on the build machine's side: `thiserror` could not load its proc macro (`E0463: can't find
  crate for thiserror_impl`). That side is always built with `-c opt`, where rules_rust passes
  `-Cstrip=debuginfo`, which on macOS runs Xcode's `strip` on the proc macro library.
- Narrowed on the host: the `.rustc` section is kept and has the same size; `-dead_strip` alone does
  not break it; `-Cstrip=none` with `opt` builds; `-Cstrip=debuginfo` with `fastbuild` fails.
- Decision: `build:macos --@rules_rust//rust/settings:extra_exec_rustc_flags=-Cstrip=none` in
  `.bazelrc`, with `--enable_platform_specific_config`. Only the build machine's side on macOS
  changes; Linux, CI and the browser bundle are untouched.
- Rejected: `strip_level` on `rust.toolchain` (changes every target and platform, including release
  binaries on Linux); `--host_compilation_mode=fastbuild` (slower proc macros and build scripts for
  every build); `user.bazelrc` (each person would have to find this out again).

## R14. macOS: part 1's Cargo version check under bash 3.2 (found in the host check)

- Found: `bazel test //...` on macOS failed in `//tools/repo:cargo_versions_test` and its unit test:
  `check_cargo_versions.sh` (part 1) had a `case` inside `$(...)`, and bash 3.2 reads a pattern's `)`
  as the end of the substitution ("syntax error near unexpected token `;;'"). CI and the container
  run bash 5, so this showed only on the host.
- Decision: an `if` in place of the `case`, with a comment. The two failing tests are the tests that
  were seen failing. No other script in the repository has a `case` inside `$(...)`.
