#!/usr/bin/env bash
set -euo pipefail

readonly host=127.0.0.1
readonly port=8081
readonly maximum_response_bytes=2097152
: "${TASTEGEO_PROBE_ADMIN_TOKEN:?administrator probe credential is required}"
: "${TASTEGEO_PROBE_MUTATE:?mutation mode is required}"

request() {
  local name=$1
  local method=$2
  local path=$3
  local expected_status=$4
  local marker=$5
  local body=${6:-}
  local content_type=${7:-application/json}
  local response
  response=$(mktemp)
  trap 'rm -f "$response"' RETURN

  timeout 10 bash -euc '
    exec 3<>/dev/tcp/'"$host"'/'"$port"'
    printf "%s %s HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer %s\r\nContent-Type: %s\r\nContent-Length: %s\r\nConnection: close\r\n\r\n%s" "$1" "$2" "$3" "$5" "${#4}" "$4" >&3
    cat <&3
  ' _ "$method" "$path" "$TASTEGEO_PROBE_ADMIN_TOKEN" "$body" "$content_type" > "$response"

  if ! test "$(stat -c '%s' "$response")" -gt 0 ||
     ! test "$(stat -c '%s' "$response")" -le "$maximum_response_bytes"; then
    printf 'PRODUCTION_MOUNT_PROBE_%s=INVALID_SIZE\n' "$name" >&2
    return 1
  fi
  if ! head -n 1 "$response" | tr -d '\r' | grep -Eq "^HTTP/1\.[01] ${expected_status}([[:space:]]|$)"; then
    printf 'PRODUCTION_MOUNT_PROBE_%s=UNEXPECTED_STATUS_%s\n' "$name" "$(head -n 1 "$response" | tr -d '\r' | cut -d ' ' -f 2)" >&2
    return 1
  fi
  if [ "$marker" != '-' ] && ! grep -Fq "$marker" "$response"; then
    printf 'PRODUCTION_MOUNT_PROBE_%s=MISSING_MARKER\n' "$name" >&2
    return 1
  fi
  printf 'PRODUCTION_MOUNT_PROBE_%s=PASS\n' "$name"
}

tile_request() {
  local response_headers response_body status content_type digest
  response_headers=$(mktemp)
  response_body=$(mktemp)
  trap 'rm -f "$response_headers" "$response_body"' RETURN

  timeout 20 bash -euc '
    exec 3<>/dev/tcp/'"$host"'/'"$port"'
    printf "%b" "GET /ows?SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=oci_mount_probe%3Aoci_raster&STYLE=&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0 HTTP/1.1\r\nHost: localhost\r\n" >&3
    printf "Authorization: Bearer %s\r\nConnection: close\r\n\r\n" "$1" >&3
    IFS= read -r status <&3
    printf "%s\n" "$status" > "$2"
    while IFS= read -r header <&3; do
      header=${header%$'"'"'\r'"'"'}
      test -n "$header" || break
      printf "%s\n" "$header" >> "$2"
    done
    cat <&3 > "$3"
  ' _ "$TASTEGEO_PROBE_ADMIN_TOKEN" "$response_headers" "$response_body"

  status=$(head -n 1 "$response_headers" | tr -d '\r')
  if ! printf '%s' "$status" | grep -Eq '^HTTP/1\.[01] 200([[:space:]]|$)'; then
    local exception_code locator
    exception_code=$(grep -ao 'exceptionCode="[A-Za-z0-9_.-]*"' "$response_body" | head -n 1 | cut -d '"' -f 2 || true)
    locator=$(grep -ao 'locator="[A-Za-z0-9_./-]*"' "$response_body" | head -n 1 | cut -d '"' -f 2 || true)
    printf 'PRODUCTION_MOUNT_PROBE_TILE=UNEXPECTED_STATUS_%s_CODE_%s_LOCATOR_%s\n' "$(printf '%s' "$status" | cut -d ' ' -f 2)" "${exception_code:-unknown}" "${locator:-none}" >&2
    return 1
  fi
  content_type=$(grep -i '^content-type:' "$response_headers" | head -n 1 | tr -d '\r' | tr '[:upper:]' '[:lower:]')
  if ! printf '%s' "$content_type" | grep -Eq '^content-type:[[:space:]]*image/png([[:space:]]|;|$)'; then
    printf 'PRODUCTION_MOUNT_PROBE_TILE=UNEXPECTED_MEDIA\n' >&2
    return 1
  fi
  if ! test "$(stat -c '%s' "$response_body")" -gt 8 ||
     ! test "$(stat -c '%s' "$response_body")" -le "$maximum_response_bytes"; then
    printf 'PRODUCTION_MOUNT_PROBE_TILE=INVALID_SIZE\n' >&2
    return 1
  fi
  if ! test "$(od -An -tx1 -N8 "$response_body" | tr -d ' \n')" = '89504e470d0a1a0a'; then
    printf 'PRODUCTION_MOUNT_PROBE_TILE=INVALID_SIGNATURE\n' >&2
    return 1
  fi
  digest=$(sha256sum "$response_body" | cut -d ' ' -f 1)
  printf 'PRODUCTION_MOUNT_TILE_SHA256=%s\n' "$digest"
  printf 'PRODUCTION_MOUNT_PROBE_TILE=PASS\n'
}

request readiness GET '/health/ready' 200 ready
request wms GET '/ows?SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0' 200 WMS_Capabilities
request wfs GET '/ows?SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0' 200 WFS_Capabilities
request wmts GET '/ows?SERVICE=WMTS&REQUEST=GetCapabilities&VERSION=1.0.0' 200 Capabilities
if [ "$TASTEGEO_PROBE_MUTATE" = true ]; then
  request workspace_create POST '/rest/workspaces.json' 201 - '{"workspace":{"name":"oci_mount_probe"}}'
  request coverage_store_create POST '/rest/workspaces/oci_mount_probe/coveragestores.json' 201 - '{"coverageStore":{"name":"oci_raster","type":"GeoTIFF","url":"file:data/oci-raster.tif","workspace":"oci_mount_probe"}}'
  request coverage_create POST '/rest/workspaces/oci_mount_probe/coveragestores/oci_raster/coverages.json' 201 - '{"coverage":{"name":"oci_raster","nativeName":"oci_raster","srs":"EPSG:4326","store":{"name":"oci_raster"}}}'
  request style_create POST '/rest/workspaces/oci_mount_probe/styles?name=oci_raster' 201 - '<StyledLayerDescriptor><Rule><RasterSymbolizer><Opacity>1</Opacity></RasterSymbolizer></Rule></StyledLayerDescriptor>' 'application/vnd.ogc.sld+xml'
  request layer_style PUT '/rest/workspaces/oci_mount_probe/layers/oci_raster.json' 200 - '{"layer":{"name":"oci_raster","defaultStyle":{"name":"oci_raster"}}}'
elif [ "$TASTEGEO_PROBE_MUTATE" != false ]; then
  printf 'invalid mutation mode\n' >&2
  exit 1
fi
request workspace_read GET '/rest/workspaces/oci_mount_probe.json' 200 oci_mount_probe
tile_request

printf 'PRODUCTION_MOUNT_PROBE_GATE=PASS\n'
