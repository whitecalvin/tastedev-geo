#!/usr/bin/env bash
set -Eeuo pipefail

if [[ "${EUID}" -ne 0 ]]; then
  echo 'root privileges are required' >&2
  exit 1
fi

for unit in tastegeo-server.service tastegeo.service; do
  if [[ -f "/etc/systemd/system/$unit" ]]; then
    grep -Fxq 'ExecStart=/opt/tastegeo/bin/tastegeo-server' "/etc/systemd/system/$unit" || { echo 'Service ownership mismatch' >&2; exit 1; }
    systemctl disable --now "$unit" 2>/dev/null || true
    rm -f -- "/etc/systemd/system/$unit"
  fi
done
systemctl daemon-reload
systemctl reset-failed tastegeo-server.service tastegeo.service 2>/dev/null || true
rm -f /opt/tastegeo/bin/tastegeo-server
rmdir /opt/tastegeo/bin /opt/tastegeo 2>/dev/null || true
echo 'TasteGeo daemon removed. Configuration and runtime data were preserved.'
