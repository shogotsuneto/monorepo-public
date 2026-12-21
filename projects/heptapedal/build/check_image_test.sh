#!/usr/bin/env bash
# Tests check_image.sh on fixture images (specs/015-heptapedal-image-bazel/contracts/image.md). The
# fixtures hold empty programs, so only the checks that read the image run here; starting the
# programs is checked on the real image (//projects/heptapedal:image_test).
set -uo pipefail

# --- Arguments and helpers ------------------------------------------------------------------------
check=$1       # path to check_image.sh
check_site=$2  # path to check_site.sh
failures=0
dir=$(mktemp -d "${TEST_TMPDIR:-/tmp}/image.XXXXXX")

# macOS has shasum where Linux has sha256sum; this test runs on both.
hash() {
  if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1
}

# --- Fixtures: a correct configuration, a tree of files, an image made from them ------------------
good_config='{"architecture":"arm64","os":"linux","config":{"Env":["PATH=/usr/local/bin:/usr/bin","LEPTOS_ENV=PROD","LEPTOS_HASH_FILES=true","LEPTOS_OUTPUT_NAME=hepta","LEPTOS_SITE_ADDR=0.0.0.0:3000","LEPTOS_SITE_PKG_DIR=pkg","LEPTOS_SITE_ROOT=site"],"User":"10001:10001","WorkingDir":"/app","Cmd":["/app/hepta"],"ExposedPorts":{"3000/tcp":{}},"Labels":{"org.opencontainers.image.source":"https://github.com/shogotsuneto/monorepo-public"}},"rootfs":{"type":"layers"}}'

# new_root: a tree with everything the contract names
new_root() {
  root="$dir/root"
  chmod -R u+rwx "$root" 2>/dev/null
  rm -rf "$root"
  mkdir -p "$root/app/site/pkg" "$root/app/migrations" "$root/app/agent-auth/migrations" "$root/usr/local/bin"
  local kind h f
  : > "$root/app/hash.txt"
  for kind in js wasm css; do
    echo "the $kind" > "$dir/part"
    h=$(hash "$dir/part" | cut -c1-16)
    cp "$dir/part" "$root/app/site/pkg/hepta.$h.$kind"
    echo "$kind: $h" >> "$root/app/hash.txt"
  done
  echo '<svg/>' > "$root/app/site/favicon.svg"
  echo 'create table a ();' > "$root/app/migrations/1_a.sql"
  echo 'create table b ();' > "$root/app/agent-auth/migrations/1_b.sql"
  for f in app/hepta app/hepta-agent-auth usr/local/bin/sqlx; do
    echo program > "$root/$f"
    chmod 0755 "$root/$f"
  done
}

# new_image CONFIG_JSON: an OCI layout of two layers (a base, then the tree) with that configuration
new_image() {
  image="$dir/image"
  rm -rf "$image" "$dir/base"
  mkdir -p "$image/blobs/sha256" "$dir/base/etc"
  echo base > "$dir/base/etc/os-release"
  local layers="" d t
  for t in base root; do
    tar -C "$dir/$t" -cf "$dir/layer.tar" .
    gzip -nf "$dir/layer.tar"
    d=$(hash "$dir/layer.tar.gz")
    mv "$dir/layer.tar.gz" "$image/blobs/sha256/$d"
    layers+="${layers:+,}{\"mediaType\":\"application/vnd.oci.image.layer.v1.tar+gzip\",\"digest\":\"sha256:$d\"}"
  done
  printf '%s' "$1" > "$dir/config"
  local c m
  c=$(hash "$dir/config")
  mv "$dir/config" "$image/blobs/sha256/$c"
  printf '{\n  "schemaVersion": 2,\n  "config": {\n    "digest": "sha256:%s"\n  },\n  "layers": [%s]\n}\n' "$c" "$layers" > "$dir/manifest"
  m=$(hash "$dir/manifest")
  mv "$dir/manifest" "$image/blobs/sha256/$m"
  printf '{"schemaVersion":2,"manifests":[{"digest":"sha256:%s"}]}\n' "$m" > "$image/index.json"
}

# --- The check, run on one fixture ----------------------------------------------------------------
# expect NAME WANT_EXIT WANT_OUTPUT
expect() {
  local out code
  out=$(bash "$check" "$image" "$check_site" hepta 2>&1)
  code=$?
  if [[ $code -ne $2 || "$out" != *"$3"* ]]; then
    echo "FAIL [$1]: exit $code, want $2 with '$3'; output:"$'\n'"$out" >&2
    failures=$((failures + 1))
  else
    echo "ok   [$1]"
  fi
}

# --- A correct image passes -----------------------------------------------------------------------
new_root; new_image "$good_config"
expect "everything in place" 0 "OK"

# --- Missing or unusable files are reported -------------------------------------------------------
for gone in app/hepta app/hepta-agent-auth usr/local/bin/sqlx app/hash.txt; do
  new_root; rm "$root/$gone"; new_image "$good_config"
  expect "no /$gone" 1 "/$gone: missing"
done

new_root; chmod 0644 "$root/app/hepta"; new_image "$good_config"
expect "a program that cannot be executed" 1 "/app/hepta: not executable by the image's user"

new_root; chmod 0600 "$root/app/migrations/1_a.sql"; new_image "$good_config"
expect "a file the image's user cannot read" 1 "/app/migrations/1_a.sql: not readable by the image's user"

new_root; rm "$root/app/migrations/1_a.sql"; new_image "$good_config"
expect "no migrations" 1 "/app/migrations: no .sql file"

new_root; rm -r "$root/app/agent-auth"; new_image "$good_config"
expect "no agent-auth migrations" 1 "/app/agent-auth/migrations: no .sql file"

new_root; echo more >> "$root"/app/site/pkg/hepta.*.css; new_image "$good_config"
expect "site names that do not match hash.txt" 1 "css:"

# --- A wrong configuration is reported, one change at a time --------------------------------------
new_root
for change in \
  's|"User":"10001:10001"|"User":"0"| @@ user: want 10001:10001' \
  's|"WorkingDir":"/app"|"WorkingDir":"/"| @@ working directory: want /app' \
  's|"Cmd":\["/app/hepta"\]|"Cmd":["/bin/sh"]| @@ command: want /app/hepta' \
  's|"3000/tcp"|"8080/tcp"| @@ port: want 3000/tcp' \
  's|monorepo-public"|another"| @@ label: want org.opencontainers.image.source' \
  's|LEPTOS_HASH_FILES=true|LEPTOS_HASH_FILES=false| @@ setting: want LEPTOS_HASH_FILES=true' \
  's|"LEPTOS_SITE_ROOT=site"|"X=1"| @@ setting: want LEPTOS_SITE_ROOT=site' \
  's|LEPTOS_SITE_ADDR=0.0.0.0:3000|LEPTOS_SITE_ADDR=127.0.0.1:3000| @@ setting: want LEPTOS_SITE_ADDR=0.0.0.0:3000'; do
  new_image "$(sed "${change%% @@ *}" <<< "$good_config")"
  expect "${change#* @@ }" 1 "${change#* @@ }"
done

# --- Several problems, and a layout that cannot be read -------------------------------------------
new_root; rm "$root/app/hepta"; chmod 0644 "$root/usr/local/bin/sqlx"; new_image "$good_config"
expect "every problem is listed" 1 "2 problem(s)"

new_root; new_image "$good_config"; echo '{}' > "$image/index.json"
expect "an unreadable layout" 2 "no manifest"

# --- Result ---------------------------------------------------------------------------------------
if [[ $failures -gt 0 ]]; then
  echo "$failures case(s) failed" >&2
  exit 1
fi
