#!/usr/bin/env bash
set -Eeuo pipefail

if [[ "${EUID}" -ne 0 ]]; then
  echo 'root privileges are required' >&2
  exit 1
fi

package_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if [[ -n "${TASTEGEO_BINARY_SOURCE:-}" ]]; then
  binary_source="$TASTEGEO_BINARY_SOURCE"
elif [[ -x "$package_root/bin/tastegeo-server" ]]; then
  binary_source="$package_root/bin/tastegeo-server"
elif [[ -n "${APPDIR:-}" && -x "$APPDIR/usr/bin/tastegeo-server" ]]; then
  binary_source="$APPDIR/usr/bin/tastegeo-server"
else
  binary_source='/usr/bin/tastegeo-server'
fi
config_source="${1:-}"
test -s "$binary_source"
if [[ -n "$config_source" ]]; then test -s "$config_source"; fi

getent group tastegeo >/dev/null || groupadd --system tastegeo
id tastegeo >/dev/null 2>&1 || useradd --system --gid tastegeo --home-dir /var/lib/tastegeo --shell /usr/sbin/nologin tastegeo
install -d -o root -g root -m 0755 /opt/tastegeo/bin /etc/tastegeo
install -d -o tastegeo -g tastegeo -m 0750 /var/lib/tastegeo /var/cache/tastegeo /var/log/tastegeo
[[ -e /srv/tastegeo/data ]] || install -d -o tastegeo -g tastegeo -m 0750 /srv/tastegeo/data
install -o root -g root -m 0755 "$binary_source" /opt/tastegeo/bin/tastegeo-server
if [[ ! -e /etc/tastegeo/native.json ]]; then
  if [[ -n "$config_source" ]]; then
    install -o root -g tastegeo -m 0640 "$config_source" /etc/tastegeo/native.json
  else
    cat > /etc/tastegeo/native.json <<'JSON'
{
  "schema_version": 1,
  "data_dir": "/srv/tastegeo/data",
  "tile_cache_dir": "/var/cache/tastegeo",
  "state_path": "/var/lib/tastegeo/runtime-state.json",
  "listen_address": "127.0.0.1:8081",
  "online_resource": "http://127.0.0.1:8081/ows",
  "watch_data_dir": false
}
JSON
    chown root:tastegeo /etc/tastegeo/native.json
    chmod 0640 /etc/tastegeo/native.json
  fi
fi
install -o root -g root -m 0644 "$package_root/packaging/tastegeo.service" /etc/systemd/system/tastegeo-server.service
if [[ -f /etc/systemd/system/tastegeo.service ]]; then
  grep -Fxq 'ExecStart=/opt/tastegeo/bin/tastegeo-server' /etc/systemd/system/tastegeo.service || { echo 'Legacy service ownership mismatch' >&2; exit 1; }
  systemctl disable --now tastegeo.service
  rm -f -- /etc/systemd/system/tastegeo.service
fi
systemctl daemon-reload
systemctl enable tastegeo-server.service
echo 'TASTEGEO daemon registered. Validate /etc/tastegeo/native.json, then run: systemctl start tastegeo-server'
