#!/bin/sh
# 바탕 화면 메뉴의 TASTEGEO 항목 — 이 PC 의 관리자 웹을 브라우저로 연다.
port="$(sed -n 's/^PORT=//p' /etc/tastegeo/admin.env 2>/dev/null | head -n 1)"
exec xdg-open "http://127.0.0.1:${port:-6740}/"
