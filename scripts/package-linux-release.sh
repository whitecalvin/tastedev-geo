#!/usr/bin/env bash
set -Eeuo pipefail
# 멈추면 어느 줄 · 어떤 명령에서인지 알린다(geo 0.1.12 는 아무 말 없이 멈췄다).
trap 'echo "package-linux-release.sh: ${LINENO} 번째 줄에서 멈췄습니다: ${BASH_COMMAND}" >&2' ERR

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
source_dir="$(cd -- "${script_dir}/.." && pwd -P)"
payload_dir=""
output_dir=""
package_name=""
version=""
packager_script=""
icon_path=""
desktop_categories_base64=""
formats="deb,appimage"
rpm_license=""

usage() {
  cat <<'EOF'
Usage: ./scripts/package-linux-release.sh --payload-dir PATH --output-dir PATH \
  --package-name NAME --version X.Y.Z --packager-script PATH --icon PATH \
  --desktop-categories-base64 BASE64 [--formats deb,appimage,rpm] [--rpm-license TEXT]

Called by the shared release tool (release.desktop.json linux.packageScript)
on the Linux build host after the Rust binary (payload dir) and the admin web
standalone build (apps/admin/.next) exist. Creates the reproducible, secret-free
TASTEGEO tar.gz plus the requested installer formats in the output directory.
It does not build, deploy, or sign the product.
EOF
}

while (($#)); do
  case "$1" in
    --payload-dir) payload_dir="${2:?missing value for --payload-dir}"; shift 2 ;;
    --output-dir) output_dir="${2:?missing value for --output-dir}"; shift 2 ;;
    --package-name) package_name="${2:?missing value for --package-name}"; shift 2 ;;
    --version) version="${2:?missing value for --version}"; shift 2 ;;
    --packager-script) packager_script="${2:?missing value for --packager-script}"; shift 2 ;;
    --icon) icon_path="${2:?missing value for --icon}"; shift 2 ;;
    --desktop-categories-base64) desktop_categories_base64="${2:?missing value for --desktop-categories-base64}"; shift 2 ;;
    --formats) formats="${2?missing value for --formats}"; shift 2 ;;  # 빈 값 = 설치 패키지 없음
    --rpm-license) rpm_license="${2:?missing value for --rpm-license}"; shift 2 ;;
    --help|-h) usage; exit 0 ;;
    *) echo "unknown argument: $1" >&2; usage >&2; exit 2 ;;
  esac
done

if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo 'version must use stable three-part SemVer' >&2
  exit 2
