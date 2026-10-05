#!/bin/sh
# DEB postinst 가 부른다: 유닛을 다시 읽고 서버 · 관리자 웹을 켠다. 업그레이드면 새 파일로 다시 띄운다.
# 서버가 설정 · 데이터 문제로 못 떠도 패키지 설치는 끝낸다(journalctl -u tastegeo-server 로 본다).
set -eu
if ! command -v systemctl >/dev/null 2>&1 || [ ! -d /run/systemd/system ]; then
  echo 'systemd is not running; start tastegeo-server.service and tastegeo-admin.service manually.' >&2
  exit 0
fi
# 서비스 이름 규칙(taste<제품>-<역할>): 예전 서버 유닛 tastegeo.service 는 tastegeo-server.service 가 이어받는다.
# 업그레이드면 옛 유닛 파일은 이미 빠졌지만 돌던 서비스는 남아 있으니 멈추고 꺼 둔다(같은 포트를 쓴다).
systemctl disable --now tastegeo.service >/dev/null 2>&1 || true
systemctl daemon-reload
systemctl enable tastegeo-server.service tastegeo-admin.service >/dev/null
for unit in tastegeo-server.service tastegeo-admin.service; do
  if ! systemctl restart "$unit"; then
    echo "${unit} did not start; see: journalctl -u ${unit%.service}" >&2
  fi
done
port="$(sed -n 's/^PORT=//p' /etc/tastegeo/admin.env 2>/dev/null | head -n 1)"
echo "TASTEGEO Admin: http://127.0.0.1:${port:-6740}  (user admin, first password: sudo cat /var/lib/tastegeo/setup/initial-admin-password)"
