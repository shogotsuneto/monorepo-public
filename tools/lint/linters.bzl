"""Lint aspects for `bazel build --config=lint //...` (.bazelrc).

ESLint lints every js_library and ts_project. Each JavaScript project keeps its own
eslint.config.mjs next to its sources, found from the linted file's directory (ESLint 10's lookup,
turned on by a flag in ESLint 9); add the project's config to `configs`
(specs/017-heptapedal-nextjs-scaffold/research.md, R5).
"""

load("@aspect_rules_lint//lint:eslint.bzl", "lint_eslint_aspect")

eslint = lint_eslint_aspect(
    binary = Label("//tools/lint:eslint"),
    configs = [
        Label("//projects/heptapedal/web:eslint_config"),
    ],
    args = [
        "--flag",
        "v10_config_lookup_from_file",
        # A warning fails the lint build too: rules that should not fail it are turned off in the
        # project's config instead.
        "--max-warnings=0",
    ],
)
