#!/usr/bin/env bash
# tar.gz 설치 — 압축을 푼 폴더에서 root 로 실행한다: sudo ./install-tastegeo.sh
# Uses packaged Node.js 24.22.2 without changing system Node. Settings/data follow DEB paths.
#   /usr/local/bin/tastegeo-server · /opt/tastegeo/admin · /usr/local/libexec/tastegeo/*
#   /etc/systemd/system/tastegeo-server.service · tastegeo-admin.service(이 패키지가 만든 유닛만 덮어쓴다)
set -Eeuo pipefail

if [[ "${EUID}" -ne 0 ]]; then
  echo 'root privileges are required: sudo ./install-tastegeo.sh' >&2
  exit 1
fi
package_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
node_source="${package_root}/node/bin/node"
if [[ ! -x "$node_source" ]] || [[ "$("$node_source" --version)" != v24.22.2 ]]; then
  echo 'The package must include Node.js 24.22.2 in node/bin/node; existing services were not changed.' >&2
  exit 1
fi
node_binary=/usr/lib/tastegeo/node/bin/node
for required in node/LICENSE node/VERSION bin/tastegeo-server admin/server.js hash-admin-password.mjs init-tastegeo-config.sh \
  apply-package-services.sh tastegeo-server.service.in tastegeo-admin.service.in; do
  if [[ ! -f "${package_root}/${required}" ]]; then
    echo "package file is missing: ${required}" >&2
    exit 1
  fi
done

marker='# Managed by the TASTEGEO package.'
for unit in tastegeo-server.service tastegeo-admin.service tastegeo.service; do
  if [[ -e "/etc/systemd/system/${unit}" ]] && ! grep -Fxq "$marker" "/etc/systemd/system/${unit}"; then
    echo "/etc/systemd/system/${unit} was not created by TASTEGEO; move it away first." >&2
    exit 1
  fi
done

install -d -m 0755 /usr/local/bin /usr/local/libexec/tastegeo /opt/tastegeo
install -d -m 0755 /usr/lib/tastegeo/node/bin
install -m 0755 "$node_source" "$node_binary"
install -m 0644 "${package_root}/node/LICENSE" /usr/lib/tastegeo/node/LICENSE
install -m 0644 "${package_root}/node/VERSION" /usr/lib/tastegeo/node/VERSION
install -m 0755 "${package_root}/bin/tastegeo-server" /usr/local/bin/tastegeo-server
install -m 0755 "${package_root}/init-tastegeo-config.sh" /usr/local/libexec/tastegeo/init-config
install -m 0755 "${package_root}/apply-package-services.sh" /usr/local/libexec/tastegeo/apply-package-services
install -m 0644 "${package_root}/hash-admin-password.mjs" /usr/local/libexec/tastegeo/hash-admin-password.mjs
# 관리자 웹은 새 폴더에 풀어 두고 한 번에 바꾼다.
rm -rf -- /opt/tastegeo/admin.new
cp -a -- "${package_root}/admin" /opt/tastegeo/admin.new
find /opt/tastegeo/admin.new -type d -exec chmod 0755 {} +
find /opt/tastegeo/admin.new -type f -exec chmod 0644 {} +
rm -rf -- /opt/tastegeo/admin.old
if [[ -d /opt/tastegeo/admin ]]; then mv -- /opt/tastegeo/admin /opt/tastegeo/admin.old; fi
mv -- /opt/tastegeo/admin.new /opt/tastegeo/admin
rm -rf -- /opt/tastegeo/admin.old

# 샘플 데이터는 고정된 곳에 둔다 — 풀어 놓은 이 폴더는 나중에 지워질 수 있다.
if [[ -d "${package_root}/sample-data" ]]; then
  rm -rf -- /usr/local/share/tastegeo/sample-data.new
  install -d -m 0755 /usr/local/share/tastegeo
  cp -R -- "${package_root}/sample-data" /usr/local/share/tastegeo/sample-data.new
  find /usr/local/share/tastegeo/sample-data.new -type d -exec chmod 0755 {} +
  find /usr/local/share/tastegeo/sample-data.new -type f -exec chmod 0644 {} +
  rm -rf -- /usr/local/share/tastegeo/sample-data
  mv -- /usr/local/share/tastegeo/sample-data.new /usr/local/share/tastegeo/sample-data
fi
/usr/local/libexec/tastegeo/init-config "$node_binary" /usr/local/libexec/tastegeo/hash-admin-password.mjs \
  /usr/local/share/tastegeo/sample-data

# 예전 이름 유닛(tastegeo.service, 이 패키지가 만든 것)은 멈추고 지운다 — tastegeo-server.service 가 이어받는다.
if [[ -e /etc/systemd/system/tastegeo.service ]]; then
  systemctl disable --now tastegeo.service >/dev/null 2>&1 || true
  rm -f -- /etc/systemd/system/tastegeo.service
fi
sed 's|@TASTEGEO_BINARY@|/usr/local/bin/tastegeo-server|g' "${package_root}/tastegeo-server.service.in" \
  >/etc/systemd/system/tastegeo-server.service
sed -e "s|@NODE_BINARY@|${node_binary}|g" -e 's|@ADMIN_SERVER@|/opt/tastegeo/admin/server.js|g' \
  -e 's|@ADMIN_ROOT@|/opt/tastegeo/admin|g' "${package_root}/tastegeo-admin.service.in" \
  >/etc/systemd/system/tastegeo-admin.service
chmod 0644 /etc/systemd/system/tastegeo-server.service /etc/systemd/system/tastegeo-admin.service

/usr/local/libexec/tastegeo/apply-package-services
