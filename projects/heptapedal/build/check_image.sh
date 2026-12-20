#!/usr/bin/env bash
# Checks heptapedal's application image against specs/015-heptapedal-image-bazel/contracts/image.md:
#
#   check_image.sh IMAGE_DIR CHECK_SITE OUTPUT_NAME [--start]
#
# IMAGE_DIR is an image in OCI layout (the output of oci_image). The script reads its configuration,
# unpacks its layers and checks the files the charts use; CHECK_SITE is check_site.sh, which checks
# the site against hash.txt. With --start it also starts each program with the image's own loader and
# libraries, which fails when the programs were linked against a newer C library than the base image
# has (research.md, R2 and R5). No container runtime is needed.
#
# Prints one line per problem and exits 1 if there is any; exits 2 if the layout cannot be read.
set -euo pipefail
image=$1 check_site=$2 name=$3 start=${4:-}

# --- Read the manifest and the configuration -----------------------------------------------------
blob() { echo "$image/blobs/sha256/${1#sha256:}"; }
digests() { grep -o 'sha256:[0-9a-f]\{64\}' || true; }

manifest=$(digests < "$image/index.json" | head -n 1)
if [[ -z "$manifest" || ! -f "$(blob "$manifest")" ]]; then
  echo "no manifest in $image/index.json: is this an image in OCI layout?" >&2
  exit 2
fi
# The manifest names the configuration first, then the layers in order.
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
has '"WorkingDir":"/app"' || problems+=("working directory: want /app")
has '"Cmd":["/app/hepta"]' || problems+=("command: want /app/hepta")
has '"ExposedPorts":{"3000/tcp":{}}' || problems+=("port: want 3000/tcp")
# The registry links a published image to the repository this label names, which is what lets the
# publishing workflows write to the package (specs/016-heptapedal-publish/research.md, R2).
source_label='"org.opencontainers.image.source":"https://github.com/shogotsuneto/monorepo-public"'
has "$source_label" || problems+=("label: want org.opencontainers.image.source = the repository's address")
for setting in LEPTOS_OUTPUT_NAME="$name" LEPTOS_SITE_ROOT=site LEPTOS_SITE_PKG_DIR=pkg \
  LEPTOS_SITE_ADDR=0.0.0.0:3000 LEPTOS_ENV=PROD LEPTOS_HASH_FILES=true; do
  has "\"$setting\"" || problems+=("setting: want $setting")
done

# --- Unpack the layers into a temporary directory ------------------------------------------------
root=$(mktemp -d "${TEST_TMPDIR:-${TMPDIR:-/tmp}}/image-root.XXXXXX")
trap 'chmod -R u+rwx "$root" 2>/dev/null; rm -rf "$root"' EXIT
for layer in $layers; do
  # A base image's layers hold device files and owners an ordinary user cannot create; the files
  # checked below are, so errors here are not fatal.
  tar -xpf "$(blob "$layer")" -C "$root" 2>/dev/null || true
done

# --- Check the files: programs, migrations, permissions, the site --------------------------------
# The image's user is neither the files' owner nor in their group: the "other" bits decide.
other_can() { # other_can r|x FILE
  local mode
  mode=$(ls -ld "$2" | cut -c8-10)
  [[ "$mode" == *"$1"* ]]
}
for program in app/hepta app/hepta-agent-auth usr/local/bin/sqlx; do
  if [[ ! -f "$root/$program" ]]; then
    problems+=("/$program: missing")
  elif ! other_can x "$root/$program"; then
    problems+=("/$program: not executable by the image's user")
  fi
done
for migrations in app/migrations app/agent-auth/migrations; do
  if ! ls "$root/$migrations"/*.sql >/dev/null 2>&1; then
    problems+=("/$migrations: no .sql file")
  fi
done
if [[ -d "$root/app" ]]; then
  while IFS= read -r f; do
    other_can r "$f" || problems+=("${f#"$root"}: not readable by the image's user")
  done < <(find "$root/app" | LC_ALL=C sort)
fi
if [[ ! -f "$root/app/hash.txt" ]]; then
  problems+=("/app/hash.txt: missing")
elif ! site_out=$(bash "$check_site" "$root/app/site" "$root/app/hash.txt" "$name" favicon.svg 2>&1); then
  while IFS= read -r line; do problems+=("$line"); done <<< "$site_out"
fi

# --- With --start: start each program with the image's own libraries -----------------------------
if [[ "$start" == "--start" && ${#problems[@]} -eq 0 ]]; then
  loader=$(find "$root" -type f -name 'ld-linux-*.so.*' | head -n 1)
  libc=$(find "$root" -name 'libc.so.6' | head -n 1)
  if [[ -z "$loader" || -z "$libc" ]]; then
    problems+=("no loader or C library in the image: is the base image the expected one?")
  else
    in_image() { env -i timeout 30 "$loader" --library-path "$(dirname "$libc")" "$@" 2>&1; }
    out=$(in_image "$root/usr/local/bin/sqlx" --version) \
      || problems+=("sqlx does not start with the image's libraries: $out")
    [[ "$out" == *sqlx* ]] || problems+=("sqlx --version: unexpected output: $out")
    # Without settings the servers stop at once; what matters is that they got as far as their own code.
    for program in app/hepta app/hepta-agent-auth; do
      out=$(in_image "$root/$program" || true)
      if [[ "$out" == *GLIBC* || "$out" == *"shared librar"* || "$out" == *"shared object"* || -z "$out" ]]; then
        problems+=("/$program does not start with the image's libraries: ${out:-no output}")
      fi
    done
  fi
fi

# --- Report --------------------------------------------------------------------------------------
if [[ ${#problems[@]} -gt 0 ]]; then
  printf '%s\n' "${problems[@]}"
  echo "FAIL: ${#problems[@]} problem(s) in the image (specs/015-heptapedal-image-bazel/contracts/image.md)" >&2
  exit 1
fi
echo "OK: the image holds what the charts use${start:+, and its programs start}"