fi
if [[ -z "$payload_dir" || -z "$output_dir" || "$payload_dir" != /* || "$output_dir" != /* ]]; then
  echo 'payload and output directories must be absolute paths' >&2
  exit 2
fi
# 리눅스 설치 이름 · 파일 이름은 tastedev-geo(-<판>-linux-x86_64)(제품 ID 규칙 2026-10-01).
if [[ "$package_name" != "tastedev-geo-${version}-linux-x86_64" ]]; then
  echo "unexpected package name: ${package_name}" >&2
  exit 2
fi
build_deb=false
build_appimage=false
build_rpm=false
packager_formats=()
IFS=',' read -r -a requested_formats <<< "$formats"
for format in "${requested_formats[@]}"; do
  case "$format" in
    deb) build_deb=true; packager_formats+=(deb) ;;
    appimage) build_appimage=true; packager_formats+=(appimage) ;;
    rpm) build_rpm=true ;;  # DEB 파일 트리로 만든다(TASTEMAIL 과 같다), 공용 패키저에는 넘기지 않는다
    *) echo "unsupported TASTEGEO Linux package format: ${format}" >&2; exit 2 ;;
  esac
done
if [[ "$build_rpm" == true && "$build_deb" != true ]]; then
  echo 'TASTEGEO RPM is built from the DEB file tree; request deb together with rpm' >&2
  exit 2
fi
if [[ "$build_rpm" == true && ( -z "$rpm_license" || "$rpm_license" == *$'\n'* ) ]]; then
  echo 'RPM packaging requires a single-line --rpm-license' >&2
  exit 2
fi
if [[ "$build_rpm" == true ]] && ! command -v rpmbuild >/dev/null 2>&1; then
  echo 'RPM packaging requires rpmbuild. On Ubuntu, install it first: sudo apt install rpm' >&2
  exit 2
fi
desktop_categories="$(printf '%s' "$desktop_categories_base64" | base64 --decode)"
binary_path="${payload_dir}/tastegeo-server"
admin_root="${source_dir}/apps/admin"
# Every Linux payload embeds the same pinned Node.js 24.22.3 used to build Admin.
source "${script_dir}/packaged-node-linux.sh"
node_home="$(geo_packaged_node_home)"
bundled_node_path=/usr/lib/tastegeo/node/bin/node
node_source="$(readlink -f -- "${node_home}/bin/node" 2>/dev/null || true)"
if [[ -z "$node_source" || ! -f "$node_source" || ! -x "$node_source" ]]; then
  echo "Pinned Node.js 24.22.3 to bundle is missing: ${node_home}/bin/node" >&2
  exit 1
fi
node_version="$("$node_source" --version)"
[[ "$node_version" == v24.22.3 ]] || { echo 'GEO bundled Node must be exactly 24.22.3' >&2; exit 1; }
"$node_source" "${admin_root}/scripts/check-node-runtime.mjs"
node_license="${node_home}/LICENSE"
if [[ ! -f "$node_license" ]]; then
  echo "Node.js LICENSE is missing: ${node_license}" >&2
  exit 1
fi
if [[ "${#packager_formats[@]}" -gt 0 ]] && [[ "$packager_script" != /* || ! -f "$packager_script" || "$icon_path" != /* || ! -f "$icon_path" ]]; then
  echo 'packager script and AppImage icon must be existing absolute paths' >&2
  exit 2
fi
binary_path="$(readlink -f -- "$binary_path")"
admin_root="$(readlink -f -- "$admin_root")"
if [[ ! -f "$binary_path" || -L "$binary_path" || ! -x "$binary_path" ]]; then
  echo "release binary is missing or unsafe: ${binary_path}" >&2
  exit 1
fi
if [[ "$(uname -m)" != x86_64 ]]; then
  echo "Linux package requires x86_64; found $(uname -m)" >&2
  exit 1
fi
if [[ ! -f "${admin_root}/.next/standalone/server.js" || ! -f "${admin_root}/.next/BUILD_ID" ]]; then
  echo 'verified admin web standalone output is incomplete' >&2
  exit 1
fi
if [[ "$(cat "${admin_root}/.next/.tastegeo-release-version" 2>/dev/null)" != "$version" ]]; then
  echo 'admin web standalone output was not built for this release (scripts/build-admin-linux.sh)' >&2
  exit 1
fi

for source_file in \
  "${source_dir}/packaging/linux/README-LINUX.txt"   "${source_dir}/docs/operations/cluster.md" \
  "${source_dir}/packaging/linux/install-tastegeo.sh" \
  "${source_dir}/packaging/linux/uninstall-tastegeo.sh" \
  "${source_dir}/packaging/linux/init-tastegeo-config.sh" \
  "${source_dir}/packaging/linux/apply-package-services.sh" \
  "${source_dir}/packaging/linux/open-admin.sh" \
  "${source_dir}/packaging/linux/tastegeo-server.service.in" \
  "${source_dir}/packaging/linux/tastegeo-admin.service.in" \
  "${source_dir}/apps/admin/scripts/hash-admin-password.mjs" \
  "${source_dir}/docs/native-config.example.json"; do
  if [[ ! -f "$source_file" || -L "$source_file" ]]; then
    echo "required package file is missing or unsafe: ${source_file}" >&2
    exit 1
  fi
done

install -d -m 0755 "$output_dir"
package_base="$package_name"
package_path="${output_dir}/${package_base}.tar.gz"
temporary_package="${package_path}.tmp.$$"
stage_dir="$(mktemp -d "${TMPDIR:-/tmp}/tastegeo-linux-package.XXXXXX")"
cleanup() {
  rm -f -- "$temporary_package"
  if [[ "$stage_dir" == "${TMPDIR:-/tmp}"/tastegeo-linux-package.* && -d "$stage_dir" ]]; then
    rm -rf -- "$stage_dir"
  fi
}
trap cleanup EXIT

package_root="${stage_dir}/${package_base}"
install -d -m 0755 "${package_root}/bin" "${package_root}/admin"
install -m 0755 "$binary_path" "${package_root}/bin/tastegeo-server"
install -d -m 0755 "${package_root}/node/bin"
install -m 0755 "$node_source" "${package_root}/node/bin/node"
install -m 0644 "$node_license" "${package_root}/node/LICENSE"
printf '%s\n' "$node_version" >"${package_root}/node/VERSION"
cp -a -- "${admin_root}/.next/standalone/." "${package_root}/admin/"
install -d -m 0755 "${package_root}/admin/.next/static"
cp -a -- "${admin_root}/.next/static/." "${package_root}/admin/.next/static/"
rm -rf -- "${package_root}/admin/public"
cp -a -- "${admin_root}/public" "${package_root}/admin/public"
# 빌드 장비의 비밀 값이 따라오지 않게(.env* 는 설치본에 넣지 않는다).
find "${package_root}/admin" -maxdepth 1 -name '.env*' -type f -delete
install -m 0755 "${source_dir}/packaging/linux/install-tastegeo.sh" "${package_root}/install-tastegeo.sh"
install -m 0755 "${source_dir}/packaging/linux/uninstall-tastegeo.sh" "${package_root}/uninstall-tastegeo.sh"
install -m 0755 "${source_dir}/packaging/linux/init-tastegeo-config.sh" "${package_root}/init-tastegeo-config.sh"
install -m 0755 "${source_dir}/packaging/linux/apply-package-services.sh" "${package_root}/apply-package-services.sh"
install -m 0644 "${source_dir}/packaging/linux/tastegeo-server.service.in" "${package_root}/tastegeo-server.service.in"
install -m 0644 "${source_dir}/packaging/linux/tastegeo-admin.service.in" "${package_root}/tastegeo-admin.service.in"
install -m 0644 "${source_dir}/packaging/linux/README-LINUX.txt" "${package_root}/README-LINUX.txt"
install -m 0644 "${source_dir}/LICENSE.md" "${source_dir}/NOTICE.md" "${package_root}/"
install -m 0644 "${source_dir}/docs/operations/cluster.md" "${package_root}/cluster.md"
install -m 0644 "${source_dir}/apps/admin/scripts/hash-admin-password.mjs" "${package_root}/hash-admin-password.mjs"
install -m 0644 "${source_dir}/docs/native-config.example.json" "${package_root}/native-config.example.json"
# 샘플 데이터 — 처음 설치 때 빈 data 폴더에 넣는다(init-tastegeo-config.sh).
cp -R -- "${source_dir}/packaging/sample-data" "${package_root}/sample-data"
find "${package_root}/sample-data" -type d -exec chmod 0755 {} +
find "${package_root}/sample-data" -type f -exec chmod 0644 {} +
printf '%s\n' "$version" >"${package_root}/release-version.txt"
printf '%s\n' 'tastegeo-server' >"${package_root}/service-name.txt"
printf '%s\n' 'tastegeo-admin' >"${package_root}/admin-service-name.txt"

tar --sort=name --mtime='UTC 1970-01-01' --owner=0 --group=0 --numeric-owner \
  -C "$stage_dir" -cf - "$package_base" | gzip -n -9 >"$temporary_package"
mv -f -- "$temporary_package" "$package_path"
if [[ "${#packager_formats[@]}" -eq 0 ]]; then
  sha256sum "$package_path"
  exit 0
fi
chmod 0755 "$packager_script"
packager_payload="${stage_dir}/packager-payload"
install -d -m 0755 "$packager_payload"
install -m 0755 "${package_root}/bin/tastegeo-server" "${packager_payload}/tastegeo-server"
cp -a -- "${package_root}/admin" "${packager_payload}/admin"
cp -a -- "${package_root}/node" "${packager_payload}/node"
install -m 0644 "${source_dir}/LICENSE.md" "${source_dir}/NOTICE.md" "${packager_payload}/"
find "${packager_payload}/admin" -type d -exec chmod 0755 {} +
find "${packager_payload}/admin" -type f -exec chmod 0644 {} +
"$packager_script" \
  --package-prefix tastegeo \
  --package-name tastedev-geo \
  --file-base "$package_base" \
  --product-name TASTEGEO \
  --version "$version" \
  --identifier com.gxsoft.tastedev.geo \
  --payload-dir "$packager_payload" \
  --main-executable tastegeo-server \
  --output-dir "$output_dir" \
  --icon "$icon_path" \
  --desktop-categories "$desktop_categories" \
  --formats "$(IFS=,; echo "${packager_formats[*]}")"

if [[ "$build_deb" != true ]]; then
  sha256sum "$package_path"
  if [[ "$build_appimage" == true ]]; then sha256sum "${output_dir}/${package_base}.AppImage"; fi
  exit 0
fi
deb_path="${output_dir}/${package_base}.deb"
deb_root="${stage_dir}/deb-root"
dpkg-deb --raw-extract "$deb_path" "$deb_root"
install -d -m 0755 \
  "${deb_root}/lib/systemd/system" \
  "${deb_root}/usr/libexec/tastegeo" \
  "${deb_root}/usr/share/doc/tastegeo/examples" \
  "${deb_root}/opt/tastegeo/admin" \
  "${deb_root}/usr/share/applications"
# 아이콘은 공용 패키저가 hicolor 표준 크기와 pixmaps 로 이미 넣었다. .desktop 만 관리자 웹을 여는 항목으로 바꾼다.
cat >"${deb_root}/usr/share/applications/tastegeo.desktop" <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name=TASTEGEO
Comment=Open the local TASTEGEO admin console
Exec=/usr/bin/tastegeo-open
TryExec=/usr/bin/tastegeo-open
Icon=tastegeo
Terminal=false
Categories=${desktop_categories}
Keywords=gis;ogc;wms;wfs;map;geoserver;
StartupNotify=true
EOF
sed 's|@TASTEGEO_BINARY@|/usr/bin/tastegeo-server|g' \
  "${source_dir}/packaging/linux/tastegeo-server.service.in" \
  >"${deb_root}/lib/systemd/system/tastegeo-server.service"
sed -e "s|@NODE_BINARY@|${bundled_node_path}|g" -e 's|@ADMIN_SERVER@|/opt/tastegeo/admin/server.js|g' \
  -e 's|@ADMIN_ROOT@|/opt/tastegeo/admin|g' \
  "${source_dir}/packaging/linux/tastegeo-admin.service.in" \
  >"${deb_root}/lib/systemd/system/tastegeo-admin.service"
chmod 0644 "${deb_root}/lib/systemd/system/tastegeo-server.service" "${deb_root}/lib/systemd/system/tastegeo-admin.service"
install -m 0755 "${source_dir}/packaging/linux/init-tastegeo-config.sh" "${deb_root}/usr/libexec/tastegeo/init-config"
install -m 0755 "${source_dir}/packaging/linux/apply-package-services.sh" "${deb_root}/usr/libexec/tastegeo/apply-package-services"
install -m 0644 "${source_dir}/packaging/linux/transition-services.mjs" "${deb_root}/usr/libexec/tastegeo/transition-services.mjs"
install -m 0644 "${source_dir}/apps/admin/scripts/hash-admin-password.mjs" "${deb_root}/usr/libexec/tastegeo/hash-admin-password.mjs"
install -m 0755 "${source_dir}/packaging/linux/open-admin.sh" "${deb_root}/usr/bin/tastegeo-open"
cp -a -- "${package_root}/admin/." "${deb_root}/opt/tastegeo/admin/"
# 공용 패키저(cargo-packager)는 payload 의 admin 을 자원으로 보고 /usr/lib/<주 실행 파일 이름>/admin 에도 넣는다.
# 서비스는 /opt/tastegeo/admin 만 쓰므로 쓰이지 않는 한 벌을 뺀다. 예전에는 /usr/lib/tastegeo/admin 을 지워 빗나가,
# /usr/lib/tastegeo-server/admin 에 관리자 웹(1,737 파일)이 한 벌 더 남아 deb · rpm 이 두 배였다(0.1.9 까지).
# AppImage 는 그 자원 경로를 쓸 수 있어 손대지 않는다.
rm -rf -- "${deb_root}/usr/lib/tastegeo/admin" "${deb_root}/usr/lib/tastegeo-server/admin"
rm -rf -- "${deb_root}/usr/lib/tastegeo-server/node"
rmdir -- "${deb_root}/usr/lib/tastegeo-server" 2>/dev/null || true
install -d -m 0755 "${deb_root}/usr/lib/tastegeo/node/bin"
install -m 0755 "$node_source" "${deb_root}${bundled_node_path}"
install -m 0644 "$node_license" "${deb_root}/usr/share/doc/tastegeo/node-LICENSE"
printf '%s\n' "$node_version" >"${deb_root}/usr/lib/tastegeo/node/VERSION"
chmod 0644 "${deb_root}/usr/lib/tastegeo/node/VERSION"
install -m 0644 "${source_dir}/docs/native-config.example.json" "${deb_root}/usr/share/doc/tastegeo/examples/native.json"
install -m 0644 "${source_dir}/LICENSE.md" "${source_dir}/NOTICE.md" "${deb_root}/usr/share/doc/tastegeo/"
install -m 0644 "${source_dir}/docs/operations/cluster.md" "${deb_root}/usr/share/doc/tastegeo/cluster.md"
install -d -m 0755 "${deb_root}/usr/share/tastegeo"
cp -R -- "${package_root}/sample-data" "${deb_root}/usr/share/tastegeo/sample-data"
cat >"${deb_root}/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
/usr/libexec/tastegeo/init-config /usr/lib/tastegeo/node/bin/node /usr/libexec/tastegeo/hash-admin-password.mjs /usr/share/tastegeo/sample-data
/usr/libexec/tastegeo/apply-package-services
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t /usr/share/icons/hicolor || true
fi
# GNOME 앱 목록의 "TASTEDEV" 폴더 — 공용 패키저가 넣은 스크립트, 지금 로그인한 사용자에게 바로 적용(출시 도구 1.0.125)
/usr/libexec/tastegeo/tastedev-app-folder --all-sessions || true
exit 0
EOF
cat >"${deb_root}/DEBIAN/prerm" <<'EOF'
#!/bin/sh
set -e
if [ "$1" = remove ] && command -v systemctl >/dev/null 2>&1; then
  systemctl disable --now tastegeo-admin.service tastegeo-server.service tastegeo.service || true
fi
exit 0
EOF
cat >"${deb_root}/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
if command -v systemctl >/dev/null 2>&1; then
  systemctl daemon-reload || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t /usr/share/icons/hicolor || true
fi
exit 0
EOF
rm -f -- "${deb_root}/DEBIAN/md5sums"
# The service transition checks port ownership (ss) and serializes actions (flock).
if grep -q '^Depends:' "${deb_root}/DEBIAN/control"; then
  sed -i '/^Depends:/s/$/, systemd, iproute2, util-linux/' "${deb_root}/DEBIAN/control"
else
  sed -i '1i Depends: systemd, iproute2, util-linux' "${deb_root}/DEBIAN/control"
fi
chmod 0755 "${deb_root}/DEBIAN/postinst" "${deb_root}/DEBIAN/prerm" "${deb_root}/DEBIAN/postrm"
python3 "$(dirname -- "$packager_script")/Append-PackageRepositoryHook.py" "${deb_root}/DEBIAN/postinst"
rebuilt_deb="${output_dir}/.${package_base}.deb.new"
SOURCE_DATE_EPOCH=0 dpkg-deb --root-owner-group --build "$deb_root" "$rebuilt_deb"
mv -f -- "$rebuilt_deb" "$deb_path"

if [[ "$build_rpm" == true ]]; then
  # DEB 와 같은 파일 트리로 RPM 을 만든다(TASTEMAIL 의 package-linux-release.sh 와 같은 꼴). 달라지는 것은 두 가지다.
  #  - systemd 유닛: Fedora · RHEL 은 /lib 가 /usr/lib 를 가리키는 링크라 /usr/lib/systemd/system 으로 옮긴다.
  #  - 설치 스크립트: postinst · postrm 은 인자를 보지 않으므로 그대로 쓰고, prerm 만 RPM 인자 규칙(제거일 때 $1 = 0)으로 다시 쓴다.
  rpm_top="${stage_dir}/rpmbuild"
  rpm_root="${stage_dir}/rpm-root"
  mkdir -p -- "$rpm_top"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS} "$rpm_root"
  cp -a -- "${deb_root}/." "${rpm_root}/"
  rm -rf -- "${rpm_root}/DEBIAN"
  install -d -m 0755 "${rpm_root}/usr/lib/systemd/system"
  mv -- "${rpm_root}/lib/systemd/system/"* "${rpm_root}/usr/lib/systemd/system/"
  rmdir -- "${rpm_root}/lib/systemd/system" "${rpm_root}/lib/systemd" "${rpm_root}/lib" 2>/dev/null || true
  if [[ -e "${rpm_root}/lib" ]]; then
    echo 'unexpected files remain under /lib in the RPM tree' >&2
    exit 1
  fi

  # %files: 이 제품만 쓰는 폴더는 통째로 담고(관리자 웹 node_modules 의 파일 이름을 하나하나 이스케이프하지 않아도 된다),
  # 다른 패키지와 함께 쓰는 폴더는 파일만 담는다. 목록에 빠진 파일이 있으면 멈춘다.
  # 이 제품의 폴더는 손으로 적지 않고 실제 트리에서 찾는다: 이름에 tastegeo 가 든 가장 위쪽 폴더(예: opt/tastegeo,
  # usr/lib/tastegeo, usr/lib/tastegeo-server — cargo-packager 가 실행 파일 이름으로 만드는 자리). 예전에는 목록을 손으로
  # 적어 usr/lib/tastegeo-server 가 빠져 0.1.8 출시가 멈췄다.
  mapfile -t owned_dirs < <(cd -- "$rpm_root" && find . -mindepth 1 -type d -name '*tastegeo*' -prune -print | sed 's|^\./||' | LC_ALL=C sort)
  shared_dirs=(etc/xdg/autostart usr/bin usr/lib/systemd/system usr/share/applications usr/share/icons usr/share/pixmaps)
  files_list="${rpm_top}/SOURCES/files.list"
  : >"$files_list"
  for dir in "${owned_dirs[@]}"; do
    if [[ -e "${rpm_root}/${dir}" ]]; then printf '/%s\n' "$dir" >>"$files_list"; fi
  done
  # 있는 폴더만 넘긴다: 없는 폴더를 find 에 주면 실패(1)하고, pipefail 이라 스크립트가 아무 말 없이 멈춘다(geo 0.1.12).
  existing_shared_dirs=()
  for dir in "${shared_dirs[@]}"; do
    if [[ -e "${rpm_root}/${dir}" ]]; then existing_shared_dirs+=("$dir"); fi
  done
  if [[ "${#existing_shared_dirs[@]}" -gt 0 ]]; then
    (cd -- "$rpm_root" && find "${existing_shared_dirs[@]}" \( -type f -o -type l \) -print | LC_ALL=C sort | sed 's|^|/|') >>"$files_list"
  fi
  while IFS= read -r -d '' entry; do
    relative="${entry#"$rpm_root"/}"
    covered=false
    for dir in "${owned_dirs[@]}"; do
      if [[ "$relative" == "$dir" || "$relative" == "$dir"/* ]]; then covered=true; break; fi
    done
    if [[ "$covered" != true ]] && ! grep -Fxq "/${relative}" "$files_list"; then
      echo "file is not covered by the RPM file list: /${relative}" >&2
      exit 1
    fi
  done < <(find "$rpm_root" \( -type f -o -type l \) -print0)
  if grep -q '[[:space:]%*?[]' "$files_list"; then
    echo 'RPM file list contains characters that need escaping' >&2
    exit 1
  fi

  # 스크립트 안의 % 는 RPM 매크로로 읽히지 않게 %% 로 둔다.
  rpm_script() { sed 's/%/%%/g' -- "$1"; }
  tar --sort=name --mtime='UTC 1970-01-01' --owner=0 --group=0 --numeric-owner \
    -C "$rpm_root" -czf "${rpm_top}/SOURCES/rootfs.tar.gz" .
  {
    cat <<EOF
Name: tastedev-geo
Provides: tastegeo = ${version}-1
Obsoletes: tastegeo < ${version}-1
Version: ${version}
Release: 1
Summary: TASTEGEO native geospatial server and admin console
License: ${rpm_license}
URL: https://tastegeo.com/docs
BuildArch: x86_64
# 관리자 웹 node_modules 안의 스크립트 머리줄 · 네이티브 모듈 때문에 엉뚱한 의존성이 붙지 않게 자동 탐지를 끈다.
AutoReqProv: no
Requires: systemd
Requires: iproute
Requires: util-linux
Source0: rootfs.tar.gz
%global debug_package %{nil}
%global __os_install_post %{nil}

%description
TASTEGEO native geospatial (OGC WMS/WFS/WMTS) server with the local admin console.

%prep

%build

%install
mkdir -p %{buildroot}
tar -xzf %{SOURCE0} -C %{buildroot}
EOF
    printf '\n%%post\n'
    rpm_script "${deb_root}/DEBIAN/postinst"
    cat <<'EOF'

%preun
if [ "$1" -eq 0 ] && command -v systemctl >/dev/null 2>&1; then
  systemctl disable --now tastegeo-admin.service tastegeo-server.service tastegeo.service || true
fi
exit 0

%postun
EOF
    rpm_script "${deb_root}/DEBIAN/postrm"
    printf '\n%%files -f %s\n' "$files_list"
  } >"${rpm_top}/SPECS/tastegeo.spec"
  rpmbuild -bb --define "_topdir ${rpm_top}" --define '_build_id_links none' "${rpm_top}/SPECS/tastegeo.spec"
  mapfile -t built_rpms < <(find "${rpm_top}/RPMS" -type f -name 'tastedev-geo-*.rpm' -print)
  if [[ "${#built_rpms[@]}" != 1 ]]; then
    echo "expected one TASTEGEO RPM; found ${#built_rpms[@]}" >&2
    exit 1
  fi
  mv -f -- "${built_rpms[0]}" "${output_dir}/${package_base}.rpm"
  echo "Linux RPM package: ${output_dir}/${package_base}.rpm"
fi

sha256sum "$package_path" "$deb_path"
if [[ "$build_appimage" == true ]]; then sha256sum "${output_dir}/${package_base}.AppImage"; fi
if [[ "$build_rpm" == true ]]; then sha256sum "${output_dir}/${package_base}.rpm"; fi
