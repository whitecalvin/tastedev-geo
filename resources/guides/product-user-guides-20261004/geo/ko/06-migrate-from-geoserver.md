# GeoServer 에서 옮기기

TASTEGEO 는 GeoServer 데이터 디렉터리를 **그대로 읽어** 게시합니다. GeoServer 의 설정 파일을 바꾸지 않고 읽기만 하므로,
원래 GeoServer 를 그대로 둔 채 같은 데이터를 시험해 볼 수 있습니다. 가져오기는 **부분 지원**입니다.

## 옮기는 순서

1. GeoServer 데이터 디렉터리를 복사합니다(원본을 직접 가리키지 말고 복사본을 쓰세요).
   - Windows: `%ProgramData%\TASTEGEO\data\` 아래에
   - Linux: `/srv/tastegeo/data` 아래에(서비스 계정 `tastegeo` 가 읽을 수 있게)
2. 다른 곳에 두었다면 `native.json` 의 `data_dir` 를 그 폴더의 절대 경로로 바꿉니다.
3. PostGIS 저장소가 있으면 서버 환경에 `POSTGIS_URL` 을 넣습니다([저장소 연결](/docs/geo/data-stores)).
4. 서버 서비스를 다시 시작합니다.
5. 관리 화면에서 확인합니다.
   - **카탈로그** — 워크스페이스 · 저장소 · 레이어가 다 보이는지
   - **운영 › 지도 미리보기** — 레이어가 그려지는지
   - **서비스** — 각 서비스의 Capabilities 가 나오는지

이미 상태 파일이 있으면(전에 REST 로 바꾼 적이 있으면) 서버는 상태 파일을 먼저 씁니다. 새 데이터 디렉터리로 처음부터
시작하려면 상태 파일을 옮겨 두고 시작하세요([상태 저장과 복구](/docs/geo/state-and-recovery)).

## 가져오는 것과 아닌 것

| 항목 | 가져오기 |
|---|---|
| 워크스페이스 · 네임스페이스 | 됨 |
| PostGIS · GeoPackage · Shapefile 저장소와 피처 타입 | 됨(PostGIS 연결은 환경 변수 `POSTGIS_URL` 로 바뀜) |
| GeoTIFF · COG · ImageMosaic 커버리지 | 됨 |
| 레이어 · SLD 스타일 | 됨(부분 지원) |
| 레이어 그룹 | 일부 |
| 전역 WMS · WFS 서비스의 제목 · 설명 | 됨 |
| 가상 서비스(워크스페이스별 서비스), 연락처 정보 | 아직 아님 |
| 그 밖의 저장소 종류 · 확장 모듈 설정(`.properties` 등) | 게시 · 적용하지 않음("지원하지 않는 저장소") |
| GeoServer 보안 설정(`security/`) | 일부만 인식 — 로그인 방식은 TASTEGEO 의 인증으로 다시 정합니다([인증과 보안](/docs/geo/security)) |

## 원래 GeoServer 와 나란히 보기

관리 화면에 원래 GeoServer 를 연결로 더하면(종류 GeoServer, 주소 `http://<호스트>:8080/geoserver`, 인증 Basic) 왼쪽 연결
트리에서 두 서버의 워크스페이스 · 레이어를 나란히 펼쳐 비교할 수 있습니다([처음 켜기](/docs/geo/getting-started)의 연결 관리).

## 주소 바꾸기

TASTEGEO 의 서비스 주소 꼴은 GeoServer 와 같습니다(`/ows`, `/wms`, `/wfs`, `/gwc/service/wmts`, `/wcs`, `/rest`). 기존 클라이언트는
역방향 프록시에서 GeoServer 주소를 TASTEGEO 로 돌려 쓸 수 있습니다. 다만 인증 방식이 다르므로 클라이언트의 인증
(토큰 · Basic 계정)을 새로 맞춰야 합니다.

TASTEGEO 는 GeoServer 의 공식 배포판이 아닙니다.
