#!/usr/bin/env bash
# 공용 출시 도구(release.desktop.json linux.prepareScript)가 Linux 빌드 장비에서 cargo 빌드 뒤에 부른다.
# 관리자 웹을 Next.js standalone 으로 지어 apps/admin/.next 에 둔다. 패키지로 묶는 일은 package-linux-release.sh 가 한다.
#
# lint · typecheck · test 는 Windows 준비 단계(prepare-windows-release-payload.ps1)에서 한 번 돌렸으므로 여기서는
# 의존성 설치와 빌드만 한다. Next standalone 에는 플랫폼별 모듈이 들어갈 수 있어 Windows 결과물을 쓰지 않는다.
set -Eeuo pipefail

version=""
payload_dir=""
source "$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)/packaged-node-linux.sh"
node_home=""

while (($#)); do
  case "$1" in
    --version) version="${2:?missing value for --version}"; shift 2 ;;
    --payload-dir) payload_dir="${2:?missing value for --payload-dir}"; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
: "$payload_dir"

if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo 'version must use stable three-part SemVer' >&2
  exit 2
fi
node_home="$(geo_packaged_node_home)"
if [[ ! -x "${node_home}/bin/node" || ! -x "${node_home}/bin/npm" ]]; then
  echo "Pinned Node.js 24.22.2 is incomplete: ${node_home}" >&2
  exit 1
fi
node_version="$("${node_home}/bin/node" --version)"

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
admin_root="$(cd -- "${script_dir}/../apps/admin" && pwd -P)"
"${node_home}/bin/node" "${admin_root}/scripts/check-node-runtime.mjs"
package_version="$("${node_home}/bin/node" -p "require('${admin_root}/package.json').version")"
if [[ "$package_version" != "$version" ]]; then
  echo "apps/admin package.json version (${package_version}) does not match the release (${version})" >&2
  exit 1
fi

# 같은 커밋의 소스 폴더에서 다시 도는 경우(resume)에는 이미 만든 빌드를 그대로 쓴다.
marker="${admin_root}/.next/.tastegeo-release-version"
if [[ -f "$marker" && "$(cat "$marker")" == "$version" &&
      "$(cat "${marker}.node" 2>/dev/null)" == 'v24.22.2' &&
      -f "${admin_root}/.next/BUILD_ID" && -f "${admin_root}/.next/standalone/server.js" ]]; then
  echo "Reusing the Linux admin web standalone build for ${version}."
  exit 0
fi

export PATH="${node_home}/bin:${PATH}"
echo "Building Linux admin web ${version} with Node.js ${node_version}..."
npm --prefix "$admin_root" ci --no-audit --no-fund
npm --prefix "$admin_root" run build
if [[ ! -f "${admin_root}/.next/BUILD_ID" || ! -f "${admin_root}/.next/standalone/server.js" ]]; then
  echo 'Linux admin web standalone build output is incomplete' >&2
  exit 1
fi
printf '%s\n' "$version" >"$marker"
printf '%s\n' "$node_version" >"${marker}.node"
echo "Linux admin web build ready: ${admin_root}/.next/standalone"
