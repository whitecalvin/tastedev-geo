#!/usr/bin/env bash
set -Eeuo pipefail

if [[ "${EUID}" -ne 0 ]]; then
  echo 'root privileges are required' >&2
  exit 1
fi

systemctl disable --now tastegeo.service 2>/dev/null || true
rm -f /etc/systemd/system/tastegeo.service
systemctl daemon-reload
systemctl reset-failed tastegeo.service 2>/dev/null || true
rm -f /opt/tastegeo/bin/tastegeo-server
rmdir /opt/tastegeo/bin /opt/tastegeo 2>/dev/null || true
echo 'TasteGeo daemon removed. Configuration and runtime data were preserved.'
