#!/usr/bin/env bash
# Fixed embedded package runtime. No nvm, system installation, or latest-version selection.
geo_packaged_node_home() (
  set -Eeuo pipefail
  local cache=/mnt/data/build/node-runtime-cache/geo
  local name=node-v24.22.2-linux-x64
  local archive="$cache/$name.tar.xz" runtime="$cache/$name"
  [[ "$(uname -m)" == x86_64 ]] || { echo 'GEO Linux package requires x86_64' >&2; exit 1; }
  mkdir -p "$cache"
  [[ ! -L "$cache" && ! -L "$archive" && ! -L "$runtime" ]] || { echo 'GEO Node cache links are not allowed' >&2; exit 1; }
  exec 9>"$cache/.lock"
  flock -x 9
  if [[ ! -f "$archive" ]]; then
    local partial
    partial=$(mktemp "$cache/download.XXXXXX")
    curl --fail --silent --show-error --location --proto '=https' --tlsv1.2 "https://nodejs.org/dist/v24.22.2/$name.tar.xz" -o "$partial"
    echo "48cc0e21e048790e54c0cf5749c2725005313d652651c40b7a21feb9697aaf75  $partial" | sha256sum -c - >&2
    mv -T -- "$partial" "$archive"
  fi
  echo "48cc0e21e048790e54c0cf5749c2725005313d652651c40b7a21feb9697aaf75  $archive" | sha256sum -c - >&2
  if [[ ! -d "$runtime" ]]; then
    local stage
    stage=$(mktemp -d "$cache/extract.XXXXXX")
    tar -xJf "$archive" -C "$stage"
    mv -T -- "$stage/$name" "$runtime"
    rmdir -- "$stage"
  fi
  for file in bin/node LICENSE; do
    [[ -f "$runtime/$file" && ! -L "$runtime/$file" ]] || exit 1
    [[ "$(sha256sum "$runtime/$file" | cut -d' ' -f1)" == "$(tar -xOJf "$archive" "$name/$file" | sha256sum | cut -d' ' -f1)" ]] || { echo "GEO cached Node input changed: $file" >&2; exit 1; }
  done
  [[ "$("$runtime/bin/node" --version)" == v24.22.2 ]] || exit 1
  printf '%s\n' "$runtime"
)
