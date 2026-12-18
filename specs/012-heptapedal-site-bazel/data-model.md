# Data Model: Build heptapedal's Browser Bundle with Bazel

No application data changes. What this feature adds is where versions are written and the files the
build produces ([contracts/site.md](contracts/site.md)).

## Where a version is written (additions to part 1's table)

| What | Where | Derived files | Kept equal by |
|---|---|---|---|
| The browser half's external crates | root `Cargo.toml` (versions); `MODULE.bazel` `crate_wasm.spec` (names and features only) | `Cargo.wasm.lock` (copied from `Cargo.lock`), `cargo-bazel-lock-wasm.json` | `//tools/repo:wasm_lockfile_test` |
| wasm-bindgen command | root `Cargo.toml`, next to the library (`=0.2.130`) | `Cargo.lock` | Cargo's resolution and `//tools/repo:wasm_lockfile_test` |
| Tailwind command, Binaryen | `MODULE.bazel` (`http_file`, version and SHA-256 per platform) | `MODULE.bazel.lock` | the checksum |

## Integration state

heptapedal moves from "half integrated" to "integrated" (part 1's data model): no `.bazelignore`
line, no README list entry.
