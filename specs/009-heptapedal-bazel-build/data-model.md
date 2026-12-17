# Data Model: Build and Test heptapedal's Native Crates with Bazel

No application data changes. The state this feature adds is a project's integration state.

## Integration state of a project

| State | `.bazelignore` line | README list entry | Bazel loads it |
|---|---|---|---|
| imported | yes | `imported <date>` | no |
| half integrated (new) | no | `imported <date>; missing: <what>` | yes |
| integrated | no | none | yes |

- Transitions go downwards only. heptapedal moves to "half integrated" here, and to "integrated" in
  part 2.
- In the first two states, a project gets only its integration and fixes that keep it publishable.
- The repository's checks on file contents cover a project once Bazel loads it.

## Where a version is written

| What | Where | Derived files |
|---|---|---|
| External crate versions | root `Cargo.toml` | `Cargo.lock`, `cargo-bazel-lock.json` |
| Rust version | `MODULE.bazel` and `.mise.toml`, kept equal by a test | `MODULE.bazel.lock` |
