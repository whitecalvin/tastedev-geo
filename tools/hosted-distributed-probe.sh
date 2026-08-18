#!/usr/bin/env bash
set -euo pipefail

readonly host=127.0.0.1
readonly port=8081
readonly maximum_response_bytes=2097152

probe() {
  local name=$1
  local path=$2
  local body_marker=$3
  local response
  response=$(mktemp)
  trap 'rm -f "$response"' RETURN

  timeout 10 bash -euc '
    exec 3<>/dev/tcp/'"$host"'/'"$port"'
    printf "GET %s HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n" "$1" >&3
    cat <&3
  ' _ "$path" > "$response"

  test "$(stat -c '%s' "$response")" -gt 0
  test "$(stat -c '%s' "$response")" -le "$maximum_response_bytes"
  head -n 1 "$response" | tr -d '\r' | grep -Eq '^HTTP/1\.[01] 200([[:space:]]|$)'
  tr -d '\r' < "$response" | grep -Eqi '^content-type:[[:space:]]*(application|text)/[^[:space:];]+'
  grep -Fq "$body_marker" "$response"
  printf 'DISTRIBUTED_PROBE_%s=PASS\n' "$name"
}

probe readiness '/health/ready' 'ready'
probe wms '/ows?SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0' 'WMS_Capabilities'
probe wfs '/ows?SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0' 'WFS_Capabilities'
probe wmts '/ows?SERVICE=WMTS&REQUEST=GetCapabilities&VERSION=1.0.0' 'Capabilities'

printf 'DISTRIBUTED_PROBE_REQUEST_COUNT=4\n'
printf 'DISTRIBUTED_PROBE_GATE=PASS\n'
