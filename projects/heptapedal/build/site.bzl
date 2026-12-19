"""The site of a Leptos app: wasm, script, stylesheet and hash.txt (specs/012-heptapedal-site-bazel).

leptos_site compiles the browser half for wasm, runs wasm-bindgen and Tailwind, names the files after
their contents, and writes hash.txt for the server (contracts/site.md). The lint aspects run on the
browser half here, because they do not follow the transition to wasm by themselves
(research.md, R5).
"""

load("@rules_rust//rust:defs.bzl", "rust_clippy_aspect", "rustfmt_aspect")
load("@rules_rust//rust:rust_common.bzl", "CrateInfo")

_LTO = "@rules_rust//rust/settings:lto"
_CODEGEN_UNITS = "@rules_rust//rust/settings:codegen_units"

def _to_wasm_impl(_settings, _attr):
    return {
        "//command_line_option:platforms": str(Label("@rules_rust//rust/platform:wasm32")),
        # The release configuration's link-time optimization is for the server programs: with it
        # the wasm comes out larger after wasm-opt (specs/016-heptapedal-publish/research.md, R3).
        # So the browser half always gets rules_rust's defaults.
        _LTO: "unspecified",
        _CODEGEN_UNITS: -1,
    }

_to_wasm = transition(
    implementation = _to_wasm_impl,
    inputs = [],
    outputs = ["//command_line_option:platforms", _LTO, _CODEGEN_UNITS],
)

def _site_impl(ctx):
    browser = ctx.attr.wasm + ctx.attr.lint
    wasm = [f for f in ctx.attr.wasm[0][DefaultInfo].files.to_list() if f.extension == "wasm"][0]

    # Tailwind looks for class names in the browser half's sources.
    sources = depset(transitive = [t[CrateInfo].srcs for t in browser if CrateInfo in t])
    wasm_opt = [f for f in ctx.files._wasm_opt if f.basename == "wasm-opt"][0]
    opt = ctx.var["COMPILATION_MODE"] == "opt"

    site = ctx.actions.declare_directory(ctx.label.name)
    hash_file = ctx.actions.declare_file("hash.txt")
    args = ctx.actions.args()
    args.add_all([
        ctx.executable._wasm_bindgen,
        ctx.executable._tailwindcss,
        wasm_opt if opt else "",
        wasm,
        ctx.file.stylesheet,
        ctx.attr.output_name,
        site.path,
        hash_file,
    ])
    args.add_all(ctx.files.assets)
    ctx.actions.run(
        executable = ctx.executable._make_site,
        arguments = [args],
        inputs = depset([wasm, ctx.file.stylesheet] + ctx.files.assets, transitive = [sources]),
        tools = [ctx.executable._wasm_bindgen, ctx.executable._tailwindcss] + (ctx.files._wasm_opt if opt else []),
        outputs = [site, hash_file],
        mnemonic = "LeptosSite",
        progress_message = "Building the site %{label}",
    )

    groups = {
        group: depset(transitive = [
            getattr(t[OutputGroupInfo], group)
            for t in browser
            if OutputGroupInfo in t and hasattr(t[OutputGroupInfo], group)
        ])
        for group in ("clippy_checks", "rustfmt_checks")
    }
    return [
        DefaultInfo(files = depset([site, hash_file]), runfiles = ctx.runfiles([site, hash_file])),
        OutputGroupInfo(**groups),
    ]

leptos_site = rule(
    implementation = _site_impl,
    doc = "The site directory (`<name>/`) and `hash.txt`, as in contracts/site.md.",
    attrs = {
        "assets": attr.label_list(allow_files = True, doc = "Files copied to the top of the site."),
        "lint": attr.label_list(
            cfg = _to_wasm,
            aspects = [rust_clippy_aspect, rustfmt_aspect],
            doc = "The browser half's other crates: linted, and their sources given to Tailwind.",
        ),
        "output_name": attr.string(mandatory = True, doc = "The files' name before the hash."),
        "stylesheet": attr.label(allow_single_file = [".css"], mandatory = True, doc = "Tailwind's input."),
        "wasm": attr.label(
            cfg = _to_wasm,
            aspects = [rust_clippy_aspect, rustfmt_aspect],
            mandatory = True,
            doc = "The browser entry crate (a rust_shared_library).",
        ),
        "_make_site": attr.label(default = ":make_site", executable = True, cfg = "exec"),
        "_tailwindcss": attr.label(default = ":tailwindcss", executable = True, allow_files = True, cfg = "exec"),
        "_wasm_bindgen": attr.label(default = "//tools/wasm-bindgen", executable = True, cfg = "exec"),
        "_wasm_opt": attr.label(default = ":wasm_opt", cfg = "exec"),
    },
)
