#!/usr/bin/env bash
# Checks heptapedal's frontend image against specs/021-heptapedal-web-deploy/contracts/web-image.md:
#
#   check_web_image.sh IMAGE_DIR [--start]
#
# IMAGE_DIR is an image in OCI layout (the output of oci_image). The script reads its configuration,
# unpacks its layers and checks the files the server needs. With --start it also starts the server
# with the image's own loader, libraries and Node, and asks it for /login, with the image's Node as
# the client too. No container runtime is needed (as check_image.sh, spec 015).
#
# Prints one line per problem and exits 1 if there is any; exits 2 if the layout cannot be read.
set -euo pipefail
image=$1 start=${2:-}
server_dir=app/projects/heptapedal/web

# --- Read the manifest and the configuration -----------------------------------------------------
blob() { echo "$image/blobs/sha256/${1#sha256:}"; }
digests() { grep -o 'sha256:[0-9a-f]\{64\}' || true; }

manifest=$(digests < "$image/index.json" | head -n 1)
if [[ -z "$manifest" || ! -f "$(blob "$manifest")" ]]; then
  echo "no manifest in $image/index.json: is this an image in OCI layout?" >&2
  exit 2
fi
config_digest=$(digests < "$(blob "$manifest")" | head -n 1)
layers=$(digests < "$(blob "$manifest")" | tail -n +2)
if [[ -z "$config_digest" || -z "$layers" ]]; then
  echo "no configuration or no layers in the manifest of $image" >&2
  exit 2
fi
config=$(tr -d ' \n\t' < "$(blob "$config_digest")")

# --- Check the configuration: user, directory, command, port, label, settings --------------------
problems=()
has() { [[ "$config" == *"$1"* ]]; }
has '"User":"10001:10001"' || problems+=("user: want 10001:10001")
has "\"WorkingDir\":\"/$server_dir\"" || problems+=("working directory: want /$server_dir")
has '"Cmd":["/usr/local/bin/node","server.js"]' || problems+=("command: want /usr/local/bin/node server.js")
has '"ExposedPorts":{"3000/tcp":{}}' || problems+=("port: want 3000/tcp")
has '"org.opencontainers.image.source":"https://github.com/shogotsuneto/monorepo-public"' \
  || problems+=("label: want org.opencontainers.image.source = the repository's address")
for setting in PORT=3000 HOSTNAME=0.0.0.0 NODE_ENV=production NEXT_TELEMETRY_DISABLED=1; do
  has "\"$setting\"" || problems+=("setting: want $setting")
done
# The settings the server reads when it runs come from the deployment, never from the image.
for name in SUPABASE_URL SUPABASE_PUBLISHABLE_KEY HEPTA_CORE_URL; do
  has "\"$name=" && problems+=("setting: $name is baked into the image")
done

# --- Unpack the layers into a temporary directory ------------------------------------------------
root=$(mktemp -d "${TEST_TMPDIR:-${TMPDIR:-/tmp}}/web-image-root.XXXXXX")
trap 'chmod -R u+rwx "$root" 2>/dev/null; rm -rf "$root"' EXIT
for layer in $layers; do
  # The base image's device files and owners cannot be created by an ordinary user; not fatal.
  tar -xpf "$(blob "$layer")" -C "$root" 2>/dev/null || true
done

# --- Check the files: the server, its static files, Node, permissions -----------------------------
other_can() { # other_can r|x FILE: the image's user is neither owner nor in the group
  local mode
  mode=$(ls -ld "$2" | cut -c8-10)
  [[ "$mode" == *"$1"* ]]
}
[[ -f "$root/$server_dir/server.js" ]] || problems+=("/$server_dir/server.js: missing")
[[ -f "$root/$server_dir/.next/BUILD_ID" ]] || problems+=("/$server_dir/.next/BUILD_ID: missing (not a Next build?)")
if ! ls "$root/$server_dir/.next/static"/*/*.css "$root/$server_dir/.next/static/chunks"/*.js >/dev/null 2>&1; then
  problems+=("/$server_dir/.next/static: no stylesheet or script")
fi
[[ -d "$root/app/node_modules/next" || -d "$root/$server_dir/node_modules/next" ]] \
  || problems+=("no node_modules/next beside the server")
if [[ ! -f "$root/usr/local/bin/node" ]]; then
  problems+=("/usr/local/bin/node: missing")
elif ! other_can x "$root/usr/local/bin/node"; then
  problems+=("/usr/local/bin/node: not executable by the image's user")
fi
if [[ -d "$root/app" ]]; then
  while IFS= read -r f; do
    other_can r "$f" || problems+=("${f#"$root"}: not readable by the image's user")
  done < <(find "$root/app" | LC_ALL=C sort)
  # Links would break when the layer is unpacked elsewhere; the layer holds files only.
  links=$(find "$root/app" -type l | head -n 3)
  [[ -z "$links" ]] || problems+=("links in /app, e.g. ${links//$root/}")
fi

# --- With --start: start the server with the image's own libraries and ask it for /login ---------
if [[ "$start" == "--start" && ${#problems[@]} -eq 0 ]]; then
  loader=$(find "$root" -type f -name 'ld-linux-*.so.*' | head -n 1)
  libc=$(find "$root" -name 'libc.so.6' | head -n 1)
  libstdcxx=$(find "$root" -name 'libstdc++.so.6' | head -n 1)
  if [[ -z "$loader" || -z "$libc" || -z "$libstdcxx" ]]; then
    problems+=("no loader, C library or C++ library in the image: is the base image the expected one?")
  else
    libs="$(dirname "$libc"):$(dirname "$libstdcxx")"
    node() { "$loader" --library-path "$libs" "$root/usr/local/bin/node" "$@"; }
    # The chart runs the pod with a read-only root filesystem: so does this start.
    chmod -R a-w "$root/app"
    port=$((20000 + RANDOM % 20000))
    log="$(dirname "$root")/web-server.$$.log"
    # The image's settings, the address made local, and made-up values for what the deployment sets.
    (cd "$root/$server_dir" && exec env -i PORT="$port" HOSTNAME=127.0.0.1 NODE_ENV=production \
      NEXT_TELEMETRY_DISABLED=1 SUPABASE_URL=http://127.0.0.1:9 SUPABASE_PUBLISHABLE_KEY=unused \
      HEPTA_CORE_URL=http://127.0.0.1:9 HEPTA_COOKIE_SECURE=false \
      "$loader" --library-path "$libs" "$root/usr/local/bin/node" server.js) >"$log" 2>&1 &
    server=$!
    status=none
    for _ in $(seq 1 60); do
      status=$(node -e "fetch('http://127.0.0.1:$port/login').then(r => console.log(r.status), () => console.log('none'))" 2>&1 || true)
      [[ "$status" == none ]] || break
      kill -0 "$server" 2>/dev/null || break
      sleep 0.5
    done
    kill "$server" 2>/dev/null || true
    wait "$server" 2>/dev/null || true
    [[ "$status" == 200 ]] \
      || problems+=("the server does not answer /login with 200 (got $status); its output: $(tail -n 5 "$log" | tr '\n' ' ')")
  fi
fi

# --- Report --------------------------------------------------------------------------------------
if [[ ${#problems[@]} -gt 0 ]]; then
  printf '%s\n' "${problems[@]}"
  echo "FAIL: ${#problems[@]} problem(s) in the image (specs/021-heptapedal-web-deploy/contracts/web-image.md)" >&2
  exit 1
fi
echo "OK: the image holds what the frontend's server needs${start:+, and it starts and answers}"
