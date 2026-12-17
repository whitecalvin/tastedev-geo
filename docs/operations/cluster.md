# 클러스터 운영

TASTEGEO 서버 여러 개를 부하 분산기 뒤에서 한 서비스로 운영하는 방법이다.

- **수직**: 한 장비에서 서버 프로세스를 여러 개 실행한다.
- **수평**: 여러 장비에서 서버를 실행하고 공유 저장소를 함께 쓴다.

두 방식의 설정은 같다. 두 방식을 함께 써도 된다. 부하 분산기는 TASTEGEO에 들어 있지 않으므로 nginx 등을 쓴다.

## 함께 쓰는 것과 나누는 것

| 항목 | 방식 |
|---|---|
| `data_dir` | 모든 서버가 같은 폴더를 쓴다. REST로 올린 파일과 요청 제한 규칙(`controlflow.properties`)도 여기에 저장된다. |
| `state_path` | 모든 서버가 같은 파일을 쓴다. 옆에 생기는 `.lock`, `.bak`, `.nodes`, `.tiles`, `.wps`도 함께 쓴다. |
| PostGIS | 모든 서버가 같은 데이터베이스에 연결한다. |
| `tile_cache_dir` | **서버마다 다른 폴더**를 쓴다. 한 폴더를 함께 쓰면 안 된다. |
| `listen_address` | 한 장비에서 여러 개를 실행하면 포트를 나눈다. |
| `online_resource` | 모든 서버에 부하 분산기의 공개 주소를 넣는다. |
| bearer 토큰 | 모든 서버에 같은 값을 넣는다. |

공유 저장소는 파일 잠금과 원자적인 이름 바꾸기를 지원해야 한다. 서버의 시계는 서로 맞춘다(NTP). 모든 서버는 같은 버전을 실행한다.

## 서버 환경 변수

```text
TASTEGEO_CLUSTER_SYNC_SECONDS=5                공유 상태를 확인하는 간격(1~3600초). 0이거나 없으면 클러스터를 쓰지 않는다.
TASTEGEO_NODE_NAME=geo-a-1                     콘솔에 표시할 이름. 서버마다 달라야 한다. 기본값은 「장비 이름-포트」.
TASTEGEO_TRUSTED_PROXIES=10.0.0.5,10.1.0.0/16  부하 분산기의 주소. 이 주소에서 온 요청만 X-Forwarded-For · Forwarded 를 믿는다.
TASTEGEO_SHUTDOWN_DELAY_SECONDS=5              종료할 때 새 요청을 계속 받으며 기다리는 시간(0~60초). 클러스터의 기본값은 5초.
GEOSERVER_RS_LOCK_SCHEMA, GEOSERVER_RS_LOCK_PREFIX   WFS 잠금을 PostGIS에 저장한다. 여러 서버에서 LockFeature를 쓰려면 필요하다.
```

`TASTEGEO_TRUSTED_PROXIES`를 정하지 않으면 모든 사용자가 부하 분산기의 주소 하나로 보여, 주소별 요청 제한을 함께 쓰게 된다. 사용자가 서버에 직접 접속할 수 있는 네트워크는 넣지 않는다.

## 부하 분산기

서버가 요청을 받을 수 있는지는 `/health/ready`로 확인한다(준비됨 200, 아님 503). 로그인 세션을 서버에 저장하지 않으므로 같은 사용자를 한 서버에 고정할 필요가 없다.

```nginx
upstream tastegeo {
    least_conn;
    server 10.0.0.11:8081 max_fails=1 fail_timeout=5s;
    server 10.0.0.11:8082 max_fails=1 fail_timeout=5s;
    server 10.0.0.12:8081 max_fails=1 fail_timeout=5s;
}
server {
    listen 443 ssl;
    server_name maps.example.com;
    # ssl_certificate …; ssl_certificate_key …;
    client_max_body_size 4g;
    location / {
        proxy_pass http://tastegeo;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_read_timeout 300s;
        # 준비되지 않은 서버(503)와 끊긴 연결은 다음 서버로 보낸다. 편집(POST)은 다시 보내지 않는다.
        proxy_next_upstream error timeout http_503;
    }
}
```

오픈 소스 nginx는 `/health/ready`를 주기적으로 확인하지 않는다. 종료 전 대기 시간 동안에도 서버는 요청을 정상 처리하므로 실패하지 않지만, 그 뒤에는 연결이 거절된 요청을 다른 서버로 보내는 위 설정에 의존한다. 주기적 확인이 필요하면 HAProxy(`option httpchk GET /health/ready`)나 클라우드 부하 분산기의 상태 확인을 쓴다.

관리자 웹은 부하 분산기 주소에 연결해도 된다. 관리 요청은 처리하기 전에 다른 서버가 저장한 최신 설정을 먼저 적용한다.

## 무중단 재시작 · 업그레이드

1. 서버 하나를 정상 종료한다(`systemctl stop`, Windows 서비스 중지).
2. 서버는 즉시 `/health/ready`를 503으로 바꾸고, 대기 시간 동안 요청을 계속 받은 뒤 처리 중인 요청을 마치고 끝난다. 처리 중인 요청은 최대 35초 기다린다.
3. 서버를 다시 시작하고 콘솔(시스템 › 운영)에서 「준비됨」을 확인한 뒤 다음 서버로 넘어간다.

버전이 다른 서버가 섞이면 콘솔이 경고한다. 섞인 동안에는 설정을 바꾸지 않는다.

