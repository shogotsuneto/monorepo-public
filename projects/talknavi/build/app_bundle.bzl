"""talknavi.app: the shell's program and its Info.plist, signed ad hoc
(specs/014-talknavi-transcript/research.md, R12).

macOS gives permissions to an app, not to a program started from a terminal, and shows the usage
texts of the app's Info.plist when it asks. So the program is put in a bundle, and the bundle is
signed with the system's `codesign`: a system tool, run outside the sandbox.
"""

def _macos_app_impl(ctx):
    app = ctx.actions.declare_directory(ctx.attr.bundle_name + ".app")
    ctx.actions.run(
        executable = ctx.executable._bundle,
        arguments = [app.path, ctx.executable.binary.path, ctx.file.info_plist.path, ctx.attr.bundle_name],
        inputs = [ctx.executable.binary, ctx.file.info_plist],
        outputs = [app],
        mnemonic = "MacosApp",
        progress_message = "Assembling and signing %{label}",
        # codesign is at /usr/bin; its result depends on the machine, so it is not shared either.
        execution_requirements = {"local": "1", "no-remote": "1", "no-sandbox": "1"},
    )
    return [DefaultInfo(files = depset([app]), runfiles = ctx.runfiles([app]))]

macos_app = rule(
    implementation = _macos_app_impl,
    doc = "The directory `<bundle_name>.app`.",
    attrs = {
        "binary": attr.label(executable = True, cfg = "target", mandatory = True, doc = "The program."),
        "bundle_name": attr.string(mandatory = True, doc = "The app's name, and the program's name inside it (CFBundleExecutable)."),
        "info_plist": attr.label(allow_single_file = [".plist"], mandatory = True),
        "_bundle": attr.label(default = ":bundle", executable = True, cfg = "exec"),
    },
)
