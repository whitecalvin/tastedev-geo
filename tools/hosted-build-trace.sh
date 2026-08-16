#!/usr/bin/env bash
set -euo pipefail

readonly MAX_INVOCATIONS=100000
readonly MAX_EXPLICIT_INPUTS_PER_INVOCATION=1000
readonly MAX_EXPLICIT_INPUT_BYTES=$((64 * 1024 * 1024))
readonly MAX_GENERATED_FILES=10000
readonly MAX_GENERATED_FILE_BYTES=$((64 * 1024 * 1024))
readonly MAX_GENERATED_TOTAL_BYTES=$((1024 * 1024 * 1024))
readonly ALLOWED_TOOLS='cc gcc clang c++ g++ clang++ ar llvm-ar ranlib nasm cmake make gmake pkg-config perl python python3 git rustc'

fail() {
  printf '%s\n' 'hosted build trace contract failed' >&2
  exit 1
}

is_allowed_tool() {
  local candidate=$1 tool
  for tool in $ALLOWED_TOOLS; do
    [[ "$candidate" == "$tool" ]] && return 0
  done
  return 1
}

write_wrapper() {
  local wrapper=$1 real=$2 label=$3 trace_root=$4
  printf '#!/usr/bin/env bash\nreal=%q\nlabel=%q\ntrace_root=%q\n' \
    "$real" "$label" "$trace_root" > "$wrapper"
  cat >> "$wrapper" <<'WRAPPER'
set -uo pipefail
input_records=$(mktemp /tmp/geoserver-rs-build-input.XXXXXXXXXXXX) || exit 125
input_count=0
for candidate in "$@"; do
  [[ "$candidate" == @* ]] && candidate=${candidate#@}
  if [[ -f "$candidate" && ! -L "$candidate" ]]; then
    input_length=$(stat -c %s -- "$candidate") || exit 125
    (( input_length <= 67108864 )) || exit 125
    input_digest=$(sha256sum "$candidate" | awk '{print $1}') || exit 125
    printf '%s\0%s\0' "$input_length" "$input_digest" >> "$input_records" || exit 125
    input_count=$((input_count + 1))
    (( input_count <= 1000 )) || exit 125
  fi
done
explicit_input_sha=$(sha256sum "$input_records" | awk '{print $1}') || exit 125
rm -f "$input_records" || exit 125
set +e
"$real" "$@"
status=$?
set -e
argv_sha=$(printf '%s\0' "$@" | sha256sum | awk '{print $1}') || exit 125
record=$(mktemp "$trace_root/records/invocation.XXXXXXXXXXXX") || exit 125
printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$label" "$#" "$argv_sha" "$input_count" "$explicit_input_sha" "$status" > "$record" || exit 125
exit "$status"
WRAPPER
  chmod 0500 "$wrapper"
}

prepare() {
  [[ $# -eq 1 ]] || fail
  local trace_root=$1 tool real wrapper
  [[ "$trace_root" == /build-target/* && "$trace_root" != *$'\n'* ]] || fail
  [[ ! -e "$trace_root" ]] || fail
  mkdir -p "$trace_root/records" "$trace_root/wrappers"
  : > "$trace_root/env.sh"

  for tool in $ALLOWED_TOOLS; do
    [[ "$tool" == rustc ]] && continue
    real=$(command -v -- "$tool" 2>/dev/null || true)
    [[ "$real" == /* && -x "$real" ]] || continue
    wrapper="$trace_root/wrappers/$tool"
    write_wrapper "$wrapper" "$real" "$tool" "$trace_root"
  done

  printf '#!/usr/bin/env bash\ntrace_root=%q\n' "$trace_root" > "$trace_root/rustc-wrapper"
  cat >> "$trace_root/rustc-wrapper" <<'RUSTC_WRAPPER'
set -uo pipefail
real=$1
shift
if [[ "$real" != /* ]]; then
  [[ "$real" == rustc ]] || exit 125
  real=$(command -v -- rustc) || exit 125
fi
[[ "$real" == /* && -x "$real" ]] || exit 125
input_records=$(mktemp /tmp/geoserver-rs-build-input.XXXXXXXXXXXX) || exit 125
input_count=0
for candidate in "$@"; do
  [[ "$candidate" == @* ]] && candidate=${candidate#@}
  if [[ -f "$candidate" && ! -L "$candidate" ]]; then
    input_length=$(stat -c %s -- "$candidate") || exit 125
    (( input_length <= 67108864 )) || exit 125
    input_digest=$(sha256sum "$candidate" | awk '{print $1}') || exit 125
    printf '%s\0%s\0' "$input_length" "$input_digest" >> "$input_records" || exit 125
    input_count=$((input_count + 1))
    (( input_count <= 1000 )) || exit 125
  fi
done
explicit_input_sha=$(sha256sum "$input_records" | awk '{print $1}') || exit 125
rm -f "$input_records" || exit 125
set +e
"$real" "$@"
status=$?
set -e
argv_sha=$(printf '%s\0' "$@" | sha256sum | awk '{print $1}') || exit 125
record=$(mktemp "$trace_root/records/invocation.XXXXXXXXXXXX") || exit 125
printf '%s\t%s\t%s\t%s\t%s\t%s\n' rustc "$#" "$argv_sha" "$input_count" "$explicit_input_sha" "$status" > "$record" || exit 125
exit "$status"
RUSTC_WRAPPER
  chmod 0500 "$trace_root/rustc-wrapper"

  printf 'export PATH=%q:"$PATH"\n' "$trace_root/wrappers" >> "$trace_root/env.sh"
  printf 'export RUSTC_WRAPPER=%q\n' "$trace_root/rustc-wrapper" >> "$trace_root/env.sh"
  [[ -x "$trace_root/wrappers/cc" ]] && printf 'export CC=%q\n' "$trace_root/wrappers/cc" >> "$trace_root/env.sh"
  [[ -x "$trace_root/wrappers/c++" ]] && printf 'export CXX=%q\n' "$trace_root/wrappers/c++" >> "$trace_root/env.sh"
  [[ -x "$trace_root/wrappers/ar" ]] && printf 'export AR=%q\n' "$trace_root/wrappers/ar" >> "$trace_root/env.sh"
  [[ -x "$trace_root/wrappers/ranlib" ]] && printf 'export RANLIB=%q\n' "$trace_root/wrappers/ranlib" >> "$trace_root/env.sh"
  chmod 0400 "$trace_root/env.sh"
}

summarize() {
  [[ $# -eq 3 ]] || fail
  local trace_root=$1 target_root=$2 output=$3 record_count=0
  local normalized input_normalized generated_records tool argc digest input_count input_digest status file relative length file_digest
  local explicit_input_count=0 generated_count=0 generated_bytes=0 trace_digest input_trace_digest generated_digest tools_json
  [[ "$trace_root" == /build-target/* && "$target_root" == /build-target && "$output" == /build-target/* ]] || fail
  [[ -d "$trace_root/records" && -d "$target_root/release/build" && ! -e "$output" ]] || fail
  normalized=$(mktemp /tmp/geoserver-rs-build-trace.XXXXXXXXXXXX)
  input_normalized=$(mktemp /tmp/geoserver-rs-input-trace.XXXXXXXXXXXX)
  generated_records=$(mktemp /tmp/geoserver-rs-generated.XXXXXXXXXXXX)
  trap 'rm -f "$normalized" "$input_normalized" "$generated_records"' RETURN

  while IFS= read -r -d '' file; do
    [[ -f "$file" && ! -L "$file" ]] || fail
    IFS=$'\t' read -r tool argc digest input_count input_digest status < "$file" || fail
    is_allowed_tool "$tool" || fail
    [[ "$argc" =~ ^[0-9]{1,6}$ && "$digest" =~ ^[a-f0-9]{64}$ && "$input_count" =~ ^[0-9]{1,4}$ && "$input_digest" =~ ^[a-f0-9]{64}$ && "$status" =~ ^[0-9]{1,3}$ ]] || fail
    (( status <= 255 )) || fail
    (( input_count <= MAX_EXPLICIT_INPUTS_PER_INVOCATION )) || fail
    explicit_input_count=$((explicit_input_count + input_count))
    (( explicit_input_count <= MAX_INVOCATIONS * MAX_EXPLICIT_INPUTS_PER_INVOCATION )) || fail
    printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$tool" "$argc" "$digest" "$input_count" "$input_digest" "$status" >> "$normalized"
    record_count=$((record_count + 1))
    (( record_count <= MAX_INVOCATIONS )) || fail
  done < <(find "$trace_root/records" -mindepth 1 -maxdepth 1 -type f -print0)
  (( record_count > 0 )) || fail
  LC_ALL=C sort -o "$normalized" "$normalized"
  trace_digest=$(sha256sum "$normalized" | awk '{print $1}')
  cut -f1,4,5 "$normalized" > "$input_normalized"
  input_trace_digest=$(sha256sum "$input_normalized" | awk '{print $1}')
  tools_json=$(cut -f1 "$normalized" | LC_ALL=C sort -u | awk 'BEGIN { printf "[" } { if (NR > 1) printf ","; printf "\"%s\"", $0 } END { printf "]" }')

  if find "$target_root/release/build" -type l -path '*/out/*' -print -quit | grep -q .; then
    fail
  fi
  while IFS= read -r -d '' file; do
    [[ -f "$file" && ! -L "$file" ]] || fail
    relative=${file#"$target_root/"}
    [[ "$relative" != "$file" && "$relative" != *$'\n'* && "$relative" != *$'\r'* && "$relative" != *$'\t'* ]] || fail
    length=$(stat -c %s -- "$file")
    [[ "$length" =~ ^[0-9]+$ ]] || fail
    (( length <= MAX_GENERATED_FILE_BYTES )) || fail
    generated_count=$((generated_count + 1))
    generated_bytes=$((generated_bytes + length))
    (( generated_count <= MAX_GENERATED_FILES && generated_bytes <= MAX_GENERATED_TOTAL_BYTES )) || fail
    file_digest=$(sha256sum "$file" | awk '{print $1}')
    printf '%s\0%s\0%s\0' "$relative" "$length" "$file_digest" >> "$generated_records"
  done < <(find "$target_root/release/build" -type f -path '*/out/*' -print0 | LC_ALL=C sort -z)
  (( generated_count > 0 )) || fail
  generated_digest=$(sha256sum "$generated_records" | awk '{print $1}')

  printf '{"schema_version":1,"wrapper_mode":"common-tool-and-rustc","invocation_count":%s,"unique_tools":%s,"trace_sha256":"%s","explicit_input_count":%s,"explicit_input_trace_sha256":"%s","generated_file_count":%s,"generated_total_bytes":%s,"generated_tree_sha256":"%s"}\n' \
    "$record_count" "$tools_json" "$trace_digest" "$explicit_input_count" "$input_trace_digest" "$generated_count" "$generated_bytes" "$generated_digest" > "$output"
  chmod 0400 "$output"
}

case "${1:-}" in
  prepare) shift; prepare "$@" ;;
  summarize) shift; summarize "$@" ;;
  *) fail ;;
esac