실행 중인 WPS 비동기 작업은 서버가 끝나면 실패로 표시된다. 다른 서버가 이어서 실행하지 않는다.

## Linux: 한 장비에서 여러 개 실행

설치된 서비스 파일로 서버 번호를 받는 서비스를 만든다.

```bash
unit=$(systemctl show -P FragmentPath tastegeo-server.service)
sed -e 's|/etc/tastegeo/native.json|/etc/tastegeo/native-%i.json|' \
    -e 's|/etc/tastegeo/server.env|/etc/tastegeo/server-%i.env|' \
    -e 's|^ReadWritePaths=.*|& /mnt/shared/tastegeo|' \
    "$unit" | sudo tee /etc/systemd/system/tastegeo-server@.service
```

- `/etc/tastegeo/native-1.json`, `native-2.json`에 서로 다른 `listen_address`와 `tile_cache_dir`(예: `/var/cache/tastegeo/1`)를 넣는다.
- `server-1.env`, `server-2.env`는 `server.env`를 복사해 위 환경 변수를 추가한다.
- 설정 파일은 `root:tastegeo` 소유, 권한 0640으로 둔다.
- 타일 캐시 폴더와 공유 폴더는 `tastegeo` 계정이 쓸 수 있어야 한다.
- `sudo systemctl disable --now tastegeo-server`로 기존 서비스를 끄고 `sudo systemctl enable --now tastegeo-server@1 tastegeo-server@2`로 시작한다.
- 패키지 업그레이드는 `tastegeo-server.service`만 다시 시작한다. 업그레이드 뒤에는 위의 순서로 직접 하나씩 다시 시작한다.

공유 폴더를 쓰지 않던 서비스 하나를 클러스터에 넣을 때도 `ReadWritePaths`에 공유 폴더를 추가해야 한다(`systemctl edit tastegeo-server`).

## Windows

Windows 서비스는 `NT AUTHORITY\LocalService` 계정으로 실행된다. 이 계정은 네트워크 공유(`\\서버\공유`)에 익명으로 접속하므로 대부분의 공유에서 거절된다. 네트워크 공유를 쓰려면 서버 서비스의 계정을 공유 폴더와 `%ProgramData%\tastegeo`에 쓰기 권한이 있는 도메인 계정(또는 그룹 관리 서비스 계정)으로 바꾼다. 매핑한 드라이브 문자는 서비스에서 보이지 않으므로 UNC 경로를 쓴다.

한 장비에서 로컬 폴더를 함께 쓰는 수직 구성에는 계정 변경이 필요 없다. 설치 프로그램은 서버 서비스 하나만 등록하므로, 추가 서버는 별도 설정 파일을 지정해 직접 서비스로 등록한다.

## 전달 방식과 시간

| 변경 | 다른 서버에 적용되는 때 |
|---|---|
| 카탈로그 · 스타일 · 서비스 설정 · 접근 규칙 · 사용자 · 담당자 · WFS 저장 쿼리 | 확인 간격 안. 관리 요청(`/rest`, `/admin`, `/gwc/rest`)은 처리하기 전에 즉시 적용 |
| 요청 제한 규칙 | 5초 안 |
| 로그인 실패 횟수와 잠금 | 실패를 기록한 서버는 즉시, 다른 서버는 확인 간격 안 |
| WFS 편집 자료 | 즉시(PostGIS) |
| WFS 편집 · 타일 비우기 뒤의 타일 | 편집한 서버는 즉시, 다른 서버는 확인 간격 안 |
| WPS 비동기 작업의 시작과 완료 | 즉시. 진행률과 삭제는 확인 간격 안 |

두 서버가 동시에 설정을 바꾸면 늦은 쪽은 409로 거절된다. 저장된 변경을 덮어쓰지 않으므로 다시 시도하면 된다. 변경이 몰리거나 공유 저장소가 느려 저장할 차례를 얻지 못하면 503으로 거절되며, 이때도 저장되지 않았으므로 다시 시도한다.

## 제한

- 파일 저장소(GeoPackage · Shapefile)는 클러스터에서 읽기 전용이다. 편집하는 레이어는 PostGIS에 둔다.
- WFS 피처 버전 기록(`GEOSERVER_RS_FEATURE_HISTORY_PATH`)은 함께 쓸 수 없다. 함께 설정하면 서버가 시작하지 않는다.
- 요청 제한은 서버마다 따로 센다. 서버가 3개이면 전체 한도는 최대 3배가 된다.
- 로그인 실패(Basic 인증)는 모든 서버가 함께 센다. 실패 횟수와 잠금은 상태 파일 옆의 `<상태 파일>.logins` 에 기록한다. 잠긴 사용자는 다른 서버에서 다음 확인 때까지 로그인할 수 있으므로, 그 사이 서버마다 한 번 더 시도될 수 있다. 공유 저장소에 쓸 수 없으면 그 서버만 따로 세어 잠근다.
- 로그 보기와 통계는 요청을 받은 서버의 것만 보인다.
- 타일 미리 만들기는 요청받은 서버의 캐시에만 만든다.
- 데이터베이스가 응답하지 않는 동안 설정을 적용한 서버에서는 그 저장소의 레이어가 빠진다. 데이터베이스가 돌아오면 각 서버가 1분 안에 스스로 다시 연다.
- 공유 저장소가 응답하지 않으면 각 서버는 마지막 설정으로 조회를 계속 처리하고, 설정 변경은 실패한다.
