#!/bin/sh
# DEB postinst 가 부른다: 유닛을 다시 읽고 서버 · 관리자 웹을 켠다. 업그레이드면 새 파일로 다시 띄운다.
# 소유권·종료·포트·실행 확인이 실패하면 성공으로 숨기지 않고 중단한다.
set -eu
if ! command -v systemctl >/dev/null 2>&1 || [ ! -d /run/systemd/system ]; then
  echo 'systemd is not running; start tastegeo-server.service and tastegeo-admin.service manually.' >&2
  exit 0
fi
# 서비스 이름 규칙(taste<제품>-<역할>): 예전 서버 유닛 tastegeo.service 는 tastegeo-server.service 가 이어받는다.
# 업그레이드면 옛 유닛 파일은 이미 빠졌지만 돌던 서비스는 남아 있으니 멈추고 꺼 둔다(같은 포트를 쓴다).
node=/usr/lib/tastegeo/node/bin/node
if [ ! -x "$node" ]; then node=$(command -v node) || exit 1; fi
command -v flock >/dev/null 2>&1 || { echo 'TASTEGEO SERVICE_LOCK_UNAVAILABLE' >&2; exit 1; }
helper=$(dirname "$0")/transition-services.mjs
# Concurrent transitions fail safely; interruption releases the kernel-managed lock.
exec flock -n /run/lock/tastegeo-service-transition.lock "$node" "$helper"
