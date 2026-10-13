#!/usr/bin/env bash
# 102 장비에 시험용 GeoServer 를 Docker 없이 띄운다 — 공식 바이너리 배포본(Jetty 내장)을 ~/geoserver-test 에 풀고 8090 에서 연다.
#   bash setup-geoserver.sh 3.0.1        # 내려받아 풀고 포트 · 관리자 비밀번호를 맞춘다(한 번)
#   ~/geoserver-test/run.sh start|stop|status|log
# 판 번호는 https://geoserver.org/download/ 의 안정판(Stable)으로 고른다. Java 17 또는 21 이 필요하다(JAVA_HOME 으로 지정).
set -euo pipefail

VERSION="${1:?GeoServer 판 번호를 주세요 (예: 3.0.1)}"
ROOT="$HOME/geoserver-test"
PORT=8090
ZIP="geoserver-${VERSION}-bin.zip"
URL="https://sourceforge.net/projects/geoserver/files/GeoServer/${VERSION}/${ZIP}/download"

JAVA="${JAVA_HOME:+$JAVA_HOME/bin/}java"
if ! "$JAVA" -version 2>&1 | grep -Eq 'version "(17|21)\.'; then
  echo "Java 17 또는 21 이 필요합니다. 예: sudo apt install openjdk-21-jre-headless 뒤"
  echo "  JAVA_HOME=/usr/lib/jvm/java-21-openjdk-amd64 bash $0 $VERSION"
  exit 1
fi

if [ -e "$ROOT/bin/startup.sh" ]; then
  echo "$ROOT 에 이미 GeoServer 가 있습니다. 다시 깔려면 먼저 ~/geoserver-test/run.sh stop 후 폴더를 옮기세요."
  exit 1
fi
mkdir -p "$ROOT"
cd "$ROOT"
echo "내려받는 중: $URL"
curl -fL --retry 3 -o "/tmp/$ZIP" "$URL"
unzip -q "/tmp/$ZIP" -d "$ROOT"
rm -f "/tmp/$ZIP"

# 포트 8090 (기본 8080) — 2.x 는 start.ini, 3.x(Jetty 12)는 start.d/*.ini 에 둘 수 있어 둘 다 본다.
if [ ! -e "$ROOT/bin/startup.sh" ]; then
  # 압축 안에 상위 폴더가 하나 더 있는 판
  inner="$(find "$ROOT" -maxdepth 2 -name startup.sh -path '*/bin/*' | head -1)"
  [ -n "$inner" ] || { echo "bin/startup.sh 를 찾지 못했습니다 — 압축 구성을 확인하세요."; exit 1; }
  mv "$(dirname "$(dirname "$inner")")"/* "$ROOT"/
fi
port_files="$(grep -l '^\s*#\?\s*jetty.http.port=' "$ROOT/start.ini" "$ROOT"/start.d/*.ini 2>/dev/null || true)"
if [ -n "$port_files" ]; then
  for file in $port_files; do
    sed -i -E "s/^\s*#?\s*jetty.http.port=.*/jetty.http.port=${PORT}/" "$file"
  done
else
  echo "jetty.http.port=${PORT}" >> "$ROOT/start.ini"
fi
echo "포트 설정: $(grep -h '^jetty.http.port=' "$ROOT/start.ini" "$ROOT"/start.d/*.ini 2>/dev/null | sort -u | tr '\n' ' ')"

# 실행 도우미 — 같은 JAVA_HOME 을 기억한다.
cat > "$ROOT/run.sh" <<RUN
#!/usr/bin/env bash
export JAVA_HOME="${JAVA_HOME:-}"
export GEOSERVER_HOME="$ROOT"
export GEOSERVER_DATA_DIR="$ROOT/data_dir"
case "\${1:-status}" in
  start)  nohup "\$GEOSERVER_HOME/bin/startup.sh" > "\$GEOSERVER_HOME/geoserver.log" 2>&1 & echo "시작했습니다. 1~2분 뒤 http://192.168.0.102:${PORT}/geoserver" ;;
  stop)   "\$GEOSERVER_HOME/bin/shutdown.sh" ;;
  status) ss -ltn | grep -q ":${PORT} " && echo "8090 에서 듣는 중" || echo "꺼져 있음" ;;
  log)    tail -n 80 "\$GEOSERVER_HOME/geoserver.log" ;;
  *)      echo "run.sh start|stop|status|log" ;;
esac
RUN
chmod +x "$ROOT/run.sh"

echo
echo "설치 끝: $ROOT (샘플 데이터 topp · sf · tiger · nurc · ne 포함)"
echo "다음: ~/geoserver-test/run.sh start"
echo "그 뒤 웹 관리 화면(Security > Users)에서 admin 비밀번호(기본 geoserver)를 바꾸세요."
