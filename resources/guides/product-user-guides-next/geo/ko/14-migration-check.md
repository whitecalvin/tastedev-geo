# 옮기기 전 점검

[GeoServer 에서 옮기기](/docs/geo/migrate-from-geoserver) 전에, 무엇이 그대로 오고 무엇을 손봐야 하는지 **연결 › 마이그레이션
점검**에서 미리 봅니다. 두 가지 방법이 있습니다.

## GeoServer 연결 점검

GeoServer 를 연결해 두었다면 그 서버를 고르고 **점검**을 누릅니다. REST 로 저장소 · 레이어 그룹 · 스타일 종류를 읽어(읽기만)
TASTEGEO 의 가져오기 규칙으로 가릅니다.

| 판정 | 뜻 | 예 |
|---|---|---|
| 그대로 | 손대지 않아도 옮겨집니다 | data_dir 안의 Shapefile · GeoPackage, GeoTIFF · ArcGrid(.asc) · WorldImage(PNG · TIFF + 월드 파일), SLD 스타일, NAMED · SINGLE 그룹 |
| 손봐야 | 옮겨지지만 할 일이 있습니다 | PostGIS(접속 정보를 `POSTGIS_URL` 로), data_dir 밖의 파일, ImageMosaic(파일 이름의 시간 · 높이는 읽음, 색인 DB 만 쓰면 확인), WMS 저장소, CSS · YSLD 스타일(SLD 로 바꿔 받음 — z-index · 렌더링 변환은 빠짐) |
| 안 옮겨짐 | 가져오지 않습니다 | Oracle · SQL Server 저장소, NetCDF 래스터 · JPEG WorldImage, CONTAINER 그룹 |

줄마다 **할 일**이 적혀 있습니다. 저장소가 많으면 몇십 초 걸리고, 스타일은 300개까지 자세히 봅니다.

## data_dir 점검

GeoServer data_dir 를 TASTEGEO 서버의 마이그레이션 폴더 아래에 복사해 두면, 서버가 **자기 가져오기를 실제로 돌려** 결과를
알려 줍니다. 가장 정확한 방법입니다.

- 폴더: Linux `/var/lib/tastegeo/migration/<이름>`, Windows `%ProgramData%\TASTEGEO\data\migration\<이름>`
  (서버 환경의 `TASTEGEO_MIGRATION_ROOT`)
- TASTEGEO 연결을 고르고 폴더를 골라 **분석**하면, 가져올 워크스페이스 · 저장소 · 레이어 · 스타일 수, 가져오기 문제
  (예: 「가져오지 않는 데이터 저장소 종류」)와 그 파일들, 읽지 않는 파일(보안 설정 · 확장 파일)을 보입니다.
- 보고에는 경로와 종류만 담기고 설정 값(비밀번호 등)은 담기지 않습니다. 원본은 바꾸지 않습니다.

점검이 끝나면 [옮기는 순서](/docs/geo/migrate-from-geoserver)대로 진행하고, 옮긴 뒤 [서버 비교](/docs/geo/operations)로
결과를 맞대 보세요.
