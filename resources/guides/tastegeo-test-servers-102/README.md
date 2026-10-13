# 102 장비 시험 서버 — GeoServer(8090) · TASTEGEO

GeoServer 에서 TASTEGEO 로 옮기기 · 서버 비교 · 클러스터를 실제 서버끼리 확인하려고 102 장비(192.168.0.102)에 띄우는 시험용 서버다.
Docker 는 쓰지 않는다. 운영 GeoServer(211.57.201.11:8090)에는 아무것도 쓰지 않는다.

## 지금 상태 (2026-10-08 확인)

- TASTEGEO 0.1.16(`tastedev-geo` 패키지)이 서비스로 돌고 있다 — `127.0.0.1:8081`(서버) · `tastegeo-admin` 동작 중.
- 기본 `java` 는 25 지만 Java 21(`/usr/lib/jvm/java-21-openjdk-amd64`)도 깔려 있다. GeoServer 는 17 · 21 을 지원하므로 21 로 띄운다. `unzip` · `curl` 있음.
- 디스크 여유 130GB.

## 1. GeoServer 시험 서버 (포트 8090)

102 장비에서:

```bash
JAVA_HOME=/usr/lib/jvm/java-21-openjdk-amd64 bash setup-geoserver.sh 3.0.1
```

판 번호(위의 3.0.1)는 https://geoserver.org/download/ 의 안정판으로 바꿔도 된다. 스크립트는 `~/geoserver-test` 에 풀고 포트를 8090 으로 바꾼다.

```bash
~/geoserver-test/run.sh start
```

1~2분 뒤 `http://192.168.0.102:8090/geoserver` 가 열리면 웹 관리 화면에서 admin 비밀번호(기본 `geoserver`)를 바꾼다.
기본 샘플 데이터(topp · sf · tiger · nurc · ne)가 들어 있어 TASTEGEO 샘플과 그대로 비교할 수 있다.

끄기 · 상태 · 로그: `~/geoserver-test/run.sh stop|status|log`

## 2. TASTEGEO

이미 설치된 0.1.16 을 쓴다. 이번에 넣은 기능(클러스터 맞추기 · CSS/YSLD · ImageMosaic 차원 · WPS)은 다음 판 출시 뒤 패키지를 올려야 들어간다.

서버가 `127.0.0.1` 에서만 들으므로, Windows 의 관리 콘솔에서 연결할 때는 SSH 터널을 쓴다(설정을 바꾸지 않아도 됨):

```bash
ssh -N -L 18081:127.0.0.1:8081 192.168.0.102
```

관리 콘솔 연결 주소: TASTEGEO `http://127.0.0.1:18081`, GeoServer `http://192.168.0.102:8090/geoserver`.

## 3. 확인할 것

1. 이전 점검 — GeoServer 연결로 **점검** (읽기만).
2. 설정 옮기기 — GeoServer → TASTEGEO 로 샘플 워크스페이스 하나(예: `sf`).
3. 서버 비교 — 두 연결에서 같은 레이어의 설정 차이 · 피처 수 · 그린 지도.
4. (다음 판) 클러스터 — TASTEGEO 두 번째 노드를 같은 상태 파일로 띄워 맞추기 확인.
