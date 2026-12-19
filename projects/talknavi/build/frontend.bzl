"""The window's content as a directory the shell embeds (specs/014-talknavi-transcript/research.md, R2).

talknavi_frontend compiles the `ui` crate for wasm, runs wasm-bindgen on it, and lays the result out
beside the page's files. The lint aspects run on the wasm crates here, because they do not follow
the transition to wasm by themselves (as in //projects/heptapedal/build:site.bzl).
"""

load("@rules_rust//rust:defs.bzl", "rust_clippy_aspect", "rustfmt_aspect")

def _to_wasm_impl(_settings, _attr):
    return {"//command_line_option:platforms": str(Label("@rules_rust//rust/platform:wasm32"))}

_to_wasm = transition(
    implementation = _to_wasm_impl,
    inputs = [],
    outputs = ["//command_line_option:platforms"],
)

def _frontend_impl(ctx):
    wasm = [f for f in ctx.attr.wasm[0][DefaultInfo].files.to_list() if f.extension == "wasm"][0]
    out = ctx.actions.declare_directory(ctx.label.name)
    args = ctx.actions.args()
    args.add_all([ctx.executable._wasm_bindgen, wasm, ctx.attr.output_name, out.path])
    args.add_all(ctx.files.assets)
    ctx.actions.run(
        executable = ctx.executable._make_frontend,
        arguments = [args],
        inputs = [wasm] + ctx.files.assets,
        tools = [ctx.executable._wasm_bindgen],
        outputs = [out],
        mnemonic = "TalknaviFrontend",
        progress_message = "Laying out the window's content %{label}",
    )
    groups = {
        group: depset(transitive = [
            getattr(t[OutputGroupInfo], group)
            for t in ctx.attr.wasm + ctx.attr.lint
            if OutputGroupInfo in t and hasattr(t[OutputGroupInfo], group)
        ])
        for group in ("clippy_checks", "rustfmt_checks")
    }
    return [
        DefaultInfo(files = depset([out]), runfiles = ctx.runfiles([out])),
        OutputGroupInfo(**groups),
    ]

talknavi_frontend = rule(
    implementation = _frontend_impl,
    doc = "The directory `<name>/`: the page's files, `<output_name>.js` and `<output_name>_bg.wasm`.",
    attrs = {
        "assets": attr.label_list(allow_files = True, doc = "Files copied to the top of the directory."),
        "lint": attr.label_list(
            cfg = _to_wasm,
            aspects = [rust_clippy_aspect, rustfmt_aspect],
            doc = "The other crates compiled for wasm: linted.",
        ),
        "output_name": attr.string(mandatory = True, doc = "The name of the script and the wasm file."),
        "wasm": attr.label(
            cfg = _to_wasm,
            aspects = [rust_clippy_aspect, rustfmt_aspect],
            mandatory = True,
            doc = "The entry crate (a rust_shared_library).",
        ),
        "_make_frontend": attr.label(default = ":make_frontend", executable = True, cfg = "exec"),
        "_wasm_bindgen": attr.label(default = "//tools/wasm-bindgen", executable = True, cfg = "exec"),
    },
)
