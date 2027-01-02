"""The frontend image's files (specs/021-heptapedal-web-deploy/research.md, R1).

web_root(name, next) takes the frontend's `.next` build output and writes:

- `<name>/app/`: Next's standalone server (`.next/standalone/`) and `.next/static/` beside it, which
  standalone output leaves out. The server is `app/projects/heptapedal/web/server.js`. The npm
  packages Next traced sit in rules_js's store there, each finding its dependencies through links
  beside it; the layer holds no link, so each package is copied once to `app/node_modules/<name>`,
  where Node finds it by walking up from any file (the repository has one version of each package:
  constitution II). The rule stops if a name comes twice.
- the output group `node`: the Node binary of the platform the image is built for, from the Node
  runtime toolchain (the version pinned in MODULE.bazel).
"""

_RUNTIME = "@rules_nodejs//nodejs:runtime_toolchain_type"

def _web_root_impl(ctx):
    app = ctx.actions.declare_directory(ctx.attr.name + "/app")
    ctx.actions.run_shell(
        inputs = [ctx.file.next],
        outputs = [app],
        arguments = [ctx.file.next.path, app.path],
        command = """
set -eu
next=$1 out=$2
standalone=$next/standalone
test -f "$standalone/projects/heptapedal/web/server.js" || {
  echo "no standalone server in $next: is output: \\"standalone\\" set in next.config.ts?" >&2
  exit 1
}
# The server, its build and package.json, without the links into the store.
cp -RL "$standalone/projects" "$out/"
rm -rf "$out/projects/heptapedal/web/node_modules"
cp -R "$next/static" "$out/projects/heptapedal/web/.next/static"
# Each package of the store, hoisted. An entry is named <name>@<version>[_<hash>], with "+" for the
# "/" of a scope, and holds the package at node_modules/<name> beside its dependencies (links, which
# the sandbox may hand over as copies: so the name comes from the entry, not from the file type).
mkdir -p "$out/node_modules"
for entry in "$standalone"/node_modules/.aspect_rules_js/*/; do
  entry=${entry%/}
  base=${entry##*/}
  case "$base" in @*) name="@${base#@}" ;; *) name=$base ;; esac
  name=${name%%@[0-9]*}
  case "$name" in @*) name="@$(printf '%s' "${name#@}" | sed 's/+/\\//')" ;; esac
  if [ ! -d "$entry/node_modules/$name" ]; then
    echo "no package $name in $base" >&2
    exit 1
  fi
  if [ -e "$out/node_modules/$name" ]; then
    echo "$name is traced in two versions; hoisting needs one" >&2
    exit 1
  fi
  mkdir -p "$(dirname "$out/node_modules/$name")"
  cp -RL "$entry/node_modules/$name" "$out/node_modules/$name"
done
chmod -R u+w,go+rX "$out"
""",
        mnemonic = "WebRoot",
        progress_message = "Assembling the frontend image's files for %{label}",
    )
    node_info = ctx.toolchains[_RUNTIME].nodeinfo
    node = ctx.actions.declare_file(ctx.attr.name + "/node")
    ctx.actions.symlink(output = node, target_file = node_info.node, is_executable = True)
    return [
        DefaultInfo(files = depset([app])),
        OutputGroupInfo(node = depset([node])),
    ]

web_root = rule(
    implementation = _web_root_impl,
    attrs = {
        "next": attr.label(
            allow_single_file = True,
            mandatory = True,
            doc = "The frontend's .next directory (its :build target).",
        ),
    },
    toolchains = [_RUNTIME],
)
