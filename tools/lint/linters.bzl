"""ESLint as part of the lint build: `bazel build --config=lint //...` (.bazelrc).

The aspect visits every js_library of this repository (not of external ones) and runs ESLint over the library's own files, with the library's
dependencies (its npm packages and the project's eslint.config.mjs) as inputs. Each JavaScript
project keeps its eslint.config.mjs next to its sources and lists it in a dependency of its
libraries; ESLint finds it from the linted file's directory (ESLint 10's lookup, turned on by a flag
in ESLint 9). A finding, warnings included, fails the build.

Written here rather than taken from aspect_rules_lint, whose dependencies (rules_buf, gazelle,
rules_go) bring a Go SDK whose download list the agent container cannot fetch, and which
MODULE.bazel.lock then records differently in CI (specs/017-heptapedal-nextjs-scaffold/research.md,
"Found during implementation", R5).
"""

load("@aspect_rules_js//js:providers.bzl", "JsInfo")

_LINTED = ["js", "mjs", "cjs", "ts", "mts", "cts", "tsx", "jsx"]

def _eslint_aspect_impl(target, ctx):
    if ctx.rule.kind != "js_library" or JsInfo not in target:
        return []

    # Only this repository's code: an external repository's library (the headless shell's files,
    # whose macOS build carries .js resources) is not ours to lint.
    if target.label.workspace_name:
        return []
    info = target[JsInfo]
    srcs = [f for f in info.sources.to_list() if f.extension in _LINTED]
    if not srcs:
        return []

    out = ctx.actions.declare_file(target.label.name + ".eslint.ok")
    args = ctx.actions.args()
    args.add_all(["--flag", "v10_config_lookup_from_file", "--max-warnings=0", "--no-warn-ignored"])

    # The eslint binary runs from the output tree (rules_js's js_binary), where the copies are.
    args.add_all([f.short_path for f in srcs])
    ctx.actions.run_shell(
        inputs = depset(
            srcs,
            transitive = [info.transitive_sources, info.npm_sources],
        ),
        outputs = [out],
        tools = [ctx.executable._eslint],
        arguments = [args],
        command = '"{eslint}" "$@" && touch "{out}"'.format(
            eslint = ctx.executable._eslint.path,
            out = out.path,
        ),
        env = {"BAZEL_BINDIR": ctx.bin_dir.path},
        mnemonic = "ESLint",
        progress_message = "Linting %{label} with ESLint",
    )
    return [OutputGroupInfo(eslint_checks = depset([out]))]

eslint = aspect(
    implementation = _eslint_aspect_impl,
    attrs = {
        "_eslint": attr.label(
            default = Label("//tools/lint:eslint"),
            executable = True,
            cfg = "exec",
        ),
    },
)
