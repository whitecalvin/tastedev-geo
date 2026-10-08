#!/usr/bin/env bash
# tar.gz 설치 제거 — 서비스와 프로그램을 지운다. 설정(/etc/tastegeo) · 데이터(/srv/tastegeo · /var/lib/tastegeo)는 남긴다.
set -Eeuo pipefail
if [[ "${EUID}" -ne 0 ]]; then
  echo 'root privileges are required: sudo ./uninstall-tastegeo.sh' >&2
  exit 1
fi
marker='# Managed by the TASTEGEO package.'
for unit in tastegeo-admin.service tastegeo-server.service tastegeo.service; do
  path="/etc/systemd/system/${unit}"
  if [[ -e "$path" ]] && grep -Fxq "$marker" "$path"; then
    systemctl disable --now "$unit" || true
    rm -f -- "$path"
  fi
done
systemctl daemon-reload || true
rule=/etc/polkit-1/rules.d/50-tastegeo-admin.rules
if [[ -e "$rule" ]] && grep -Fq 'Managed by the TASTEGEO package' "$rule"; then rm -f -- "$rule"; fi
rm -rf -- /opt/tastegeo/admin /usr/local/libexec/tastegeo /usr/local/share/tastegeo
rm -f -- /usr/local/bin/tastegeo-server
rmdir -- /opt/tastegeo 2>/dev/null || true
echo 'TASTEGEO removed. Settings in /etc/tastegeo and data in /srv/tastegeo and /var/lib/tastegeo are kept.'
