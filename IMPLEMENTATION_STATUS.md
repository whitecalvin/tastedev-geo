<!-- BEGIN POSTGIS LAYER COMPARISON FIXES 20261226 -->
> 2026-12-26: 103 의 DB 레이어를 GeoServer 와 비교하면서 찾은 다섯 가지 원인을 고쳤다.
> 저장소: 읽을 수 없는 테이블 하나 때문에 PostGIS 저장소 전체(256개 중 224개 레이어)가 빠졌다. 이제 그 테이블만 제외하고, 같은 접속을 쓰는 다른 저장소와의 공유 트랜잭션도 유지한다. 이름이나 형식을 지원하지 않는 컬럼(괄호가 든 이름, raster, jsonb 등)은 SQL 뷰처럼 그 컬럼만 제외한다. 제외한 레이어는 설정에 남고 이름을 시작 로그에 경고로 남긴다. 문제 코드는 `postgis-table-unreadable` 이다. 접속 장애는 전처럼 저장소 단위로 처리한다.
> 스타일: 규칙 · 심벌라이저의 `Description` 을 받고, 알지 못하는 `CssParameter` · `SvgParameter` 는 GeoServer 처럼 무시한다.
> WFS: 요약에 줄바꿈 · 탭이 있으면 모든 WFS 요청이 400 이던 것을 고쳤다. 같은 저장소의 기능 집합을 레이어마다 다시 계산하던 것을 저장소마다 한 번으로 줄였다.
> 도형: WKB 의 M 값을 읽고 버린다. 도형 하나의 한도를 좌표 500만 개 · 128 MiB 로 올렸다(전에는 100만 개 · 8 MiB). 입력보다 큰 개수를 적은 WKB 는 메모리를 잡기 전에 거절한다.
> 확인: 격리한 PostgreSQL 18 · PostGIS 에서 부분 저장소, 공유 저장소, 399만 7천 점 다각형의 지도(Debug 에서 약 1초), POINT ZM 지도, 199개 레이어의 WFS 한 건 조회(40ms)를 시험했다. 전체 clippy 와 전체 Debug 시험 1,519개가 통과했다.
> 한계: 103 의 실제 테이블로는 새 판을 설치한 뒤에 다시 비교해야 한다. 기본 키가 없는 테이블(kier 의 3개)은 여전히 제공하지 않는다. 제외한 테이블을 고친 뒤에는 설정을 바꾸거나 서버를 다시 시작해야 나타난다. 실행 중 설정 변경으로 제외된 레이어는 로그에 남기지 않는다.
<!-- END POSTGIS LAYER COMPARISON FIXES 20261226 -->

<!-- BEGIN IMAGE GRANULES AND META 20261226 -->
> 2026-12-26: 103 이식에서 빠졌던 예제 `nurc:mosaic` · `nurc:Img_Sample` 의 원인을 찾아 고쳤다(아래 이식 기록의 미조사 항목).
> 원인: 모자이크는 조각을 TIFF 만 세어 PNG 조각 25개를 0개로 보고 저장소를 버렸다. `usa.jpeg` 는 월드 파일 대신 `usa.meta` 에 경계 좌표가 있어 열지 못했다.
> 수정: TIFF 가 하나도 없는 모자이크 폴더는 PNG · JPEG 와 월드 파일을 조각으로 쓴다(TIFF 옆의 PNG 는 전처럼 무시). 월드 파일이 없으면 `.meta` 의 Origin · Corner 좌표를 읽는다. 자료 폴더 가져오기 · 타일 캐시 판 번호 · zip 올리기 · 콘솔 전환 복사에도 같은 규칙을 적용했다.
> 확인: 103 의 실제 예제 파일을 새 코드로 열어 크기(250x250, 983x598)와 경계가 GeoServer 설정과 같음을 확인했다. 가져오기부터 WMS 지도까지의 시험을 추가했고, 전체 clippy, 서버 · 저장소 · 카탈로그 시험, 콘솔 형식 검사 · 린트 · 단위 시험이 통과했다.
> 한계: PNG · JPEG 조각은 메모리에 풀어 두며 모자이크 하나에 합쳐 512 MiB 까지다. TIFF 와 PNG 가 섞인 모자이크는 TIFF 만 쓴다. GeoServer 그림과의 화소 비교는 새 판을 설치한 뒤에 할 수 있다.
<!-- END IMAGE GRANULES AND META 20261226 -->

<!-- BEGIN GEOSERVER 103 MIGRATION AND OGC API 20261226 -->
> 2026-12-26: 운영 GeoServer(2.27.1, 레이어 363개)의 설정과 파일을 TASTEGEO 서비스로 복사하면서 드러난 결함을 고치고, OGC API Features 를 보강했다.
> 래스터 스타일: 색상표의 `quantity` 가 음수(-9999, -3.40282e+38)이면 스타일 전체를 거절해 지도가 오류로 끝났다. 유한한 수면 모두 받는다. 색상표 없는 실수형 래스터는 보이는 범위의 최소 · 최대값으로 명암을 편다(전에는 0~1 로 보아 모두 흰색). 값이 하나뿐이거나 결측값만 있는 범위도 오류 없이 그린다.
> 가져오기: GeoKey 가 좌표계를 특정하지 못하는 GeoTIFF 는 단위 종류(도 · 미터)가 같을 때만 `coverage.xml` 의 선언 좌표계를 쓴다. `<type>` 과 `dbtype` 이 없는 저장소는 url 이 자료 폴더 안의 Shapefile · 폴더이면 Shapefile 로 읽는다.
> OGC API Features: crs · bbox-crs · filter-crs, datetime, sortby, queryables, API 정의 문서(`/ogc/features/v1/api`), `Content-Crs` 머리글. 편집은 포함하지 않는다.
> 확인: 운영 래스터 8개의 지도 그림을 개발판과 GeoServer 로 비교해 6개는 채널 차이 최대 1, 회색조 2개는 다른 화소 0.01%. 전체 clippy, 서버 시험 380개, 나머지 크레이트 시험 1,133개 통과. 비교 스크립트는 `resources/verification/geoserver-103-20261226`.
> 한계: 설치된 0.3.8 에는 위 래스터 수정이 없어 래스터 68개가 오류, 12개가 흰색이다. PostGIS 레이어는 DB 비밀번호를 넣기 전이라 비교하지 못했다. 예제 `nurc:mosaic` · `nurc:Img_Sample` 은 목록에 나오지 않으며 원인을 조사하지 않았다. OGC API 의 datetime 은 실제 날짜 자료로, 좌표축 순서는 QGIS 로 확인하지 않았다.
<!-- END GEOSERVER 103 MIGRATION AND OGC API 20261226 -->

<!-- BEGIN EXTERNAL SERVICE OUTAGE 20261224 -->
> 2026-12-24: 외부 WMS · WFS 저장소가 끊기거나 응답하지 않는 동안의 응답과 복구를 DB 장애와 같은 방식으로 고쳤다.
> 응답: 연결 실패 · 시간 초과 · 차단 중 · 상태 429/502/503/504 를 `StoreError::Unavailable` 로 구분해 WMS · WFS · WMTS · WCS · OGC API 가 HTTP 503 으로 답한다. 상태 500 이나 해석할 수 없는 응답은 기존 오류를 유지한다. WCS 도 이제 저장소 장애를 503 으로 답한다.
> 대기: 응답 시작 제한을 20초로 두었다. 전에는 외부 요청 제한과 서버 요청 제한이 모두 30초라, 응답 없는 서버에 보낸 요청이 먼저 취소되어 차단기가 실패를 세지 못했다. 시간 초과는 다시 시도하지 않고, 연속 실패 5번이면 10초(전에는 30초) 동안 바로 503 으로 답하며, 그 뒤에는 요청 하나로만 복구를 확인한다.
> 설정 변경: 외부 저장소를 차례가 아니라 동시에 조회한다. 정의가 그대로이거나 이미 끊겨 있던 저장소는 30초가 아니라 5초만 기다리고, 답이 없으면 열려 있던 것을 계속 써서 레이어가 목록에 남는다. URL 검사 규칙이 바뀌었으면 계속 쓰지 않는다. 답이 없는 저장소는 10~60초 간격으로 다시 연다. 문제 코드는 `external-service-unavailable` 이다.
> 확인: 서버 조립 경로 시험(없는 호스트로 장애를 만들고 WMS 지도 · 혼합 지도 · 속성 조회 · WCS · WMTS 의 503, 목록 유지, URL 검사 변경, 외부 서버 없이 시작), 실제 HTTP 클라이언트의 시간 초과 시험, 차단기 시험. 전체 clippy, 서버 라이브러리 시험 360개, 나머지 크레이트 시험 1,131개 통과.
> 한계: 외부 서버를 실제로 끄고 켜는 시험은 하지 않았다(외부 주소 규칙이 사설 주소를 막아 한 PC 에서 할 수 없음). 외부 서버 없이 처음 시작하면 답할 때까지 그 레이어를 목록에 싣지 못한다. 원격 COG 와 파일 저장소는 대상이 아니다. 응답을 보내다가 멈춘 서버는 전체 제한 30초까지 기다릴 수 있다.
<!-- END EXTERNAL SERVICE OUTAGE 20261224 -->

<!-- BEGIN DB OUTAGE 20261224 -->
> 2026-12-24: DB 가 끊긴 동안의 응답과 복구를 고쳤다.
> 응답: 연결 실패 · 연결 종료 · 서버 종료 · 접속 수 초과를 `StoreError::Unavailable` 로 구분하고 WMS · WFS(모든 버전) · WMTS · OGC API 가 HTTP 503 과 `Retry-After: 5` 로 답한다. 지도와 타일을 읽는 도중 끊기면 일부만 그린 결과를 캐시에 남기지 않는다. WFS 편집은 저장 확정 전에 끊긴 때만 503 이고, 확정 중에 끊기면 저장 여부를 알 수 없으므로 기존 오류를 유지한다(다시 보내면 중복될 수 있음).
> 유지: 장애 중 설정을 바꿔 서버 구성을 다시 만들어도, 정의가 같은 PostGIS 저장소는 열려 있던 것을 계속 써서 레이어가 목록에 남는다. 저장소 정의나 테이블이 바뀌었으면 쓰지 않는다.
> 첫 시작: DB 없이 시작해도 원래 설정(`OwsBootstrap::configured`)을 보관해, 상태 파일이 없어도 10~60초 간격의 재연결이 레이어를 되돌린다. 그 전에는 해당 레이어 요청에 503 으로 답하되, 권한이 없는 사용자에게는 레이어가 있다는 사실을 알리지 않는다. 편집 잠금 DB 가 꺼져 있어도 서버가 시작한다.
> 확인: `resources/verification/db-outage-20261224`(TLS PostGIS, 한 장비의 노드 2개). DB 중지 중 응답 · 목록 · 설정 변경 전달, 복구 2.9초 이내, DB 없는 첫 시작 뒤 복귀 1.8초와 8.5초, 부하 중 DB 재시작 4회(요청 1,672건)에서 정상과 503 뿐이고 추가 152건의 응답과 저장이 일치했다. 전체 clippy, 서버 시험 358개, 나머지 크레이트 시험 1,128개 통과.
> 한계: DB 없이 처음 시작한 서버는 DB 가 켜질 때까지 레이어를 목록에 싣지 못한다. 외부 WFS · WMS 저장소와 파일 저장소는 대상이 아니다. 이미 보내기 시작한 WFS 응답은 상태 코드를 바꿀 수 없다. 장애 중 잠금 연장은 「만료」로 답할 수 있다.
<!-- END DB OUTAGE 20261224 -->

<!-- BEGIN REQUEST COMPAT 20261223 -->
> 2026-12-23: CQL 문법과 WMS · WFS 확장 인자를 GeoServer 와 같은 PostGIS 자료로 대조해 빠진 것을 구현했다.
> CQL: 함수 · 사칙 연산 · 날짜 조건 · 도형 함수를 받고 PostGIS 는 SQL 로, 나머지 저장소는 메모리에서 평가한다. 빈 값은 GeoServer 처럼 참 · 거짓 두 값으로 다뤄 NOT 조건에 빈 값의 피처가 나온다. WFS 1.1 이상은 EPSG:4326 CQL 도형을 위도 · 경도로 읽는다.
> WMS: ANGLE · CLIP · SORTBY · FEATUREID · MAXFEATURES · STARTINDEX · SLD_BODY · dpi, 형식 PNG8 · GIF · TIFF · GeoTIFF · JPEG-PNG · PDF · KMZ. WFS: FORMAT_OPTIONS 와 형식 이름. 작업공간 없는 이름은 권한 검사 전에 전체 이름으로 바꾼다. `GetFeatureById` 의 `ID` 는 그대로 두고 타입 이름만 서버 내부 인자 `ID_TYPENAME` 으로 전하며, 클라이언트가 보낸 같은 인자는 지운다.
> 확인: 조건 281개 중 252개, 요청 245개 중 192개가 GeoServer 와 같다. 나머지는 대부분 GeoServer 오류이거나 아래에 적은 차이다. 근거: `resources/verification/cql-compat-20261223`. 서버 시험 355개, 나머지 크레이트 시험 1,126개, 전체 clippy 통과.
> 한계: SVG · OpenLayers HTML · RSS/Atom · UTFGrid · PALETTE · 장식 배치 · AUTO 좌표계 · 원격 SLD 주소 · CQL 의 `ID IN (…)` · RELATE 는 받지 않는다. 래스터를 돌리면 빈 모서리를 배경색으로 채운다(GeoServer 는 검정). 메모리 평가의 정수 나눗셈과 GeoPackage 로 내보낸 소수 비교는 PostGIS 와 다르다. 잘못된 CLIP 은 무시하지 않고 오류로 답한다.
> 부하 시험(2026-12-23 22:54 ~ 12-24 00:59, 125.2분, 한 장비의 노드 3개 · TLS PostGIS): 요청 1,468,293건 중 실패 233건이며 DB 재시작 중 200건, 노드 강제 종료 중 33건이다. 그 밖의 시간과 한 노드씩 정상 재시작할 때는 실패가 없었다. 분별 중앙값 10~17ms, 95% 값의 최대 255ms, DB 재시작 때 최대 6.9초. 노드 메모리는 최대 113MB 이고 계속 늘지 않았다. DB 연결은 최대 29개, 스스로 끝난 서버와 타일 캐시 오류는 없다. 성공으로 답한 추가 중 대조한 400개는 모두 DB 에 있었다. 실제 두 장비 시험은 하지 않았다.
<!-- END REQUEST COMPAT 20261223 -->

<!-- BEGIN CONSOLE LARGE DATA EDITS CLIENTS 20261223 -->
> 2026-12-23: 콘솔 결함 정리, 대용량 자료의 누락 제거, 편집 성능, 새 검색 기능의 실제 확인을 차례로 했다.
> 콘솔: 화면 이동으로 취소된 요청을 오류로 세지 않는다(시간 초과는 센다). 번역 열쇠에서 빠져 한국어로 나오던 문구 361개를 24개 언어로 추가하고, 복구 화면의 오역 6개를 고쳤다. 스타일 · 저장소 편집 화면의 「재로그인」 단추는 만료된 로그인이 이미 로그인 화면으로 이동하므로 없앴다.
> 대용량: 열 지도 · 점 묶기는 레이어 전체를 나눠 읽어 모은 뒤 그린다. 전에는 첫 10만 개만 쓰거나, 저장소를 거친 열 지도는 빈 지도였다. 벡터 타일은 1만 개 제한을 없애고 나눠 읽으며, 20초 · 64 MB 를 넘으면 「빠진 지도」에 기록한다. 타일 부호화의 값 찾기를 목록 순회에서 해시로 바꿨다.
> 편집: WFS-T 요청마다 새로 열던 DB 연결을 조회와 같은 보관소에서 다시 쓴다. 정상 커밋했고 트랜잭션 안의 조회를 끝까지 읽은 연결만 되돌린다. 격리한 TLS PostGIS · 개발판에서 한 명은 중앙값 72 → 22~24 ms, 동시 16명은 초당 87 → 183~218건이다. 잠금은 원래 연결 하나를 계속 쓰고 있어 고치지 않았다. 측정: `resources/verification/edit-connections-20261223/measure.py`.
> 클라이언트: QGIS 3.44.7 과 그 안의 OWSLib 0.32 로 CSW 공간 · 거리 검색, WFS · WMS CQL 거리 조건, QGIS 조건식을 확인했다. 기대값은 받은 자료에서 GEOS 로 따로 계산했고 모두 같다. 근거: `resources/verification/search-clients-20261223`.
> 한계: QGIS WMS 는 접속 주소에 붙인 `CQL_FILTER` 를 능력 문서의 GetMap 주소로 바꾸며 버린다. 「GetMap 주소 무시」 옵션을 켜야 한다. CQL 의 식별자 조건 `IN ('레이어.1')` 은 받지 않는다. QGIS MetaSearch 는 화면이 아니라 같은 형식의 요청으로 확인했다. 실제 장비 두 대의 클러스터는 공유 저장소가 없어 하지 않았다.
<!-- END CONSOLE LARGE DATA EDITS CLIENTS 20261223 -->

<!-- BEGIN CSW CREATED CREATOR 20261217 -->
> 2026-12-17: CSW 레코드에 등록일(`dct:created`, ISO `CI_Date` creation)과 작성자(`dc:creator`)를 채운다. 카탈로그가 레이어 · 레이어 그룹이 처음 생긴 시각을 상태 파일에 기록하고(`created`, GeoServer 자료 디렉터리를 가져올 때는 `dateCreated`), 작성자는 서버 담당자(기관, 없으면 이름)이다. ISO 레코드의 인용 날짜에는 등록일과 수정일(revision)을 함께 적는다. `dct:created` · `apiso:CreationDate` · `dc:creator` 로 검색 · 정렬할 수 있고 GetCapabilities 의 검색 항목 목록에도 알린다.
> 확인: 카탈로그 시험(새 레이어만 등록 시각 · 지운 레이어 정리 · GeoServer 값 가져오기 · 형식 검사), CSW 시험(검색 세 가지 · Dublin Core full · ISO 날짜 두 종류 · 없을 때 nilReason), 서버 표본 설치 시험(등록 시각 기록과 CSW 응답), 서버 전체 시험, clippy 통과.
> 한계: 이번 판 전에 만든 레이어는 등록일이 없다(GeoServer 에서 가져온 것은 `dateCreated` 가 있으면 채워짐). 작성자는 서버 전체에 담당자 하나이다.
<!-- END CSW CREATED CREATOR 20261217 -->

<!-- BEGIN CQL DISTANCE 20261217 -->
> 2026-12-17: CQL 에서 거리 조건 `DWITHIN(속성, 도형, 거리, 단위)` 와 `BEYOND(...)` 를 받는다. 공용 해석기를 고쳤으므로 WFS `CQL_FILTER` · CSW `constraint` 등 CQL 을 받는 곳 모두에 적용되고, 평가와 PostGIS `ST_DWithin` 변환은 XML 필터의 거리 조건과 같은 경로를 쓴다. 단위는 meters · kilometers · feet · degrees(단 · 복수 · 약자)이며, 인자 수 · 음수 · 숫자 아님 · 모르는 단위는 구문 오류로 거절한다. 전에는 CQL 의 DWITHIN 을 「지원 안 함」으로 거절했다.
> 확인: 필터 크레이트 시험(평가 · 해석 · 오류 6종), WFS KVP `CQL_FILTER` 계획 · PostGIS 변환 시험, CSW CQL 거리 검색 시험, 필터 · CSW · WFS clippy 통과. 실제 서버와 QGIS 로는 확인하지 않았다.
<!-- END CQL DISTANCE 20261217 -->

<!-- BEGIN CSW SPATIAL 20261217 -->
> 2026-12-17: CSW 검색 조건에 BBOX 외 공간 연산(Intersects · Disjoint · Within · Contains)과 거리 연산(DWithin · Beyond)을 추가했다. 레코드의 범위(`ows:BoundingBox`)를 사각형으로 보고 점 · 선 · 면과 비교한다. 공간 · 거리 연산 모두 CQL 과 OGC Filter 로 받는다. 좌표계는 EPSG:4326 · CRS84, 거리 단위는 도(degree)만 받고 나머지는 오류로 거절한다. GetCapabilities 의 Filter_Capabilities 에 연산자와 도형 종류를 알린다.
> 확인: CSW 크레이트 시험(CQL 네 연산 · XML Intersects · DWithin · Beyond · 다른 좌표계와 km 거절 · 능력 문서), 서버 CSW 시험, 저장소 크레이트 시험, clippy 통과. QGIS MetaSearch · OWSLib 로는 확인하지 않았다.
> 한계: 작성자 · 등록일 항목은 레코드에 자료가 없어 여전히 빈 값이다. 거리는 도 단위 평면 거리다.
<!-- END CSW SPATIAL 20261217 -->

<!-- BEGIN CLUSTER LOGIN LOCKOUT 20261217 -->
> 2026-12-17: 클러스터의 로그인 실패 잠금을 모든 서버가 함께 센다. 설정 사용자와 관리 디렉터리 사용자의 Basic 로그인 실패를 상태 파일 옆 `<상태 파일>.logins` 에 파일 잠금을 걸고 기록하므로, 어느 서버에서 틀려도 횟수가 하나로 쌓이고(기본 5번 · 300초) 잠금이 같다. 다른 서버는 실패를 기록할 때와 확인 간격마다 파일을 읽어 잠금을 따른다. 성공한 로그인은 그 사용자의 실패 기록이 있을 때만 파일에 쓴다. 공유 파일을 쓸 수 없으면 그 서버만 따로 센다.
> 확인: 공유 파일 단위 시험 4개(두 서버 합산 · 잠금 전달 · 성공 시 초기화 · 표 한도 · 파일 오류 시 자체 잠금 · 만료)와 실제 `AppState` 두 개를 클러스터로 묶어 두 서버에 나눈 실패 3번으로 잠기는 시험, 기존 로그인 · 클러스터 시험, 서버 크레이트 clippy 통과. 실제 여러 프로세스 · 여러 장비로는 확인하지 않았다.
> 한계: 잠긴 사용자는 다른 서버에서 다음 확인 때까지 맞는 비밀번호로 로그인할 수 있다(서버마다 많아야 한 번 더). 요청 제한(흐름 제어)은 GeoServer 와 같이 서버마다 따로 센다.
<!-- END CLUSTER LOGIN LOCKOUT 20261217 -->

<!-- BEGIN REFERENCE3 DIFF30 20261215 -->
> 2026-12-15: GeoServer 3.x 대비 남아 있던 차이 30개(`resources/verification/reference3-v034-current-20261102/current-results.json`)를 하나씩 판정했다.
> 고친 것 4개: KVP `DescribeFeatureType` 에서 `NAMESPACES` 가 카탈로그에 있는 워크스페이스 접두어를 다른 URI 로 묶어도, GeoServer(`QNameKvpParser` · `DescribeFeatureTypeKvpRequestReader`)처럼 카탈로그 접두어를 먼저 써서 스키마를 돌려준다. 선언은 카탈로그에 없는 접두어에만 쓴다. GetFeature · XML 요청의 해석은 GeoServer 도 다르므로 그대로 둔다.
> 그대로 둔 것 26개: `/ows` 의 WMTS 16개(GeoServer 는 `/ows` 에서 WMTS 를 받지 않아 「서비스 없음」을 돌려주고, TASTEGEO 는 처리한다. 같은 요청을 GeoServer `/gwc/service/wmts` 로 보낸 결과와 TASTEGEO `/ows` 응답은 모두 같다), WCS 2.0.1 GetCapabilities 의 `ACCEPTFORMATS` 6개(GeoServer 는 어떤 값이든 400, TASTEGEO 는 받아들인다), WFS GeoJSON 형식 표기의 `charset=utf-8` 4개(RFC 8259 의 `application/json` 에는 charset 매개변수가 없고 클라이언트가 보지 않는다). 모두 TASTEGEO 가 받아 주는 쪽이라 GeoServer 클라이언트가 막히지 않는다.
> 확인: `tastegeo-wfs` 시험 174개 · 서버 DescribeFeatureType 시험 · clippy 통과. 2026-12-17 에 저장된 GeoServer 응답으로 627개 조건을 현재 개발판에 다시 실행했다: 601개 같음 · 26개 다름, 바뀐 응답은 고친 4개뿐이고 새로 달라진 조건은 없다(`resources/verification/reference3-diff30-20261217`). GeoServer 를 다시 띄우지는 않았다.
> 26개는 `docs/known-differences-policy.json` 의 승인 차이로 넣지 않는다. 그 목록은 만료일이 있는 임시 예외용이고(자체 시험도 승인 0개를 기대), 이 26개는 고칠 계획이 없는 의도한 동작이다.
<!-- END REFERENCE3 DIFF30 20261215 -->

<!-- BEGIN LINUX DATA DIR 20261204 -->
> 2026-12-04: Linux 설치본의 자료 폴더 `/srv/tastegeo/data` 를 서버가 쓸 수 있게 했다(소유자 `tastegeo`, 서비스의 `ReadWritePaths`). 0.3.4 까지는 읽기 전용이라 파일 올리기 · 요청 제한 저장 · 타일 패키지 만들기가 실패했다. 업그레이드할 때 패키지가 만든 `root:tastegeo` 항목만 한 번 넘기고, 사용자가 넣은 파일의 소유자는 바꾸지 않는다.
> 확인: 102 의 작업 폴더에서 서비스와 같은 격리 설정 · 계정으로 0.3.4 실행 파일을 실행해, 수정 전 세 기능 실패(500 · 500 · 503)와 수정 후 업그레이드 · 새 설치에서 성공을 확인했다. 근거: `resources/verification/linux-data-dir-20261204`.
> 한계: 실제 패키지(deb · rpm · tar.gz)의 설치와 업그레이드는 확인하지 않았다. 다른 폴더를 `data_dir` 로 쓰면 그 폴더의 쓰기 권한과 `ReadWritePaths` 를 직접 지정해야 한다(README-LINUX.txt).
<!-- END LINUX DATA DIR 20261204 -->

<!-- BEGIN CLUSTER SOAK 20261204 -->
> 2026-12-04: 클러스터 장시간 부하 시험. 노드 3개 · TLS PostgreSQL 18(PostGIS 3.6.2) · 분산 프록시에 조회 · 지도 · 타일 · 편집 · 설정 변경을 계속 보내고, DB 재시작 · 노드 강제 종료 · 한 노드씩 재시작을 넣었다.
> Linux 125분(요청 약 93만 건, `8f504242` 의 서버 코드): 노드별 메모리는 약 95~115 MB 에서 유지되고 파일 핸들 · DB 연결은 늘지 않았다. 세 사건 뒤 모두 복구했고 한 노드씩 재시작하는 동안 실패 0건, 스스로 끝난 서버 없음, 성공으로 답한 추가 중 대조한 400개 유실 0. 평상시 실패는 6건(모두 408)이며 장비 전체의 디스크 대기가 크게 늘어난 2분 안에 나왔다.
> 시험에서 찾아 고친 것: 끝난 연결의 메모리가 해제되지 않던 결함(0.3.4 에 포함), 타일 캐시를 읽거나 저장하지 못하면 타일이 실패하던 결함, 설정을 저장하는 동안 그 서버의 조회가 저장이 끝날 때까지 멈추던 결함(`ActiveRuntime`: 변경은 하나씩 저장한 뒤 게시하고, 조회는 게시된 설정을 읽는다).
> 마지막 수정의 확인: 저장을 8초 동안 막았을 때 같은 서버의 WMS 최대 응답이 7.07초에서 0.07초, WFS 가 7.05초에서 0.04초가 되었다. 수정한 빌드로 Linux 에서 클러스터 점검 97개 항목과 12분 부하(세 사건 포함, 평상시 실패 0건)를 통과했다. 서버 크레이트 시험과 clippy 통과. 근거: `resources/verification/cluster-20261204`(`soak-linux-*`, `slow-save.*`, `check-linux.txt`, `leak-linux-after.txt`).
> 통과로 보지 않은 시험: Windows 1차 125분은 PC 전체의 메모리 부족으로 노드 2개가 끝났고(서버 사용량은 약 45 MB), 2차는 같은 이유로 중단했다. Linux 첫 125분(`*-old-build.*`)은 연결 누수 수정 전 빌드로 실행했다.
> 한계: 한 장비의 debug 빌드이다. 마지막 수정을 넣은 빌드로 125분 시험을 다시 하지는 않았다. Windows 1차 시험의 평상시 WFS 조회 2건이 90초 동안 응답하지 않은 원인은 확인하지 못했고 Linux 에서는 나오지 않았다. 디스크가 느리면 타일 저장과 편집은 그만큼 늦어진다.
<!-- END CLUSTER SOAK 20261204 -->

<!-- BEGIN CLUSTER 20261204 -->
> 2026-12-04: 수평(여러 장비) · 수직(한 장비의 여러 프로세스) 클러스터링. 기존 설정 동기화를 서버 프로세스 3개 · TLS PostGIS · 분산 프록시로 처음 실제 검증했고(24개 항목 실패), 찾은 결함을 고쳤다. 운영 안내는 `docs/operations/cluster.md`.
> 모든 노드가 공유: WFS 저장 쿼리(상태 파일, 형식 버전 4), WPS 비동기 작업(`.wps`), 타일 비우기와 레이어별 타일 정책(`.tiles`). 관리 요청은 처리 전에 다른 노드의 최신 설정을 적용하고, 조건부 변경의 기준은 공유 개정 번호이다. WFS 편집 뒤에는 편집한 범위의 타일을 비운다(단일 서버도).
> 무중단 재시작: 종료 신호를 받으면 `/health/ready` 를 503 으로 바꾸고 유예(`TASTEGEO_SHUTDOWN_DELAY_SECONDS`) 동안 요청을 계속 받는다. Windows 서비스 호스트는 강제 종료 대신 정상 종료를 먼저 요청한다. 부하 분산기 주소는 `TASTEGEO_TRUSTED_PROXIES` 로 지정한다. 노드 이름의 기본값은 장비 이름-포트이다.
> 부하 시험에서 찾아 고친 것: DB 가 끊긴 동안 설정을 적용하면 레이어가 빠진 채 남던 결함(일시적으로 열지 못한 저장소를 10~60초마다 다시 연다, 단일 서버도), 동시 WFS 편집이 PostGIS 잠금의 직렬화 오류로 거절되던 결함, 공유 폴더에서 다른 노드가 읽는 동안 상태 파일 교체가 실패하던 결함.
> 확인: 로컬 폴더와 UNC 공유(`\\localhost`) 두 방식에서 각각 97개 항목 통과(동시 변경 60개 유실 없음, 한 노드씩 재시작하는 동안 실패 0건, 강제 종료, DB 장애 복구 포함). UNC 동시 변경은 10번 반복해 600개 모두 저장되었다. 전체 Rust 시험 1,472개, 콘솔 단위 시험, 화면 시험 38개 통과. 근거: `resources/verification/cluster-20261204`.
> 한계: 모두 한 PC 의 debug 빌드로 확인했다. 실제 두 장비 · NFS 의 파일 잠금, 설치된 Windows · Linux 서비스의 종료는 확인하지 않았다. 요청 제한과 로그인 실패 잠금은 노드마다 따로 센다. 파일 저장소는 클러스터에서 읽기 전용이고 WFS 피처 버전 기록은 함께 쓸 수 없다. 저장이 몰리면 409 나 503 으로 거절하므로 다시 시도해야 한다. 처음 시작할 때(상태 파일이 없을 때) DB 가 끊겨 있으면 데이터 디렉터리의 그 저장소 레이어는 자동으로 돌아오지 않는다. 저장 쿼리를 만든 상태 파일은 이전 버전이 읽지 못한다.
<!-- END CLUSTER 20261204 -->

<!-- BEGIN KOREAN MIGRATION 20261204 -->
> 2026-12-04: 한글 GeoServer 자료의 전환과 QGIS 사용을 실제로 확인하고, 거기서 찾은 결함을 고쳤다.
> 전환 마법사: 담당자 정보를 함께 옮긴다. 저장소의 문자 집합 설정을 파일 올리기에 전달하고(`charset`), 같은 이름의 레이어가 있으면 400 대신 409 로 알린다. `.cpg` 와 문자 집합 설정이 모두 없는 Shapefile 은 데이터 디렉터리에서 직접 읽을 때도 글자를 보고 UTF-8 · CP949 를 판별한다(CP949 확장 한글 포함).
> WFS: QGIS 와 OpenLayers 가 보내는 형식의 추가(피처 요소가 자기 `xmlns` 를 선언), `TYPENAMES` 와 `TYPENAME` 을 같은 값으로 함께 보내는 DescribeFeatureType, `ogc:GmlObjectId` 조건을 받는다. GDAL · QGIS 가 메타데이터 표를 넣은 GeoPackage 도 연다.
> 콘솔: 안내문 게시 저장소의 잠금이 운영체제 임시 포트와 겹쳐 간헐적으로 409 가 되던 결함을 이름 기반 잠금으로 고쳤다(Windows 명명 파이프, Linux 추상 소켓).
> 확인: 격리한 GeoServer 의 한글 저장소 5개 · 설정 20개를 전환 마법사로 옮겨 레이어 5개의 속성값과 담당자가 같고 지도 화소 차이는 최대 1.32% 이다. QGIS 3.44.7 에서 WMS 그룹, WFS 1.1.0 · 2.0.0 읽기와 TLS 로 연결한 PostGIS 한글 레이어의 추가 · 수정 · 삭제를 확인했다. 전체 Rust 시험 1,465개, 콘솔 단위 시험 428개, 화면 시험 37개를 통과했다. 근거: `resources/verification/korean-migration-20261204`.
> 한계: 문자 집합 판별은 `.dbf` 의 앞 1 MiB 만 본다. 파일 저장소의 WFS 편집은 저장소의 쓰기 허용 설정을 켜야 한다. 콘솔 잠금은 macOS 에서는 포트를 쓴다.
<!-- END KOREAN MIGRATION 20261204 -->

<!-- BEGIN KOREAN NAMES 20261203 -->
> 2026-12-03: 워크스페이스 · 저장소 · 레이어 · 레이어 그룹 · 스타일 · 테이블 · 열 · SQL 뷰 이름에 한글을 비롯한 모든 문자의 글자와 숫자를 쓸 수 있다. 지도 · 타일 · WFS(조회 · 편집 · 조건식) · WCS · CSW · OGC API · REST 와 콘솔의 만들기 · 올리기 · 편집 · 내려받기 · 백업에 적용한다. 응답에 들어가는 주소는 퍼센트 인코딩하고, 내려받는 파일 이름은 RFC 5987 형식으로 보낸다. 콘솔의 이름 규칙은 `apps/admin/lib/tastegeo/names.ts` 한 곳에 있다.
> 함께 고친 것: 글꼴을 지정하지 않은 스타일에 한글 라벨이 있으면 지도 전체가 실패하던 결함, `.cpg` 없는 한글 Shapefile 을 올리면 글자가 깨지던 결함(CP949 판별 · CP949 zip 파일 이름), 압축 응답이 끝난 스트림을 다시 읽어 응답이 끊기던 결함(출시 전 코드).
> 확인: 격리한 PostgreSQL · PostGIS 의 한글 스키마 · 테이블 · 열로 서버와 콘솔을 실행해 만들기부터 편집 · 내려받기 · 재시작 · 삭제까지 202개 항목을 확인했다(OWSLib 포함). 근거: `resources/verification/korean-names-20261203`. 전체 Rust 시험 1,466개와 콘솔 단위 시험을 통과했다.
> 한계: 공백은 쓸 수 없다(XML 요소 이름에 쓸 수 없음). 이름 길이는 카탈로그가 `워크스페이스:레이어` 합쳐 128바이트, PostgreSQL 이 63바이트(한글 21자)이다. 사용자 · 역할 · 타일 격자 이름은 영문을 유지한다. 한글이 없는 글꼴을 지정한 스타일의 한글 라벨은 네모로 나온다. QGIS 와 콘솔 화면 시험은 위 KOREAN MIGRATION 기록에서 확인했다.
<!-- END KOREAN NAMES 20261203 -->

<!-- BEGIN CSW CONTACT 20261203 -->
> 2026-12-03: CSW 레코드에 담당자 · 변경 시각 · 좌표계를 넣었다. ISO 레코드는 `gmd:contact` · `gmd:pointOfContact` · `gmd:dateStamp` · `gmd:referenceSystemInfo`, Dublin Core 레코드는 `dct:modified` · `dc:publisher`, GetCapabilities 는 `ows:ServiceProvider` 이다. 변경 시각과 기관 이름(`dc:publisher` · `apiso:OrganisationName`)으로 검색한다.
> 담당자 정보는 카탈로그에 저장한다. 데이터 디렉터리의 `global.xml` 에서 가져오고, GeoServer 와 같은 `GET/PUT /rest/settings/contact`(JSON · XML)와 콘솔 「시스템 → 전역 설정」에서 편집한다. 카탈로그를 바꾸면 WMS · WFS · WCS · WMTS 의 GetCapabilities 에서 담당자 정보가 빠지던 결함도 함께 고쳤다. 관리자 역할에 전역 설정 쓰기 권한을 추가했다.
> 변경 시각은 레이어(리소스 · 메타데이터 · 스타일 목록 포함)와 레이어 그룹의 설정이 바뀔 때 기록하고, 가져올 때는 `layer.xml` · 레이어 그룹 파일의 `dateModified`(없으면 `dateCreated`)를 쓴다.
> 확인: 샘플 자료로 실행한 서버에서 담당자 저장 직후와 레이어 변경 · 재시작 뒤의 GetCapabilities 6종, 공식 CSW-discovery.xsd 와 gmd.xsd(레코드 28개), OWSLib 0.36 의 제공자 · ISO · 변경 시각 검색을 확인했다. Rust 시험 1,458개와 콘솔 단위 · 화면 시험을 통과했다. 근거: `resources/verification/csw-contact-20261203`.
> 한계: 이전 버전의 상태 파일에는 담당자와 변경 시각이 없으므로 담당자는 한 번 입력해야 하고, 변경 시각은 다음에 설정을 바꿀 때부터 나온다. WFS-T 로 자료만 바뀐 것과 스타일 본문 변경은 변경 시각에 기록하지 않는다. 자료 자체의 날짜와 언어는 `nilReason="unknown"` 이다. 담당자는 서버 전체에 하나이다. 레이어 그룹 레코드에는 좌표계가 없다.
<!-- END CSW CONTACT 20261203 -->

<!-- BEGIN POSTGIS LIVE 20261203 -->
> 2026-12-03: 격리한 PostgreSQL 18 · PostGIS 3.6(면 25만, 점 150만)으로 새 레이어의 범위 · 기본 스타일, 건수 계산(전체 · 조건 · 공간 조건 · SQL 뷰), 큰 레이어 나눠 그리기를 실제로 확인했다. SQL 로 직접 계산한 값과 41개 항목이 모두 일치했다. 근거: `resources/verification/postgis-live-20261203`.
> 이 확인에서 찾아 고친 것: 실수 열을 정수와 비교하는 조건의 오류, 여러 종류의 기하가 섞인 테이블의 기본 스타일(`generic`), 30초 요청 제한에 걸려 빈 응답이 되던 큰 지도(나눠 그리기를 20초에서 끝냄), 작은 도형마다 지도 너비 전체를 훑던 그리기(점 150만 개 30초 초과 → 14초 안팎, 샘플 56장의 화소 동일).
> PostGIS 읽기 연결을 재사용한다(유휴 30초 · 10개까지). 동시에 쓰는 연결은 실행 영역(지도 · 자료 서비스 · 나머지)마다 25개로 제한하고 넘으면 기다린다. DB 가 연결을 받지 못하면 연결 제한 시간 안에서 다시 시도한다. 건수 요청 동시 32개에서 51건이던 실패가 0건이 되었고, 지도 동시 150개에서도 상태 확인 95% 가 30 ms 아래였다.
> 한계: 요청 하나가 연결을 여러 개 쓰면서 5초 넘게 기다리면 제한을 넘겨 연결한다. 편집(WFS-T)과 잠금은 요청마다 새로 연결한다. 서버를 여러 대 쓰면 제한은 서버마다 따로이다. TLS 로 연결한 DB 와 오래 이어지는 부하로는 확인하지 않았다. 레이어와 테이블 이름에는 공백을 쓸 수 없다(한글은 위 KOREAN NAMES 기록에서 지원).
<!-- END POSTGIS LIVE 20261203 -->

<!-- BEGIN NEW LAYERS AND LARGE MAPS 20261203 -->
> 2026-12-03: 새로 만든 레이어의 범위와 기본 스타일을 자동으로 지정한다(REST 생성 · 파일 업로드 · 발행 마법사). 직접 지정한 값은 바꾸지 않는다. REST `?recalculate=nativebbox,latlonbbox`(GeoServer 와 같은 형식)와 콘솔 레이어 화면의 「범위 다시 계산」을 추가했다. 큰 레이어는 10만 건씩(`GEOSERVER_RS_MAX_MAP_FEATURES`) 나눠 모두 그리고, 30초 안에 다 그리지 못하면 그린 만큼 보낸 뒤 레이어 통계의 「빠진 지도」와 서버 경고 로그(레이어마다 10분에 한 번)에 남긴다.
> 확인: 나눠 그린 PNG 가 한 번에 그린 것과 바이트까지 같은지 샘플 자료 3종으로 검사했다. 전체 Rust 시험 1,456개, 콘솔 단위 시험, 화면 시험 36개를 통과했다.
> 한계: 열 지도 · 점 묶음 변환은 첫 10만 건만 쓰고, 벡터 타일은 타일마다 1만 건까지 담는다(둘 다 「빠진 지도」에 기록). 조건 검사 한도는 100만 건(`GEOSERVER_RS_MAX_SCAN_FEATURES`)이다. 빈 테이블은 범위를 지정하지 않으므로 자료를 넣은 뒤 다시 계산해야 한다.
<!-- END NEW LAYERS AND LARGE MAPS 20261203 -->

<!-- BEGIN CSW ISO 20261203 -->
> 2026-12-03: CSW 레코드를 ISO 19139(`outputSchema=http://www.isotc211.org/2005/gmd`, `typeNames=gmd:MD_Metadata`)로도 제공하고, 워크스페이스 하나의 레이어만 나오는 `/{워크스페이스}/csw` · `/{워크스페이스}/ows?service=CSW` 를 추가했다. 워크스페이스 주소의 레코드는 그 워크스페이스의 WMS · WFS · WCS 주소를 가리키며(WMTS 는 서버 전체 주소), 워크스페이스 서비스 설정과 레이어 규칙을 적용한다.
> 확인: GeoServer 샘플 자료로 실행한 서버에서 공식 gmd.xsd(20060504)로 ISO 레코드를 주소 3곳에서 모두 검사했고 오류가 없었다. 기존 응답 7종은 CSW-discovery.xsd 검사를 통과했다. OWSLib 0.36 으로 ISO 검색 · 범위 · 식별자 조회를 했다.
> 한계: 카탈로그에 없는 담당자 · 날짜 · 언어는 `gco:nilReason="unknown"` 으로 적는다. ISO 레코드는 요소 집합(brief · summary)과 관계없이 전체를 보낸다. 좌표계 항목과 INSPIRE 항목은 없다. QGIS 화면과 OGC CITE 시험으로는 확인하지 않았다.
<!-- END CSW ISO 20261203 -->

<!-- BEGIN LOAD ISOLATION 20261203 -->
> 2026-12-03: 실제 부하를 걸어 보고 지도(WMS · 타일 · 인쇄)와 자료 서비스(WFS · WCS · CSW · WPS · OGC API Features)를 각각 전용 스레드에서 처리하게 바꿨다. 동시 요청 한도(256)에서 지도는 3/4, 지도와 자료 서비스를 합쳐 7/8까지만 쓰고, 상태 확인은 한도를 기다리지 않는다.
> 측정(16코어 PC 한 대에서 서버와 부하 도구를 함께 실행, 수정 전 → 후): 지도 동시 300개일 때 상태 확인 95% 200 → 54 ms, 최대 3,199 → 247 ms, 작은 WFS 95% 810 → 103 ms, 연결 실패 61건 → 0건. 큰 WFS 동시 64개일 때 상태 확인 95% 308 → 27 ms. 처리량은 줄지 않았다. `controlflow.properties` 규칙(동시 100개, 한도 8 · 사용자 4, 대기 3초)은 한도를 넘은 요청을 503으로 거절하고 끝난 뒤 실행 중 수가 0으로 돌아왔다. 근거: `resources/verification/load-isolation-20261203`.
> 한계: 서버 장비 하나에서 10초 남짓 측정했다. 오래 이어지는 부하, 여러 장비의 부하, 실제 PostGIS 저장소로는 확인하지 않았다. 지도 동시 300개에서는 지도 한 장이 10초 안팎 걸리므로 운영에서는 요청 제한 규칙을 함께 쓰는 것이 좋다.
<!-- END LOAD ISOLATION 20261203 -->

<!-- BEGIN MIGRATION LIVE 20261203 -->
> 2026-12-03: GeoServer 3.0.0 샘플 자료 전체와 추가 자료(1.1 GiB GeoTIFF, 200만 건 492 MiB GeoPackage)를 전환 마법사로 끝까지 옮겨 검증했다. 저장소 12개 · 설정 85개 모두 성공, 레이어 26개의 설정과 건수가 모두 일치했다(`resources/verification/migration-live-20261203`). ImageMosaic · JPEG WorldImage · 4 GiB까지의 파일, 레이어의 제목 · 설명 · 키워드 · 범위 · 투명색을 옮긴다.
> 이 시험에서 찾아 고친 서버 결함: 데이터 폴더에 64 MiB 초과 파일이 있으면 재시작 실패, 폴더 감시가 2초마다 자료 전체를 읽음, 설정 변경마다 GeoPackage 전체 재검증, 큰 GeoPackage 범위 조회의 전체 순회, 100만 건에서 잘리는 건수, 지도당 1만 건에서 빠지는 도형, 큰 영상 전체 보기 거부, 메타데이터가 있는 피처 타입 · 커버리지 삭제 실패.
> 한계: 여러 파일 저장소의 zip 전송은 4 GiB 미만, ImageMosaic 조각 256개까지, 지도는 레이어당 10만 건까지 그린다(`GEOSERVER_RS_MAX_MAP_FEATURES`). 라벨은 글꼴이 달라 화소가 다르다. PostGIS 건수 계산은 실제 DB로 확인하지 않았다.
<!-- END MIGRATION LIVE 20261203 -->

<!-- BEGIN CSW 20261203 -->
> 2026-12-03: CSW 2.0.2 카탈로그 서비스(`/csw`, `/ows?service=CSW`)를 추가했다. GetCapabilities · DescribeRecord · GetRecords · GetRecordById 를 KVP 와 XML 로 처리하고, 레이어와 레이어 그룹을 Dublin Core 레코드로 제공한다. 검색 조건은 CQL 과 OGC Filter(비교 · LIKE · BETWEEN · IN · NULL · BBOX · AND/OR/NOT)이다. 별도 권한은 없고, WMS · WFS · WCS · WMTS 중 하나로 읽을 수 있는 레이어만 나온다(서비스 권한과 레이어 규칙 적용). 관리 콘솔 「서비스 → CSW」에서 주소 확인과 검색을 한다.
> 확인: 샘플 데이터로 실행한 서버에서 OWSLib 0.36(QGIS MetaSearch 가 쓰는 라이브러리)의 검색 · 범위 · CQL · 정렬 · 식별자 조회, 공식 CSW-discovery.xsd 로 응답 7종 검사.
> 한계: 읽기 전용이다(Transaction · Harvest · GetDomain 없음). BBOX 외 공간 연산자, 등록일 · 수정일 · 작성자 항목은 없다. 레코드 식별자는 레이어 이름이며 GeoServer 의 내부 ID 와 다르다. BBOX 는 EPSG:4326 · CRS84 만 받는다. QGIS 화면과 OGC CITE 시험으로는 확인하지 않았다.
<!-- END CSW 20261203 -->

<!-- BEGIN GEOPARQUET 20261203 -->
> 2026-12-03: GeoParquet 1.1 을 지원한다. WFS `outputFormat=geoparquet`, `gs:Download`, 관리 콘솔의 내려받기 · 추출 목록에 추가했고, REST `PUT …/datastores/{store}/file.parquet` 와 콘솔 올리기는 GeoPackage 로 바꿔 저장한 뒤 발행한다. pyarrow 로 양방향 읽기(무압축 · Snappy · Zstd · Gzip · LZ4)를 확인했다. GeoPackage 내려받기가 Z 좌표 피처에서 실패하던 결함을 고쳤다.
> 한계: 올린 파일은 전체를 메모리에서 처리한다(압축 해제 512 MiB 한도). 중첩 열 · 바이너리 열 · 보조 기하 열은 제외한다. 기하 인코딩은 WKB 만 읽는다(GeoArrow · Brotli 미지원). EPSG 코드가 없는 좌표계는 거부한다. 내려받은 파일에는 bbox 덮개 열이 없고, 변환 엔진이 모르는 EPSG 는 좌표계를 비워 둔다. 실제 GDAL · GeoPandas 로는 확인하지 않았다.
<!-- END GEOPARQUET 20261203 -->

<!-- BEGIN CONTROL FLOW 20261203 -->
> 2026-12-03: 요청 제한(흐름 제어)을 추가했다. 데이터 디렉터리의 `controlflow.properties` 를 GeoServer control-flow 확장과 같은 형식으로 읽고, 서비스 · 요청 · 사용자 · 역할(TASTEGEO 확장) · IP 주소별 동시 요청 수와 기간당 요청 수, 최대 대기 시간, IP 차단 · 허용 목록을 적용한다. 관리 API `GET/PUT /admin/control-flow`, 관리 콘솔 「시스템 → 요청 제한」, Prometheus 지표가 있다. 파일 변경은 5초 안에 반영한다.
> 한계: 제한은 서버 프로세스마다 따로 센다(클러스터 합산 없음). `ows.priority.http` 는 지원하지 않는다. XML POST 요청에는 출력 형식별 규칙이 적용되지 않는다. 대기 시간은 서버 요청 제한 시간의 90% 를 넘지 않는다. 관리 콘솔의 백업 파일에 규칙이 들어가며, 서버의 상태 파일(`runtime-state.json`)에는 들어가지 않는다.
<!-- END CONTROL FLOW 20261203 -->

<!-- BEGIN MIGRATION WIZARD 20261202 -->
> 2026-12-02: 관리 콘솔에 GeoServer 전환 마법사(`/admin/servers/migration`)를 추가했다. 연결 선택 → 점검 → 데이터 파일 이동 → 설정 이동 → 레이어 비교 순서이며 GeoServer 에는 쓰지 않는다. 데이터 디렉터리 밖의 파일은 직접 복사해야 하며, 파일로 만든 저장소는 되돌리기에 들어가지 않는다. 당시에는 모의 서버로만 확인했고, 실제 GeoServer 확인과 이동 범위 확대는 위 2026-12-03 기록에 있다.
> 연결 목록을 받기 전에 연결을 고르면 빈 버전이 주소에 들어가 막히던 결함을 고쳤다. 2026-11-11 감사가 미구현으로 남긴 네 항목은 v0.3.0(`b4764186`)에 구현되어 있다.
<!-- END MIGRATION WIZARD 20261202 -->

<!-- BEGIN RELEASE WARNING CLEANUP 20261202 -->
> 2026-12-02: v0.3.2 빌드 로그의 Admin Turbopack 추적 경고와 vendored FreeType 콜백 포인터 경고를 소스에서 한정 처리했다. 격리 Admin production build·관련 테스트17건·FreeType Debug/Release check 통과. 제품 로컬 출시 설정은 빈 노트를 자동 게시하지 않도록 `RELEASE_NOTES=required`로 바꿨다. 이미 고정된 출시 입력에는 소급 적용되지 않는다. npm 미승인 설치 스크립트 안내와 기존 검증 폴더 권한은 보존했고 패키지·설치·게시·배포는 수행하지 않았다. 근거: `resources/verification/release-warning-cleanup-20261202/RESULT.ko.md`.
<!-- END RELEASE WARNING CLEANUP 20261202 -->

<!-- BEGIN WMS FILTER POSTGIS REFERENCE3 20261123 -->
> 2026-11-23 현재 후보: WMS GetMap·GetFeatureInfo의 CQL_FILTER·XML FILTER를 요청 레이어별 typed predicate로 처리해 PostGIS 바인드 쿼리에 연결했다. 필터 누락 적용, 잘못된 형식·속성·함수의 무조건 지도 반환을 차단한다. 격리 Native·PostGIS 30조건, 고정 GeoServer 3.x·PostGIS 13조건, 동일 지도 6조건 RGBA 차이 0픽셀과 조회 3조건 피처 값 일치를 확인했다. 양쪽 익명 접근 401과 최소 권한 DB 역할을 확인했다. 예외 XML의 HTTP/형식은 같지만 코드는 다르다. 고정 기준이 `jsonArrayContains`를 DB까지 전달하는 동작은 안전상 복제하지 않았다. 현재 소스/실행 파일 해시와 정확한 검증 범위는 `resources/verification/wms-filter-postgis-reference3-20261123/RESULT.ko.md`. 기존 SQL View·Admin 보안 변경과 근거는 보존한다. 패키지·설치·운영 배포·커푸 없음.
<!-- END WMS FILTER POSTGIS REFERENCE3 20261123 -->

<!-- BEGIN SECURITY FIX 20261117 -->
> 2026-11-17: 연결 시험의 저장 비밀값 재지정과 IdP 변경 후 이전 SSO 세션 유지 취약점 2건을 수정하고 범위 한정 개발 검증을 완료했다. 연결 시험·저장 모두 대상 URL/종류/Basic 사용자 변경 시 비밀값 재입력을 요구한다. SSO 세션은 issuer/clientId에 결합하며 이전 미결합 세션은 재로그인이 필요하다. Admin 405건+서버4건·전체 lint·운영 모드 컴파일 및 격리한 새 실행본의 HTTP 시험 통과. 실제 IdP 로그인·설치·운영 배포·전체 보안 인수는 수행하지 않았다. 기존 소스/운영 데이터·버전·기존 근거 보존. 정본 resources/verification/security-audit-20261117/RESULT.ko.md. 아래 로드맵 기록의 다른 기능 상태를 이번 작업으로 승격하지 않는다.
<!-- END SECURITY FIX 20261117 -->

<!-- BEGIN CURRENT ROADMAP EXECUTION -->
> 2026-11-11 잔여 기록 감사 종료: 현재0.3.0 소스와 기존43개 finding/검증 근거를 대조했다. 실제 미구현이 남은 기존 항목은 C-I18N-COVERAGE(번역 누락), B-RASTER-METADATA-RESAMPLING-PROFILES(회전/사용자 정의 CRS/팔레트), D-RASTER-SOURCE-LIFECYCLE(로컬 원본 교체 시 이전 schema 보호), C-LOCAL-VECTOR-ADMIN-WORKFLOW(빈 레이어 역전 bounds import)의4개다. 로컬 벡터 쓰기·묶음 복구의 오래된 미구현 설명은 후속 구현/근거로 정정했고, 기존 프로필 검증 부족8개는 미구현으로 세지 않는다. 직전 요청3항목 완료는 유지한다. 제품 코드·원래 ID/완료 조건·데이터·과거 근거 보존, 구현·패키지·설치·운영 배포·버전·태그·커푸 없음. 정본 resources/verification/roadmap-residual-audit-20261111/RESULT.ko.md. 감사만 종료하며 자동으로 다음 작업을 시작하지 않는다.
<!-- END CURRENT ROADMAP EXECUTION -->

<!-- BEGIN HISTORICAL THREE GAPS EXECUTION 20261111 -->
> 2026-11-11: 지정된 기존 미구현 D-MULTI-BACKEND-EDIT-RECOVERY · B-RASTER-WINDOW-IO-PROFILES · E-COG-SETTINGS-AUTH-PROFILES의 구현·범위 한정 개발 검증을 완료하고 종료했다. 실제 두 PostGIS DB의 중단/일관·불일치 복원·계정격리·동시 재개, Chrome/Edge의 저장/충돌/응답 유실/초안 보존, 원본 TIFF 창 I/O, 고정3.x COG 클래스·인증/설정 거부를 확인했다. 전체 Rust Debug/Release·strict lint·Native 빌드와 Admin 관련 테스트/lint/production build 통과. COG HTTP만 지원하며 SDK reader/cache=true는 명시적으로 거부한다. 분산 트랜잭션·외부 클라우드/설치/전체제품 인수를 주장하지 않는다. 새 범위·버전·태그·패키지·설치·운영 배포·커푸 없음. 기존 부모 목표는 변경하지 않았다. 정본: resources/verification/confirmed-three-gaps-20261111/RESULT.ko.md. 아래는 당시 후보의 역사적 기록이다.
<!-- END HISTORICAL THREE GAPS EXECUTION 20261111 -->

<!-- BEGIN HISTORICAL ROADMAP EXECUTION 20261110 -->
> 진행 중: 기존 C-LOCAL-VECTOR-WRITE-PROFILES의 삭제FID 예외3차이 수정 단위를 완료했다. Nativeae0c04f0의 실제 WFS1.0/1.1/2.0 직접 조회가 고정3.x와 HTTP 상태·XML 이름공간/버전·코드·문구까지 일치하며 인접 정상조회9건도 유지돼12조건이 통과했다. FIX 잔존 항목과 일반 미등록ID를 구분하는 Rust 형식화 오류를 저장소→WFS→Server에 전달하며 정상행 오연결·일부행 선출력을 차단한다. Debug API27/Server320/Shapefile64/WFS169/WMS70 및 strict lint, Release Shapefile64/WFS169/Server 예외검사·Native 빌드 통과. lint 전후의 Server 동등성 증명과 원래 실패 로그는 보존한다. 기존94daa8be 차원72·52de837b 인코딩/Admin 및 GeoPackage 근거는 각 지원 범위로 유지한다. 이번 단위에 추가 범위를 붙이지 않는다. 부모항목은 원래 쓰기·잠금·롤백·동시성·계정격리·중단복구 조건 대조 후 판정하며 전체제품 완료는 선언하지 않는다. 원본/운영 데이터 보존·자체 서버 종료/임시환경 정리. 패키지·설치·운영 배포·버전·태그·커푸 없음. 정본 resources/verification/local-vector-write-20261110/shapefile/ORPHAN-FID-QUALIFICATION-ae0c04f0.json.
> 2026-11-09 현재: 기존 B-LOCAL-VECTOR-TYPES-ENCODINGS의 표준 GeoPackage 정수 폭과 JSON 문자열 null 계약을 실제 Rust 제품에 구현했다. Native b2b6c786에서 고정3.x 동일30조건이 일치했다. 8/16/32비트 정수 XSD와64비트 값/FID 보존, 그룹·조인 대상별 JSON 프로필을 확인했다. WFS Debug/Release166씩·strict lint·개발 빌드 통과, API27/GeoPackage113씩은 유효한 입력 해시로 재사용했다.
> 이전 복합키·대용량·정수 정밀도·스키마 인수는 완료된 지원 범위로 보존한다. 새 기능 ID 없음. 부모 타입 항목은 DBF 날짜·문자/인코딩·추가 직렬화 등이 남아 부분 구현이다. 기존 C/D/E/F 잔여 및 전체 제품 인수는 완료로 표시하지 않는다.
> 정본: resources/verification/local-vector-query-20261106/GPKG-INTEGER-QUALIFICATION-b2b6c786.json 및 CURRENT.ko.md. 원본·기존 상태·키 복원, 임시 사본 정리·격리 서버 종료 확인. 패키지·설치·운영 배포·버전·태그·커푸 없음. 아래는 각 당시 후보의 역사적 기록이다.
<!-- END HISTORICAL ROADMAP EXECUTION 20261110 -->

> 2026-11-09 현재: Native 9a2a01b2의 DBF 정수 폭·원문 정밀도 Rust 수정을 고정3.x 실제27조건으로 인수했다. 대용량28·기존72/84/39/6을 같은 후보로 보존했다. 정본 resources/verification/local-vector-query-20261106/TYPED-QUALIFICATION-9a2a01b2.json. 타입/조회 및 전체제품은 부분 구현이며 다음은 날짜·문자/인코딩·SQLite 스키마 격차다. 아래는 당시 기록이다.

> 2026-11-09 진행: 대용량 조회 인수 f5badf1f 이후 DBF 정수 폭·정밀도 Rust 수정이 추가되었다. 현재 실행 Native는 이 새 소스를 포함하지 않는다. 엄격 린트는 통과했고 Shapefile Debug/Release·개발 후보 빌드와 실제 정수27조건 비교가 진행 중이다. 이전 인수는 당시 범위로 보존한다. 정본 resources/verification/local-vector-query-20261106/checkpoint.json.

> 2026-11-09 현재: Native f5badf1f의 대용량 Shapefile 첫 페이지/FID/hits12·legacy 건수 경계16을 고정3.x와 실제 비교해 인수했다. 이전72/6/84/39 계약을 같은 후보로 보존했다. 정본 resources/verification/local-vector-query-20261106/LARGE-QUALIFICATION-f5badf1f.json. 전체 항목/제품은 부분 구현이며 다음은 DBF 타입·정밀도 구현이다. 아래는 당시 기록이다.

> 2026-11-09 재개: 대용량 Shapefile 제품 코드가 추가되어 현재 소스는 이전 인수 Native 0c984e77와 다르다. 최종 Shapefile 검사와 Server 검사·새 개발 후보의 실제 비교가 진행 중이다. 이전 인수는 당시 범위로 보존하며 현재 소스 인수로 확대하지 않는다. 정본 checkpoint.json.

> 2026-11-09 현재: Native 0c984e77에서 WFS 선택 조건 상호배제72·빈 속성표 원본 샘플6 실제 계약을 인수했다. 기존 건수84·조회39를 보존하고 변경 범위 Debug/Release·strict lint·개발 빌드를 확인했다. 전체 항목·제품은 미완료다. 정본: `resources/verification/local-vector-query-20261106/SELECTOR-FIELDLESS-QUALIFICATION-0c984e77.json` 및 CURRENT.ko.md. 아래 이전 진행 기록은 당시 상태다.

> 2026-11-09 현재 재개: 최종 Debug10949의 Server305·CLI17·Shapefile23은 통과했다. WFS의 기존 오류 기대값1건만 실제 기준에 맞춰 수정했으며 cfg(test) 외 생산 코드·다른 입력 동일성을 확인해 위 성공을 재사용한다. 전체 이전 게이트는 실패로 보존한다. 현재73823에서 WFS만 lint/Debug 재검사 후 미실행 Release·개발 빌드를 진행하고, 관찰기39633이 실제 Native72+6 인수를 이어간다. 현재 checkpoint.json을 우선한다.

> 2026-11-09 진행: WFS 선택 조건 상호 배제의 실제 제품 코드 수정이 추가되어 현재 소스는 인수된 a749b87d와 다르다. 고정 기준 GET/폼 POST60조건은 모두 거부하나 기존 Native는12조건을 실행한 반례를 보존했다. 새 소스의 변경 범위 lint는 통과했고 Debug/Release/개발 빌드 및 실제 새 Native 인수는 진행 중(95810)이다. 아래 인수는 당시 범위이며 전체 제품 완료가 아니다. 현재 checkpoint.json을 우선한다.

> 2026-11-09 현재: Native a749b87d의 Shapefile 총건수·hits·그룹 페이지·공간 필터+정렬 처리를 구현하고 실제 고정3.x 응답으로 인수했다. 변경 범위 D/R·strict lint·개발 빌드 통과. 전체 조회 항목·제품은 미완료이며 남은 타입/큰 파일/오류·정밀도 격차를 계속 구현한다. 정본: `resources/verification/local-vector-query-20261106/REPORTED-COUNT-QUALIFICATION-a749b87d.json` 및 CURRENT.ko.md. 아래 이전 진행 기록은 당시 상태다.

> 2026-11-09 현재: 삭제 행이 있는 Shapefile의 보고 총수와 실제 반환 행 수를 분리하는 API/라우팅/WFS 제품 코드를 구현했다. 같은 공개 스키마·대상·필터·취소·source 검사를 적용하고 실제 행 검증/스캔을 유지한다. GML numberReturned·buffered/streaming·hits·그룹 페이지도 분리했다. 변경3컴포넌트 엄격 lint PASS, Debug/Release/개발 빌드 pipeline6960 진행. 실행 a57ef3bd는 앞선 BBOX/CQL 수정까지만 포함하므로 새 count 합격으로 주장하지 않는다. 정본 resources/verification/local-vector-query-20261106/checkpoint.json. 아래는 역사적 기록이다.

> 2026-11-06 현재 판정: B-POSTGIS-COMPOSITE-FIDS는 Native ebcc718d의 지원 계약 범위에서 DEV 통합 인수 완료. workspace 엄격 린트·전체 Debug/Release 각각1279/41 ignored 및 실제 두 브라우저·PostGIS 복구/충돌 근거를 최종 인수서에 연결했다. 전체 STORE-001·제품·설치 인수 완료는 아니다. 다음 실제 구현은 B-LOCAL-VECTOR-QUERY-PROFILES: 현재 Shapefile이 거부하는 정렬과 잘못된 필드 오류를 구현한다. 정본 resources/verification/local-vector-query-20261106/checkpoint.json, 이전 인수 resources/verification/postgis-composite-fids-20261102/B-POSTGIS-COMPOSITE-FIDS-ACCEPTANCE-ebcc718d.json. 아래는 이전 시점 기록이다.

> 2026-11-06 현재: Native ebcc718d/0.2.35는 최신 소스와 일치한다. 동일 PostGIS의 다중 스키마를 실제 단일 트랜잭션으로 조립해 EDIT_TARGET 보호를 유지하면서 Admin 저장 차단을 수정했다. 실제 서버 기록의 원래 키 복원·저장200·본인 completed 조회·중복 재시도/xmin 보존·독립 브라우저 수정/삭제409·원래 데이터/키/세대 보존을 확인했다. 변경 컴포넌트와 실제 DB D/R·Server Debug·개발 빌드, 기존 조회54 및 고정3.x 한글 전체/FID/스키마9조건도 확인했다. 전체 복합키/제품 완료 판정 전 현재 후보의 단계 workspace lint/D/R runner66360 진행 중이다. 기존 근거는 생산 범위로 재사용하고 패키지·설치·운영 배포·버전·태그·커푸는 수행하지 않았다. 현재 정본: resources/verification/postgis-composite-fids-20261102/{CURRENT.ko.md,SHARED-POSTGIS-SCHEMAS-QUALIFICATION-20261106.json,checkpoint.json}. 아래는 이전 시점 기록이다.

> 2026-11-06 추가 확인: 새 다중 스키마 Store 소스의 Debug/Release41씩과 실제 최소권한 PostGIS Debug/Release 롤백 검사가 통과했다. Server 전체 Debug320/10 ignored도 통과했다. 실제 조립 시험의 필수 제목 누락만 교정했고 관련 lint와 실제 DB 조립 Debug도 통과했다. 최적화 조립·새 실행 파일 검사는 runner78811에서 진행 중이다. 제품 입력과 기존 실행 검사는 그대로 재사용한다. 검증 브라우저 재시작 후 실제 Admin에서 본인 서버 기록을 조회해 원래 저장 키의 대기 변경을 복원했으며, 독립 B 브라우저는 저장 전 원본으로 변경을 대기 중이다. 새 Native의 실제 저장/충돌은 아직 미검증이다. 근거: shared-postgis-pipeline.json 및 browser-shared-schemas-original-key-restored.json.

> 2026-11-06 최신 진행: Native d24f713f에서 저장 준비와 본인 결과 조회 수정은 실제 HTTP 200으로 확인했다. 실제 쓰기는 동일 DB의 서로 다른 스키마가 별도 백엔드로 조립되어 EDIT_TARGET으로 차단된다. 이 보호를 유지하고 같은 비밀 참조의 명시적 스키마·테이블을 단일 실제 PostGIS 트랜잭션으로 조립하는 Rust Store/Server 수정을 작성했다. 엄격 Clippy 통과, 변경 컴포넌트와 실제 DB Debug/Release 검증 pipeline46094 진행 중이다. 현재 실행 파일은 최신 조립 수정 미포함이며, 원래 저장 키·두 브라우저 초안·시험 행을 보존했다. 전체 B/제품 완료가 아니며 패키지·설치·운영 배포·버전·커푸는 수행하지 않았다. 정본: resources/verification/postgis-composite-fids-20261102/checkpoint.json. 아래는 이전 시점 기록이다.

> 2026-11-06 현재: Nativeb7e4b849에서 레거시 fid 속성과 점이 있는 레이어의 기존 복합키 삽입을 수정·실증했다. WFS D/R146·엄격 Clippy·개발 빌드와 실제 쓰기9조건이 고정 기준과 일치하며 원래 키/XML·기준 응답 해시를 재사용했다. 한글 식별자 PostGIS D/R38·실제DB D/R각1, Native0a의 세 버전 전체/FID/스키마 조회 근거는 생산 범위로 보존한다. 실제 Admin 두 브라우저에서 한글 복합키 표시·수정 금지와 초안을 확인했으나 첫 저장 prepare503으로 추가 제품 결함을 발견했다. Rust 복구 조회가 빈 전체 대상 capability 대신 실제 명시 대상 집합을 검사하도록 수정했고, 독립 백엔드·계정/다이제스트·옛 세대·롤백 실패 회귀를 추가했다. Server Debug317/9 ignored·관련 Release5·엄격 Clippy 통과, 개발 실행 파일 빌드 pipeline47116 진행 중이며 실행b7에는 이 마지막 수정이 없어 실제 저장/충돌 합격은 아직 아니다. 초안·키·데이터·기존 성공 근거를 보존했고 도구 런타임 유실 후 같은 DB/실행 파일/Admin을 재빌드 없이 재개했다. 시험 지도는 스타일 없는 초기 구성에 기준 default_point.sld를 전용 이름으로 명시 등록했다. 전체 B/제품 미완료, 패키지·설치·배포·버전/태그·커푸 없음. 정본 resources/verification/postgis-composite-fids-20261102/checkpoint.json. 아래는 이전 후보 기록이다.

> 2026-11-06 현재 실행 경계: B-POSTGIS-UNICODE-IDENTIFIERS의 Rust Unicode 식별자 수정은 PostGIS Debug/Release38씩·최소권한 실제DB D/R각1 및 Native0a5445d3의 WFS 세 버전 전체/FID 조회·스키마 비교를 통과했다. 실제 쓰기에서 추가로 드러난 레거시 feature fid 속성 거부와 점이 포함된 레이어의 UseExisting 복합키 접두사 오류를 WFS 제품 코드에서 수정했고, 엄격 Clippy·WFS Debug/Release146씩 통과했다. 새 실행 파일 빌드 후 원래 요청/키로 실패한 쓰기만 재개하며 GeoServer 성공 응답은 원본 스크립트·키·응답 해시로 재사용한다. 현재 실행 Native0a에는 마지막 WFS 수정이 없으므로 현재 소스의 실제 쓰기 합격으로 주장하지 않는다. Admin 입력은 기존 산출물과 동일하고 정상 종료된 격리 Admin을 같은 계정·초안·작업 기록으로 재개했다. 한글 키의 실제 두 브라우저 편집은 남아 있다. 전역 REST Native470의 한정 인수와 기존 근거는 당시 생산 범위로 보존하며 전체 B/제품 완료가 아니다. 패키지·설치·운영 배포·버전/태그·커푸 없음. 정본 resources/verification/postgis-composite-fids-20261102/checkpoint.json. 아래 본문은 이전 후보의 역사적 기록이다.

> 2026-11-06 현재: 실행 Native470e5d32의 전역 레이어 REST 수정·삭제는 한정 DEV_VERIFIED다. Source Server Debug314/9 ignored·관련 Release6+4·엄격 Clippy·개발 빌드와 실제 Native86/고정 기준36요청·2회 재시작/옛토큰 차단·삭제 보존을 확인했고 원래5표/처리결과/미확정 Admin 요청/인증·복구 세대를 보존했다. 넓은 기본 네임스페이스·모호 대상 기준 비교/그룹 재귀 계약은 미검증으로 남긴다. 이어 B-POSTGIS-UNICODE-IDENTIFIERS의 실제 제품 소스를 수정 중이다. 고정 기준 한글 기본키2행 조회 성공과 Native 등록201 후 조회실패·동일 스키마 ASCII 대조 성공을 확인해, 기존 길이/SQL 안전 한계를 유지한 Unicode 식별자 허용과 실제DB 회귀를 추가했다. 현재 소스는 실행470과 다르며 새 단위 검증/실행 전 완료가 아니다. 전역 REST/기존 Admin 근거는 당시 생산 입력 범위로 보존한다. 패키지/설치/배포/버전/커푸 없음. 정본 resources/verification/postgis-composite-fids-20261102/checkpoint.json. 아래는 직전 후보의 기록이다.

> 2026-11-06 현재: Nativea02dbe98/소스 일치. 반환 FID와 다른 qualified FID가 원래 행을 조회·수정·삭제하던 공유 WFS 정규화를 수정했고 고정 저장 쿼리 Namespace 힌트의 대상 변경도 차단했다. 실제 고정 기준 조회31·쓰기12조건 일치, 정상 ID 편집/qualified ID0건·원래5표/기존 결과·완료·미확정 요청/인증·세대 보존. Server D308/9 ignored·WFS D/R143씩·Server 관련R45/2 ignored·엄격 Clippy·개발 빌드 통과. 서버 전용 한정 영수증을 연결했으며 전체 B/제품은 미완료다. 최신 정본 resources/verification/postgis-composite-fids-20261102/CURRENT.ko.md. 아래 기록은 당시 후보 범위다.

> 2026-11-06 현재: Native628931a0에서 WFS handle 상관관계·레거시 빈 삽입 결과·응답 한도 커밋 전 롤백 구현을 한정 DEV_VERIFIED로 확인했다. 실제 기준10조건과 Native32요청·원래 키의 결과 조회/재시도·재시작·소유자/조회 전용 권한·다섯 표와 기존 키/미확정 초안 보존이 확인됐다. Server Debug307/9 ignored·WFS D/R138씩·Server 관련 Release44/2 ignored·엄격 Clippy·개발 빌드 통과. Native23의 전체 회귀/GML/원시 URI 근거는 당시 생산 범위로 보존한다. 다음 실제 구현은 B-WFS-LEGACY-PAYLOAD-PARITY의 GetFeatureById 미발견 오류 계약이다. 전체 B/제품 완료가 아니다. 최신 정본: resources/verification/postgis-composite-fids-20261102/CURRENT.ko.md. 아래 날짜별 기록은 당시 후보 범위다.

> 2026-11-06 현재: Native23cae3f1의 Rust GML 축·CRS URI·BBOX·좌표 수정 결함을 해결하고 고정 GeoServer3.x와 동일 요청93조건의 값/HTTP 차이0을 확인했다. Debug1245/37 ignored·관련 Release179·파서 추출 D/R35씩·전체 엄격 Clippy·개발 빌드 및 입력/데이터 보존 근거를 연결했다. B 요구사항 감사·단계 종료 게이트가 남으며 전체 제품 완료는 아니다. 정본은 `resources/verification/postgis-composite-fids-20261102/CURRENT.ko.md`다. 아래 기록은 당시 후보 범위로 보존한다.

> 현재 추가 결함: 기본 WFS의 키 재사용이 이력 ID를 반환하던 연결을 수정했다. 명시적 이력 설정은 유지한다. 서버 관련 검증·새 실행 후보 확인 진행 중이며 Native06757efc와 현재 소스는 아직 다르다. 이전 통합 검사 runner30169는 입력 무효화로 중지하고 근거·캐시를 보존했다. 최신 재개 지점은 resources/verification/postgis-composite-fids-20261102/CURRENT.ko.md를 따른다.

> 현재 B-POSTGIS-COMPOSITE-FIDS: Native06757efc/Admin116gQLJfD4cUtxOR1GEHT. 서버 기록에서 미확정 피처 편집 복원·명시 재시도와 실제 중단/잠금/충돌/권한을 구현·확인했다. 추가로 고정 GeoServer와 다른 WFS1.1 빈 문자 키 거부를 수정해 실제 응답이 일치했다. 원래 데이터·키·초안·캐시·근거를 보존했다. 단계 통합 Debug/Release 검사 진행 중이며 전체 B/제품 완료는 아니다. 최신 정본: `resources/verification/postgis-composite-fids-20261102/CURRENT.ko.md`. 아래 날짜별 기록은 당시 범위다.

> 2026-11-03 현재 작업 정본: `resources/verification/postgis-composite-fids-20261102/CURRENT.ko.md`. 실제 두 브라우저의 기본키 노출 저장200·충돌412·권한403·본인 초안 재로그인 복구를 확인했고 조회 전용 UI 결함을 수정했다. 문자 FID·URI·생성/응답 복원 제품 변경의 관련 Debug215·엄격Clippy가 통과했으며 새 Native Release/실서버 검증은 진행 중이다. 아래 이전 후보의 최신/진행 표현은 당시 기록이다. 전체 기능/제품 완료가 아니다.

> 2026-11-03 최신 B-POSTGIS-COMPOSITE-FIDS 작업: PostGIS 기본키 노출을 Rust 공개 라우트·등록/수정 REST·Admin 마법사/수정 양식에 연결했다. 내부 키·FID와 공유 원자적 백엔드는 유지하고 숨긴 속성의 명시 조회/변경을 거부한다. 전체 workspace Debug1226(36 ignored)·실제DB 숨김/표시 별칭 CRUD/롤백·엄격Clippy·Admin390/lint/build 통과. 현재 Admin -4jRRdlHnMMGkHMEfYBdf에서 재로그인·선택값 새로고침 유지·밝은/어두운 표시를 확인했다. 관련 Release와 새 Native 개발 빌드는 진행 중(runner72848)이다. 실행 중 Native86f202a8은 직전 저장 경계 후보로 새 노출 설정 HTTP 합격을 대신하지 않는다. 현재 소스의 실제 REST 발행/편집과 원래 복합키 문자/URI·생성형식·남은 장애복구 인수는 미완료다. 전체 기능/제품 완료가 아니다. 정본: resources/verification/postgis-composite-fids-20261102/{checkpoint.json,PROGRESS.ko.md,browser-visibility-stage.json,visibility-debug-gate.json}. 아래 과거 후보의 현재/최신 표현은 당시 기록이다.

> 2026-11-03 현재 B-POSTGIS-COMPOSITE-FIDS: Native7042f226/AdminyslS7. 실제 복합키 생성·WFS1.1 기존ID·UUID 바인딩·생략 nullable 속성 NULL 처리·계산 열 보존 및 Admin 자동 키/저장 후 표 갱신을 구현했다. 고정 기준 삽입7조건은 생성 nonce를 제외한 의미 비교로 일치했다. 현재 Admin에서 실제 그리기→추가→수정→삭제와 표 갱신을 확인하고 원래3테이블 해시를 복원했다. PostGIS D/R34·실DB D/R각1·Server Debug304·workspace Clippy·개발빌드·Admin388/lint/build 및 명시한 재사용 근거를 확인했다. FID 문자/길이/정확한 생성 형식·PostGIS 키 노출 REST/Admin 연결과 나머지 장애 인수는 남아 있다. 전체 기능/제품 완료가 아니다. 정본: resources/verification/postgis-composite-fids-20261102/{checkpoint.json,PROGRESS.ko.md,identity-qualification.json,browser-identity-workflows.json}. 아래 이전 후보·진행형 문구는 당시 기록이다.

## 복합 기본키 제품 구현 진행 — 2026-11-03

**IN_PROGRESS · B-POSTGIS-COMPOSITE-FIDS**. 현재 작업은 실제 Rust PostGIS/WFS 및 Admin 편집 기능 확장이다. 기본키 전체 열 탐색·FID·모든 키를 사용하는 변경·롤백, 기본키 메타데이터와 큰 정수 초안 보존을 구현 중이다. 확장자 없는 REST 컬렉션 경로와 WFS2 FEATUREID 수정은 격리 Native7accb99b에서 실제 HTTP로 확인했다. 이후 발견한 numeric 정밀도 손실은 정확한 Decimal 타입·DB 읽기/쓰기·공개 조회·Admin 초안/저장 비교에 연결했다. 최소 권한 실제 DB Debug/Release 각1, 관련 Release209 및 추가 바인딩1, WFS Debug122와 Admin385건 범위·lint·격리 빌드가 통과했다. 이 Decimal 소스가 포함된 Native HTTP와 전체 정적 분석·공통 영향 회귀는 아직 필요하다. 등록의 기본키 노출 옵션, 문자/모호한 키 경계, 실제 두 브라우저 업무·중단 복구도 미완료다. 상세는 `resources/verification/postgis-composite-fids-20261102/PROGRESS.ko.md`와 `checkpoint.json`을 따른다. 과거 A 재검증부터 반복하거나 전체 제품/복합키 전체 업무 완료를 선언하지 않는다.

이전 단계에서는 실제 두 서버에 복합키3종을 발행해 조회했다. Server 라이브러리의 소켓/IdP 실패3건은 동일 바이너리로 허용된 격리 환경에서 재실행해 통과했다(통과284건 반복 없음). 당시 WFS Debug/Release121과4개 컴포넌트 Clippy는 Decimal 변경 전 범위다. 이전 후보 응답과 현재 소스의 컴포넌트 검증을 합쳐 전체 후보 합격으로 승격하지 않는다.

Decimal 작업의 workspace 전체 엄격 Clippy도 통과했다. 현재는 해당 소스의 Native 개발 빌드를 진행한다. 빌드 입력·원래 실패 요청·개별 검증 범위와 다음 재개 지점은 위 checkpoint에 기록하며, 아직 현재 Native HTTP·실제 브라우저 업무 완료를 선언하지 않는다.

## Native0.2.34 공통 계약 재검증과 진척 표시 정정 — 2026-11-02

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. 현재 실행 항목의 A는 공통 계약 재검증 영역입니다. 전체 제품이 A까지만 구현됐거나 B~F의 기능을 처음부터 개발해야 한다는 뜻이 아닙니다. 기존 지도·스타일·조회·편집·발행·SSO·복구·운영 진단의 구현·검증 이력을 보존합니다. 아래 과거 시점의 기록은 당시 후보의 결과이며, 이 머리글과 현재 생성 보고서가 최신 판정을 설명합니다.

기준 커밋83d67b75/0.2.34, Native **c43fd8904757a22d61e6c26b21e1cc56d9d3206d95fef67bb51c4685ca78a30f**, 격리 Admin **hSOqXfuOfDT_oE2wx7xuV**입니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9와 297JAR·15런처 입력을 확인했습니다. 같은 요청627조건 중597동일/기존 차이30이며 이전0.2.33 후보 대비 정규화 판정 변화0입니다. 공통168, 설정117/추가6, HIDE·CHALLENGE·MIXED126/추가6, 워크스페이스282, 레거시 기본XML6, XML 안전성9를 확인했습니다. 차이30은 WMTS 별칭16·엄격한 네임스페이스8·WCS AcceptFormats6으로 유지하고 B-OWS-DATA-MEDIA-PROFILES에 연결합니다. 누락된 기준 어댑터를 따라 동작을 제거하거나 안전 검사를 완화하지 않았습니다.

현재 Server/GeoPackage Debug412·Release412(각9 ignored)·엄격Clippy를 확인했습니다. 기존 Native 개발 실행 파일은 실제 산출물과 현재 소스 해시를 대조해 재사용했습니다. WFS/OWS134/134는 의존성 폐쇄·소스·도구·잠금 의존 그래프와 버전 메타데이터 차이를 확인해 재사용했습니다. Admin은 원본 앱과 분리한 소스 복사본에서380테스트·린트·새 webpack production 개발 빌드를 통과했습니다. 실제 격리 HTTP63건과 Chromium 응답 주입3건을 확인했으며 전체 두 브라우저 업무 인수로 확대하지 않습니다. 소유 프로세스 종료를 확인했습니다.

이미 현재0.2.34에서 성공한 PostGIS 기본키의 Debug28/Release28·실제 탐색1/1·WFS6쌍·익명3쌍 거부는 원래 입력·산출물 해시가 유지돼 반복하지 않았습니다. 보고 도구 수정은 판정 함수4개의 AST가 동일함을 확인하고 새 보고 회귀30건을 실행했습니다. 원래 영수증과26건 결과는 그대로 보존하고, 새 정책 연결 영수증에서 보고 입력 변경과 백엔드 근거 재사용을 명시했습니다. 이 재사용으로 연결 수명/TLS/쓰기 검증까지 합격 처리하지 않습니다.

보고 모델은 기존 구현 선언·보존된 한정 통과 기록·현재 후보 검증·실제 격차를 분리합니다. 221개 조사 항목과 생성 백로그332개는 미구현 기능 수나 완성률이 아닙니다. 원천에 선언된 상태 집계는 {'implemented-scoped-dev-verified': 12, 'confirmed-baseline-gap': 1, 'implemented-scoped': 11, 'needs-analysis': 13, 'not_implemented': 1, 'verification_pending': 1, 'partial': 1}이며, 보존된 한정 통과 기록은23개입니다. 이 숫자 역시 전체 기능 완료 수가 아닙니다. 계약 범위 미분해와 미구현을 구분하며 현재 근거 무효화가 과거 구현 취소로 표시되지 않게 했습니다. 설명은 docs/compatibility/PROGRESS_SEMANTICS.ko.md에 연결했습니다.

새 애플리케이션 결함은 관찰되지 않았습니다. 변경은 검증·진척 보고 도구와 문서이며 사용자용 기능 변경이 없어 기존 출시 원고를 보존했습니다. 실제 미구현·부분 구현·호환 차이와 확장/community·성능/내구성·외부 인수의 잔여 범위를 전체 계약별로 확정해야 합니다. 현재 표의 미분해 항목을 전부 미구현으로 계산하지 않습니다. 전체 제품 완료, 전체 지도/스키마/GML 동등성, 전체 Admin 업무, 다른OS와 공식QA는 선언하지 않습니다.

다음 의존성 실행 지점은 **A-FILE-PRIMARY-KEY-VISIBILITY**입니다. 기존 변경·운영 데이터·샘플·초안·복구 키·유효한 과거 근거·캐시는 보존했습니다. 패키지·설치·운영 배포·버전/태그 변경·커푸는 수행하지 않았습니다.

근거: resources/verification/reference3-v034-current-20261102/{RESULT.ko.md,summary.json,candidate-delta.json,progress-policy-proof.json,checkpoint.json,final-audit.json}.

## Native0.2.34 PostGIS 기본키 검증과 검증 범위 수정 — 2026-11-02

**SCOPED_POSTGIS_PRIMARY_KEY_CURRENT_REVALIDATED · A-POSTGIS-PRIMARY-KEY-DISCOVERY**. 기준 커밋e30ba9f6/0.2.34와 현재 Native **c43fd8904757a22d61e6c26b21e1cc56d9d3206d95fef67bb51c4685ca78a30f**를 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처와 비교했습니다. 다른 세션의0.2.34 버전 변경은 보존하고, 버전 입력이 달라진 Server 개발 빌드만 기존 target/release-gate 캐시로 수행했습니다. 패키지·설치·운영 배포·버전/태그 변경·커푸는 하지 않았습니다.

중지된 기존 테스트 PostGIS의 control 상태·4771파일 해시·심볼릭 링크 부재를 확인하고 새 private 경로·별도 포트에 복사했습니다. TLS 테스트 인증서도 private 복사본으로 분리했습니다. 원래 클러스터는 시작하거나 변경하지 않았습니다. 복사본의 원래 DB와 Debug fixture는 이름 변경으로 보존하고, 새 테스트 DB에서 비관리자 store_app 역할의 실제 기본키 자동 탐색·INCLUDE 제외·복합키/키 없음 거부·단일 행 수정·FID 안정성·롤백을 Debug/Release 각1건 확인했습니다. 원본·현재 fixture의 행 해시를 대조했습니다.

현재 PostGIS 컴포넌트 Debug28/Release28·엄격Clippy를 통과했습니다. 기본 실행의17 ignored 중 해당 기본키 회귀1건은 각 모드에서 별도 실행했고, 나머지16건의 TLS/연결수명 등 opt-in 조건은 이번 합격으로 올리지 않았습니다. 실제 Native/GeoServer의 WFS1.0·1.1·2.0 전체/FID 조회6쌍에서 ID·전체 속성·기하·건수·선택 메타데이터/CRS가 같았습니다. 익명3쌍은 모두401이며 피처가 노출되지 않았습니다. HTTP18요청과 기준 REST설정4요청을 구분했고, PK1열/INCLUDE2열·일반 역할·전후 행 동일과 소유 프로세스 종료를 확인했습니다.

로드맵 검증 도구가 서버 전용 단위에도 Admin3게이트를 강제하고, 입력이 이미 달라진 과거 산출물 전체를 반복 검사하던 문제를 수정했습니다. 기본 server-admin 계약은 유지하며, 명시적인 server-only 프로필은 백엔드 경로·컴포넌트 게이트·사유·동일한 영수증 프로필을 요구합니다. 앱/UI 경로와 미등록 프로필은 거부합니다. 입력 불일치는 산출물 재사용을 승인하지 않고 즉시 무효화하며, 현재 입력이면 산출물 해시를 계속 검사합니다. 기존21+새5=26회귀가 통과했습니다. 이 단위는 Admin 테스트·빌드·UI 성공을 선언하지 않습니다.

공유 캐시의 다른 빌드 잠금 오류32는 보존하고 잠금을 강제로 풀지 않은 채 실패 지점만 재개했습니다. PostgreSQL 진단의 CP949 출력 처리도 검증 스크립트에만 반영했습니다. 새로운 애플리케이션 결함은0건이며 내부 검증 정책만 수정했으므로 사용자용 출시 항목을 만들지 않고 기존 원고를 유지했습니다. 0.2.33 공통13계약은 해당 후보의 역사적 근거로 보존하며0.2.34에 자동 승격하지 않았습니다.

복합키 전체FID·스키마/GML·연결 중단/TLS/취소·WFS 쓰기/잠금/복구·Admin 전체 업무·다른OS·공식QA·전체제품 완료는 별도입니다. 다음 생성 실행 지점은 **A-REFERENCE3-REVALIDATION**입니다.

근거: resources/verification/postgis-primary-current-20261102/{RESULT.ko.md,summary.json,results.json,discovery-gates.json,pg-proof.json,tool-fix.json,checkpoint.json,final-audit.json}.

## Native0.2.33 공통 계약 재검증 — 2026-11-02

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. 기준 커밋0bdacd3a, 현재 Native **5053c9943ddc2c5def86f03332da5ec243d5b42be9cab82b78ed4b726be6462f**와 Admin 빌드 **XXGcFCLXho2-y8djC-kei**를 격리 환경에서 확인했습니다. 별도 세션이 올린0.2.33의 기존 소스·설치 산출물은 보존했습니다. 기존에 컴파일된 Native는 소스 커밋·현재 Rust 입력·실제 산출물 SHA를 확인해 복사 후 사용했으며, 이 작업에서는 패키지·설치·운영 배포·버전/태그·커푸를 수행하지 않았습니다.

고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처 입력을 유지했습니다. 실제 기준 서버로627조건을 비교해597동일/기존 차이30을 유지했고 이전29dc 후보 대비 요청·정규화 판정 변화는0입니다. 공통168·설정117/추가6·카탈로그 HIDE/CHALLENGE/MIXED126/추가6·워크스페이스282·레거시 기본XML6·XML/권한 안전성9를 확인했습니다. 원시 응답과 판정 범위를 구분하며30차이를 새 합격으로 바꾸지 않았습니다. 기존 차이는 WMTS 별칭16·엄격한 네임스페이스 바인딩8·WCS AcceptFormats6으로 분리해 known-differences.json과 B-OWS-DATA-MEDIA-PROFILES에 연결했습니다. 기준 서버의 누락된 어댑터를 따라 지원 별칭을 없애거나 Native의 URI 안전 검사를 완화하지 않습니다.

버전 입력이 달라진 현재 GeoPackage/Server의 Debug412/Release412(각9 ignored)·엄격Clippy를 새로 실행했습니다. WFS/OWS134/134는 GeoPackage가 없는 의존성 폐쇄·소스·도구·잠금파일의 동일 의존 그래프와 버전 메타데이터 차이를 대조해 재사용했습니다. Admin은 원본 앱을 수정하지 않는 artifacts/build 소스 복사본에서380테스트·린트·새 production 개발 빌드를 통과했고, 실제 격리 HTTP63건과 Chromium의 과대 응답·오류 본문·이전 연결 응답 주입3건을 통과했습니다. 전체 화면 업무·설치 인수나 모든 브라우저 합격을 뜻하지 않습니다.

중간 실행의 누락된 고정 probe와 격리 Turbopack junction 제한·검증 래퍼 구문 오류는 근거를 보존하고 실패한 게이트만 재개했습니다. Debug의 소켓 권한10013/로컬JWKS 실패3건은 실제 루프백 권한에서 정확한3건만 재검증해 통과했고, 같은 현재 소스에서 이미 통과한282건을 보존한 채 건너뛰어진 나머지 대상부터 실행했습니다. 통과한 검증은 반복하지 않았습니다. 종료된 검증기에서 남은 소유 Native1개는 전용 실행 파일 절대 경로·부모 종료를 확인해 중지했습니다. 소유 서버·브라우저를 모두 종료했고 기존 소스·샘플·운영 데이터·초안·복구 키·컴파일 캐시·역사적 근거를 보존했습니다. 새 제품 결함/제품 코드 변경은0건이며 사용자용 변경 사항은 추가하지 않았고 기존 출시 원고를 유지했습니다.

현재 공통13단위의 제한 범위 근거를 연결했습니다. PostGIS 조회/연결수명/쓰기, 전체XSD/GML/지도 표현, 전체 Admin 업무, extension/community·다른OS·공식QA·전체제품 완료는 별도입니다. 다음 실행 지점은 생성된 실제 의존성 순서의 **A-POSTGIS-PRIMARY-KEY-DISCOVERY**입니다.

근거: resources/verification/reference3-primary-schema-current-20261102/{RESULT.ko.md,summary.json,candidate-version-transition.json,candidate-delta.json,native-gate-reuse.json,admin-build.json,checkpoint.json,final-audit.json}.

## GeoPackage 공개 기본키 XSD 수정 — 2026-11-02

**SCOPED_FILE_PRIMARY_KEY_SCHEMA_DEV_VERIFIED · A-FILE-PRIMARY-KEY-VISIBILITY**. HEAD57116a3d/0.2.32의 기존 변경을 보존하고 Native29dc 후보에서 노출한 fid가 필수·비-null로 선언되는 차이를 실제 고정 GeoServer3.x 응답으로 확인했습니다. 고정 기준은3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처이며 버전을 바꾸지 않았습니다.

GeoPackage 공개 스키마는 원본의 AUTOINCREMENT 자동 생성과 명시적 NOT NULL 선언을 함께 따릅니다. 자동 생성 키 또는 INTEGER PRIMARY KEY만 선언한 키는 long/minOccurs0/maxOccurs1/nillable true, 자동 생성이 아닌 명시적 NOT NULL 키는 long/minOccurs1/maxOccurs1/nillable false로 맞췄습니다. 내부 물리 스키마의 기본키 비-null 제약·실제 FID·원본 파일은 바꾸지 않습니다. 공개 디스크립터만 조정하며 원본 버전 고정·취소·읽기 전용·2GiB/8파일 제한을 유지합니다.

GeoPackage/Server Debug412·Release412(각9 ignored), 엄격 Clippy·형식·개발 Release 빌드가 현재 소스로 통과했습니다. 중간 구현의410/린트는 명시적 NOT NULL 오라클 확인 후 무효화했으며 현재 소스의 성공처럼 합치지 않았습니다. 무효화된 소유 Release 작업만 중단하고 캐시를 보존해 최초 무효화 지점부터 재개했습니다. 최종 개발 후보는 **79783ada8c454225b6978bbc11bbb3ebd082a9f6b5526343a92fa4b310589523**입니다. 이전29dc 실행 파일과 모든 실패/중간/정상 근거를 보존했습니다.

실제 두 서버에서 WFS1.0·1.1·2.0 조회42쌍 일치, 기본키 전체 선언을 포함한 XSD54응답을 확인했습니다. 명시적 false→true→false→true/재시작, 설정 항목이 없는 기본값, NOT NULL 유무·AUTOINCREMENT·비어 있는 자동 생성 테이블을 구분했습니다. 조회 사용자403·잘못된 불리언400 이후 값/카탈로그 버전 불변을5단계에서 확인했습니다. 원본 GeoPackage와 각 검증 복사본의 전후 SHA가 동일하고 소유 서버는 모두 종료됐습니다. 새로운 스키마 동작은 사용자 안내 및 기존 내용을 보존한25언어 출시 원고에 반영했습니다.

추가 선언 프로필은 생성 GeoPackage의 WAL을 체크포인트·닫기 후 같은 본체 SHA로 복사하고, 빈 테이블에도 두 서버에 같은 유효 경계값을 지정했습니다. 본체만 복사한 초기 실패와 기본 역전 경계값의 가져오기 거부는 fixture-corrections.json에 보존했습니다. 역전 경계값을 그대로 가져오는 호환성은 C-LOCAL-VECTOR-ADMIN-WORKFLOW의 별도 미검증 항목이며 이번 기본키 계약 통과로 승인하지 않습니다.

일반 속성의 순서·정수 폭·구체적인 geometry XSD 타입 차이는 여전히 존재하며 B-LOCAL-VECTOR-TYPES-ENCODINGS에 근거와 함께 연결했습니다. 기존 V2의 필드 이름/타입/순서는 이전 검증 원본과8조건이 같았지만, 이를 전체 스키마/GML 동등성으로 보고하지 않습니다. Admin380/린트/빌드·도구21은 불변 입력·산출물 해시로 재사용했으며 전체 UI/쓰기·운영·다른 OS·공식QA·제품 전체 완료는 별도입니다.

근거: resources/verification/file-primary-native29dc-20261102/{RESULT.ko.md,confirmed-pk-schema-defect.json,reference-pk-declarations.json,summary.json,final-runtime-final.json,final-schema-differences.json,checkpoint.json,final-audit.json}. 현재 소스에 맞춰 생성 로드맵을 갱신한 다음 실행 지점은 **A-REFERENCE3-REVALIDATION**입니다. 패키지·설치·운영 배포·버전/태그·커푸는 하지 않았습니다.

## Native29dc PostGIS 조회 연속 재검증 — 2026-11-02

**SCOPED_POSTGIS_PRIMARY_KEY_CURRENT_REVALIDATED · A-POSTGIS-PRIMARY-KEY-DISCOVERY**. 기준 HEAD57116a3/0.2.32·현재 Native29dcff7b의 소스/실행파일, 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처 입력을 확인했습니다. 소유 격리 PostGIS 경로/마커/빈 포트를 확인한 뒤 기존 fixture를 비관리자 store_app 역할로 조회하고 새 격리 GeoServer와 비교했습니다. 운영 DB/데이터는 연결하거나 수정하지 않았습니다.

WFS1.0/1.1/2.0 전체/FID 조회6쌍에서 ID·전체 속성·기하·건수·조회 메타데이터/CRS가 일치했습니다. 익명3쌍은 모두401이며 피처가 노출되지 않았습니다. 실제 HTTP18요청과 기준 REST준비4요청을 구분했습니다. 기본키1열/INCLUDE2열·관리 권한 없음·전후 행 해시 동일을 확인하고 소유 Native/GeoServer/PostGIS를 종료했습니다.

새 결함/제품 소스 변경이 없어 직전 현재 Server/API/로컬442/442(각9ignored)와 WFS/OWS134/134(미실행0)·Clippy/Format/개발 실행파일과 현재 동일 입력의 공통 계약·Admin380/린트/빌드를 해시로 재사용했습니다. 로컬 원본 보호의25언어 사용자 원고를 보존했습니다. 과거 정본2687개·샘플·기존 변경·데이터·복구 키·캐시도 유지했습니다. 공통13개+로컬 원본 보호1개+이번 PostGIS 조회1개를 포함해 현재 제한 범위 바인딩은15개이며 제품 완성률이 아닙니다.

복합키/키 없는 관계 전체FID·WFS2 FEATUREID별칭·전체스키마/GML·PostGIS 연결 중단/TLS/취소·쓰기/잠금/롤백/복구·전체UI·확장/community·공식QA/전체제품 완료는 별도입니다. 이전 후보의 전체 검증을 새 후보에 자동 승격하지 않았습니다. 다음 생성 항목은 **A-FILE-PRIMARY-KEY-VISIBILITY**이며 단계별 추가 승인 없이 이어갈 대상으로 기록합니다. 패키지/설치/운영배포·버전/태그·커푸는 하지 않았습니다.

근거: resources/verification/postgis-primary-native29dc-20261102/{RESULT.ko.md,results.json,pg-proof.json,reuse-binding.json,checkpoint.json,final-audit.json}.

## Native29dc 공통 계약 재검증 — 2026-11-02

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. HEAD57116a3d/0.2.32의 기존 변경과 로컬 벡터 원본 보호 후보 Native29dcff7bd56e를 소스·실행 파일 SHA로 고정했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처 및 원본 트리 동등성을 확인하고 격리된 Server·Admin·GeoServer에서 공통 계약을 재검증했습니다. 운영 서버·DB는 사용하지 않았습니다.

OWS627쌍597일치/기존30차이·이전 Native0784 대비 정규화 판정 변화0, XML/권한/무변경 안전9·공통168·버전설정117+추가6·공개모드126+추가6·워크스페이스282·레거시 기본 XML6·Admin HTTP63/실제 Chromium 응답 주입3을 확인했습니다. 동일 입력의 고정 오라클과 실제 새 고정 서버 응답의 범위를 분리했습니다. 완전한 XML/값/지도 동등성이나 전체 Admin 인수를 뜻하지 않습니다.

현재 소스·산출물 해시가 같은 Server/API/로컬 저장소 Debug442/Release442(각9 ignored)·엄격린트·형식·개발 실행 파일을 재사용했습니다. WFS/OWS는 datastore API 전이 입력이 달라 과거 테스트를 승격하지 않고 Debug134/Release134·엄격린트를 새로 실행했습니다. Debug 증분 캐시의 하드링크 실패는 컴파일러의 복사 대체 경고로 보존했으며 테스트 실패나 코드 경고로 바꾸어 보고하지 않습니다. Admin380/린트/빌드·도구21은 입력·로그·산출물 해시로 재사용했습니다. 새 제품 결함은 관찰되지 않아 사용자용25언어 변경 사항을 보존하고 불필요한 제품 수정·재빌드를 하지 않았습니다.

현재 후보의 공통13개 계약 바인딩을 갱신했습니다. 유효한 제한 범위 단위14개는 제품 완성률이 아닙니다. 과거 근거 해시와 기존 소스·데이터·샘플·초안/복구 키·캐시를 보존했으며 모든 소유 서버·브라우저가 종료되었습니다. 로컬 원본 보호의2GiB/8파일 한도·추가 쓰기/복구/UI/플랫폼 한계는 이전 근거에 유지합니다. 현재 후보 PostGIS 기본키/연결/쓰기 검증·전체 UI·확장/community·공식QA/제품 전체 완료는 별도입니다.

다음 생성 실행 항목은 **A-POSTGIS-PRIMARY-KEY-DISCOVERY**입니다. 패키지·설치·운영 배포·버전/태그·커푸는 하지 않았습니다.

근거: resources/verification/reference3-local-vector-current-20261102/{RESULT.ko.md,summary.json,native-gate-reuse.json,candidate-delta.json,checkpoint.json,final-audit.json}.

## 로컬 벡터 원본 세대·조회 보호 — 2026-11-02

**SCOPED_LOCAL_VECTOR_SOURCE_LIFECYCLE_DEV_VERIFIED · A-LOCAL-VECTOR-SOURCE-LIFECYCLE**. 기준 HEAD57116a3d/0.2.32의 기존 변경을 유지하고 새 Native29dcff7bd56e를 개발 빌드했습니다. 수정 전 Native0784에서는 GeoPackage 원본 스키마 변경 후에도 이전 스키마의 조회가 성공하고 PRJ 변경이 감지되지 않는 문제를 실제 격리 HTTP로 재현했습니다. 운영 연결·데이터는 사용하지 않았습니다.

Shapefile(SHP/DBF/SHX/PRJ/선택 CPG)와 GeoPackage(DB/WAL/저널)는 제한된 비공개 불변 복사본에서 스키마·인덱스·행을 함께 읽습니다. 원본 경로/실제 파일 ID·크기/수정 시각·존재 여부·SHA-256을 검사해, 원본이 바뀌면 이전 인스턴스의 스키마/쿼리를 거부합니다. 기존 작은 CPG/PRJ 제한은 복사 전에 적용합니다. 내용 검사는 실행기 밖에서64KiB 단위로 취소를 확인하며, 연결 종료·SQL VM 취소와 마지막 복사본 참조 해제를 처리합니다. 원본에 쓰지 않습니다.

Debug442/Release442(각9 ignored), 적용4패키지 엄격 Clippy·cfg(test) 변경 대상 재린트·Format·개발 Release 빌드가 통과했습니다. 실제 HTTP에서 DescribeFeatureType이 이전 카탈로그 XSD를 반환하는 추가 결함을 수정하고, 서버302건은 Debug/Release에서 다시 검증했습니다. 바뀌지 않은 API·로컬 저장소140건은 입력·의존성·기존 결과를 확인해 재사용했습니다. 잘못된 RTree 선언을 허용하거나 값/기하/행 수 검증을 약화하지 않고, 기존 인스턴스 거부→재열기 후 원래 검증을 수행하도록 테스트를 조정했습니다. Debug 샘플 등록은 원본 SHA 검사가 포함된 비최적화 실행에서 단독42.61초/408을 기록해 해당 정확성 fixture만120초로 분리했고, 제품과 Release의30초 제한·모든 원래 검증은 유지했습니다. 나머지284건은 테스트 함수 외 바이트 일치로 유지하고 실패한 한 건과 미실행 대상을 재개했습니다. 초기 소켓 권한·408·테스트 조정 오류와 로그도 보존했습니다.

고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처를 확인하고 새 루프백 두 서버로 검증했습니다. WFS1.0/1.1/2.0 정상/재열기 피처30쌍 일치·변경 후 스키마/조회54요청 차단·조회 사용자 재읽기403·명시적 재읽기·연결 종료 후 정상 응답을 확인했습니다. 데이터 디렉터리 프로필에서 중단 후 재시작3쌍을 추가했으며, 이미 성공한9쌍/12차단은 그대로 이어받았습니다. 영속 프로필6쌍/12차단·재읽기503은 별도 근거로 보존합니다. 열린 Windows 파일은 MoveFileEx가 아닌 ReplaceFileW+원본 백업으로 교체했습니다. 바이트가 같은 SHP/DBF/SHX/PRJ 교체, CPG 추가/제거, SHX 누락과 GPKG 스키마 변경을 포함합니다. 커밋된 WAL/체크포인트·수정 시각을 복구한 동크기 변경·파일 ID·취소·복사본 수명은 Rust에서 검증했습니다. GeoServer의 원본 교체 중 오류 상태와 완전 동등하다는 주장은 하지 않습니다. Native는 과거 메타데이터와 새 파일의 결합을 거부하는 보호 정책을 적용합니다.

사용자 변경 사항25언어와 운영 가이드를 반영했습니다. Admin380/린트/빌드·로드맵 도구21은 현재 입력/로그/산출물 해시로 재사용했으며 새 전체 브라우저 업무 인수는 하지 않았습니다. 샘플 원본과 역사 근거2,432개·기존 변경·초안/복구 키·캐시를 보존하고 소유 두 서버를 종료했습니다. 이전 후보의 전체 성공을 새 후보에 자동 승격하지 않습니다.

범위는 정규화된 로컬 벡터 경로·스토어당8파일/2GiB입니다. 논리적 백업 묶음의 일관성, 상위 별칭/마운트 전환, 프로세스 강제 종료 후 자동 임시 회수, 전체 SQL 취소 지연 SLO, 전체 파일 쓰기·Admin·래스터·다른 OS·전체 제품·공식 QA는 미완료입니다. 다음 생성 실행 항목은 **A-REFERENCE3-REVALIDATION**입니다. 패키지·설치·업그레이드·운영 배포·버전/태그·커푸는 하지 않았습니다.

근거: resources/verification/local-vector-source-20261102/{RESULT.ko.md,summary.json,contract-map.json,after-results.json,schema-debug-gate.json,schema-release-gate.json,gate-reuse.json,checkpoint.json,final-audit.json}.

## Native0784 PostGIS 조회 연속 재검증 — 2026-11-01

**SCOPED_POSTGIS_PRIMARY_KEY_CURRENT_REVALIDATED · A-POSTGIS-PRIMARY-KEY-DISCOVERY**. 기준 HEAD57116a3/0.2.32·현재 Native07848394의 소스/실행파일, 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처 입력을 확인했습니다. 소유 격리 PostGIS 경로/마커/빈 포트를 확인한 뒤 기존 fixture를 비관리자 store_app 역할로 조회하고 새 격리 GeoServer와 비교했습니다. 운영 DB/데이터는 연결하거나 수정하지 않았습니다.

WFS1.0/1.1/2.0 전체/FID 조회6쌍에서 ID·전체 속성·기하·건수·조회 메타데이터/CRS가 일치했습니다. 익명3쌍은 모두401이며 피처가 노출되지 않았습니다. 실제 HTTP18요청과 기준 REST준비4요청을 구분했습니다. 기본키1열/INCLUDE2열·관리 권한 없음·전후 행 해시 동일을 확인하고 소유 Native/GeoServer/PostGIS를 종료했습니다.

새 결함/제품 소스 변경이 없어 직전 현재468/468(각439새실행+REST29재사용, 각12ignored)·Clippy/Format/개발 실행파일과 변경 없는 WFS/OGC 전이 입력/실행파일·Admin380/린트/빌드를 해시로 재사용했습니다. GeoPackage 수정의25언어 사용자 원고를 보존했습니다. 과거 정본2379개·샘플·기존 변경·데이터·복구 키·캐시도 유지했습니다. 공통13개+로컬 기본키1개+이번 PostGIS 조회를 포함해 현재 제한 범위 바인딩은15개이며 제품 완성률이 아닙니다.

복합키/키 없는 관계 전체FID·WFS2 FEATUREID별칭·전체스키마/GML·PostGIS 연결 중단/TLS/취소·쓰기/잠금/롤백/복구·전체UI·확장/community·공식QA/전체제품 완료는 별도입니다. 이전 후보의 전체 검증을 새 후보에 자동 승격하지 않았습니다. 다음 생성 항목은 **A-LOCAL-VECTOR-SOURCE-LIFECYCLE**이며 단계별 추가 승인 없이 이어갈 대상으로 기록합니다. 패키지/설치/운영배포·버전/태그·커푸는 하지 않았습니다.

근거: resources/verification/postgis-primary-native0784-20261101/{RESULT.ko.md,results.json,pg-proof.json,reuse-binding.json,checkpoint.json,final-audit.json}.

## Native0784 공통 계약 연속 재검증 — 2026-11-01

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. 기준 HEAD57116a3/0.2.32의 GeoPackage 수정 후보 Native07848394를 실제 소스/산출물 해시로 고정했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처 입력을 다시 확인하고 새 소유 Server·Admin·GeoServer에서 실행했습니다. 이전 Native0098 기록을 새 바이너리의 HTTP 근거로 바꾸지 않았습니다.

실제 OWS627쌍597일치/기존30차이·이전 후보 대비 정규화 판정 변화0, XML/권한/무변경 안전9·공통168·버전설정117+추가6·공개모드126+추가6·워크스페이스282·레거시 기본 XML6·현재 후보 Admin HTTP63/실제 Chromium 응답 주입3을 확인했습니다. 모든 요청의 완전한 XML/값/렌더링 동등성 또는 전체 Admin 업무 인수를 뜻하지 않습니다. 불변 고정 오라클 응답과 실제 새 고정 서버 응답의 사용 범위를 기록했습니다.

직전 수정의 현재 구성 요소468/468(각439 새 실행+REST29 재사용, 각12 ignored)·Clippy/Format/개발 Release 빌드를 재사용했습니다. WFS/OGC는 두 패키지의 전체 전이 의존 소스·Cargo/툴체인 입력과 기존 Debug/Release 테스트 실행파일4개가 동일함을 확인했습니다. Admin380/린트/빌드·도구21도 해시 검증 후 재사용했습니다. 입력 변화 없는 앱 재컴파일·통과 그룹 반복은 하지 않았습니다.

초기 common/configured 실패는 복사 준비에서 누락된 오라클 ZIP2계열을 정확한 원본 해시로 복구하고 해당 그룹만 재개했습니다. Admin은 직접 fixture 설정 파일 교체 중 Windows EPERM으로 한 차례 실패했으며 실패 상태/로그를 보존한 별도 격리 재실행은 통과했습니다. 일시적 경합의 원인은 확정하지 않았고 기존 파일을 삭제하는 우회·무근거 제품 변경은 하지 않았습니다. 새 제품 회귀는 확인되지 않았습니다.

현재 후보 공통13개 계약 바인딩을 갱신했습니다. 현재 유효한 제한 범위 단위는14개이며 제품 완성률이 아닙니다. 로컬 벡터 기본키 수정 근거와 과거 정본2,267개·기존 변경·운영 데이터·샘플·초안/복구 키·캐시를 보존했습니다. 모든 소유 프로세스가 종료됐습니다. 현재 후보 PostGIS 조회/연결/쓰기·전체 UI·확장/community·필수 외부 인수는 남아 있습니다. 생성 로드맵의 다음 항목은 **A-POSTGIS-PRIMARY-KEY-DISCOVERY**이며 연속 실행 대상으로 유지합니다. 패키지·설치·운영 배포·버전/태그·커푸는 하지 않았습니다.

근거: resources/verification/reference3-vector-current-20261101/{RESULT.ko.md,summary.json,native-gate-reuse.json,candidate-delta.json,checkpoint.json,final-audit.json}.

## 로컬 벡터 저장소 계약 검토·기본키 노출 수정 — 2026-11-01

**SCOPED_LOCAL_PRIMARY_KEYS_DEV_VERIFIED · ASSESS-STORE-002 / A-FILE-PRIMARY-KEY-VISIBILITY**. 기준 HEAD57116a3/0.2.32에서 새 Native07848394를 개발 빌드했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처 해시를 확인하고, 원본 Java5개 및 고정 GeoTools JAR과 로컬 벡터 계약8묶음을 Rust·API·근거에 연결했습니다. GeoTools 외부 Java 소스까지 조사했다는 주장은 하지 않습니다.

GeoPackage의 `Expose primary keys=false`를 무시하고 fid를 일반 속성으로 노출하던 결함을 수정했습니다. XML 가져오기·카탈로그 저장·REST의 명시적 bool 변경·공개 스키마·WFS 결과를 연결하고 내부 피처 ID는 유지합니다. 격리 두 서버에서 WFS1.0/1.1/2.0 FID12쌍 동일·스키마8건·조회 사용자 쓰기 거부/잘못된 bool 무변경4단계·재시작 후 설정 유지·원본 GPKG3개 동일 해시를 확인했습니다.

영향 구성 요소 Debug/Release 각각439건 새 통과+본문 코드 동일 REST29건 해시 재사용으로 제한 범위468/468(각12 ignored), 적용6패키지 엄격 Clippy·후속 GPKG 테스트 린트·Format·Release 실행파일 빌드가 통과했습니다. Admin380/린트/기존 운영 빌드와 로드맵 도구21건은 현재 입력/산출물/로그 해시로 재사용했으며 새 브라우저 인수는 하지 않았습니다. 사용자 변경 사항25언어·설정 가이드를 반영했습니다.

27쌍 후속 탐색에서12쌍 정확 일치, 도로6쌍 좌표 소수 정밀도 차이, Shapefile/GeoPackage 정렬9조건 미지원을 분리했습니다. HTTP200 XML 예외를 성공으로 계산하지 않습니다. 이전 탐색의 잘못된 대문자 정렬 속성3건은 별도 음성 조건으로 보존했습니다. 파일 교체/스키마/취소·정렬/형식·쓰기·Admin 업무·일관 복원은6개 후속 항목과 기존 OWS 미디어 항목으로 남겼습니다. 로컬 어댑터의 읽기 전용 상태와 전체 제품 미완료를 유지합니다.

과거 정본2,195개·기존 변경·운영 데이터·샘플·복구 키·캐시를 보존하고 소유 두 서버를 종료했습니다. 이전 Native0098 WFS3묶음은 그 후보의 역사 근거입니다. 새 소스로 인해 과거 전체 후보 receipt가 무효화된 경우 재사용으로 승격하지 않습니다. 현재 생성 순서의 다음 항목은 **A-REFERENCE3-REVALIDATION**이며 추가 단계 승인을 기다리지 않고 이어갑니다. 패키지·설치·운영 배포·버전/태그·커푸는 하지 않았습니다.

근거: resources/verification/store002-20261101/{RESULT.ko.md,summary.json,assess-store-002-review.json,a-file-primary-key-visibility-receipt.json,raw-manifest.json,checkpoint.json,final-audit.json}.

## Native0098 WFS 라우팅 쓰기 연속 검증 — 2026-11-01

**SCOPED_ROUTED_WRITE_CURRENT_REVALIDATED · A-WFS-ROUTED-WRITE-PROFILES**. 기준 커밋57116a3/0.2.32·현재 Native0098e374와 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 실제 입력·산출물 해시로 확인했습니다. 소유 PostGIS 경로/마커·빈 포트를 확인하고 새 전용 DB/역할·카탈로그·루프백 Server/GeoServer에서 검증했습니다. 두 서버 각각 라우팅198사례·실DB FID18/HTTP조회18·소유권33·중단복구17조건을 검증했습니다. 정상/제한된 원자성·혼합 저장소·잠금 해제와 실패 시 무변경을 구분하고 기존 오류 응답 차이는 보존했습니다.

비관리자 DB 역할은 feature/sequence/lock DML만 허용하고 schema CREATE·DB/역할 생성·관리 권한은 거부합니다. DB DDL은 검증 소유자가 별도 적용했습니다. 최종 feature lock/변경 permit0·기존 discovery fixture불변·소유 프로세스 종료를 확인했습니다. 기존 Native 공통436/436·린트/Format/Release 실행파일·Admin380/린트/빌드와 현재 제한 범위 PostGIS 생명주기2/2+재사용 구성 요소34/34는 실제 소스/로그/산출물 해시로 재사용했습니다. 과거 PostGIS50/50 전체를 이번 후보 합격으로 승격하지 않습니다.

새 제품 결함이 확인되지 않아 제품 소스와25언어 next 원고를 유지했습니다. 과거 정본2116개·샘플242·기존 변경·데이터·초안/복구 키·캐시를 보존했습니다. 원시 lock capability는 private 원본에 보존하고 공개 응답/ZIP에는 대체 표기를 사용했습니다. 권한 오류·lock locator·XML/미디어 계약 차이와 전체 확장/community·성능/내구성·독립 QA·전체 제품 완료는 남아 있습니다. 현재 제한 범위 바인딩은20개, 다음 생성 항목은 **ASSESS-STORE-002**입니다. 단계별 추가 지시를 기다리지 않고 이 순서로 이어갑니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 수행하지 않았습니다.

근거: resources/verification/wfs-routed-native0098-20261101/{RESULT.ko.md,summary.json,gate-reuse.json,raw-evidence-manifest.json,checkpoint.json,final-audit.json}.

## Native0098 WFS 레거시 쓰기 연속 검증 — 2026-11-01

**SCOPED_LEGACY_WRITE_CURRENT_REVALIDATED · A-WFS-LEGACY-WRITE-PROFILES**. 기준 커밋57116a3/0.2.32·현재 Native0098e374와 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 실제 입력·산출물 해시로 확인했습니다. 소유 PostGIS 경로/마커·빈 포트를 확인하고 새 전용 DB/역할·카탈로그·루프백 Server/GeoServer에서 검증했습니다. 두 서버 각각 WFS1.0/1.1 matrix108·Capabilities12·geometry/FID10·소유권/원자성24·잠금 소유자 commit16, 두 서버 SQL CHECK 롤백12건을 통과했습니다. 선택 판정60일치/기존 권한 오류 응답48차이를 보존했습니다.

비관리자 DB 역할은 feature/sequence/lock DML만 허용하고 schema CREATE·DB/역할 생성·관리 권한은 거부합니다. DB DDL은 검증 소유자가 별도 적용했습니다. 최종 feature lock/변경 permit0·기존 discovery fixture불변·소유 프로세스 종료를 확인했습니다. 기존 Native 공통436/436·린트/Format/Release 실행파일·Admin380/린트/빌드와 현재 제한 범위 PostGIS 생명주기2/2+재사용 구성 요소34/34는 실제 소스/로그/산출물 해시로 재사용했습니다. 과거 PostGIS50/50 전체를 이번 후보 합격으로 승격하지 않습니다.

새 제품 결함이 확인되지 않아 제품 소스와25언어 next 원고를 유지했습니다. 과거 정본2011개·샘플242·기존 변경·데이터·초안/복구 키·캐시를 보존했습니다. 원시 lock capability는 private 원본에 보존하고 공개 응답/ZIP에는 대체 표기를 사용했습니다. 권한 오류·lock locator·XML/미디어 계약 차이와 전체 확장/community·성능/내구성·독립 QA·전체 제품 완료는 남아 있습니다. 현재 제한 범위 바인딩은19개, 다음 생성 항목은 **A-WFS-ROUTED-WRITE-PROFILES**입니다. 단계별 추가 지시를 기다리지 않고 이 순서로 이어갑니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 수행하지 않았습니다.

근거: resources/verification/wfs-legacy-native0098-20261101/{RESULT.ko.md,summary.json,gate-reuse.json,raw-evidence-manifest.json,checkpoint.json,final-audit.json}.

## Native0098 WFS 전역 서비스 수준 연속 검증 — 2026-11-01

**SCOPED_WFS2_GLOBAL_LEVELS_CURRENT_REVALIDATED · A-WFS-GLOBAL-SERVICE-LEVELS**. 기준 커밋57116a3/0.2.32·현재 Native0098e374와 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 실제 입력·산출물 해시로 확인했습니다. 소유 PostGIS 경로/마커·빈 포트를 확인하고 새 전용 DB/역할·카탈로그·루프백 Server/GeoServer에서 검증했습니다. 두 서버 각각96사례·선택 판정68일치/기존28차이, 실제 SQL CHECK 롤백6건·정규 XML설정6건·조회 사용자 사전조회·재시작/전역상속6조건·동시60요청을 통과했습니다. BASIC·TRANSACTIONAL·COMPLETE의 광고/실제 DML/잠금 동작과 설정 보존을 확인했습니다.

비관리자 DB 역할은 feature/sequence/lock DML만 허용하고 schema CREATE·DB/역할 생성·관리 권한은 거부합니다. DB DDL은 검증 소유자가 별도 적용했습니다. 최종 feature lock/변경 permit0·기존 discovery fixture불변·소유 프로세스 종료를 확인했습니다. 기존 Native 공통436/436·린트/Format/Release 실행파일·Admin380/린트/빌드와 현재 제한 범위 PostGIS 생명주기2/2+재사용 구성 요소34/34는 실제 소스/로그/산출물 해시로 재사용했습니다. 과거 PostGIS50/50 전체를 이번 후보 합격으로 승격하지 않습니다.

새 제품 결함이 확인되지 않아 제품 소스와25언어 next 원고를 유지했습니다. 과거 정본1937개·샘플242·기존 변경·데이터·초안/복구 키·캐시를 보존했습니다. 원시 lock capability는 private 원본에 보존하고 공개 응답/ZIP에는 대체 표기를 사용했습니다. 권한 오류·lock locator·XML/미디어 계약 차이와 전체 확장/community·성능/내구성·독립 QA·전체 제품 완료는 남아 있습니다. 현재 제한 범위 바인딩은18개, 다음 생성 항목은 **A-WFS-LEGACY-WRITE-PROFILES**입니다. 단계별 추가 지시를 기다리지 않고 이 순서로 이어갑니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 수행하지 않았습니다.

근거: resources/verification/wfs-global-native0098-20261101/{RESULT.ko.md,summary.json,gate-reuse.json,raw-evidence-manifest.json,checkpoint.json,final-audit.json}.

## Native0098 GeoTIFF 픽셀 기준 재검증 — 2026-11-01

**SCOPED_GEOTIFF_ANCHOR_CURRENT_REVALIDATED · A-GEOTIFF-PIXEL-ANCHOR**. 기준 커밋ed9f575/0.2.32의 Native0098e374를 소스·실행파일 해시 확인 후 그대로 사용했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9와 실제 WAR·297 JAR·런처 입력/클래스를 확인했습니다. 새 격리 카탈로그/루프백 Server·GeoServer에서 기존 검증 TIFF4종을 원본 바이트·해시 그대로 복사해 비교했고 운영 서버/데이터·원본 샘플은 변경하지 않았습니다.

Area·Point·Point와 같은 경계의 Area·NaN fixture를 사용해 지도8쌍의 RGB/알파 차이0, GetFeatureInfo24쌍의 피처 값 일치, WCS2 값8쌍/실제 셀 경계8쌍 일치를 확인했습니다. 원본 TIFF4개의 raster type·scale/tiepoint·실제 셀 경계가 기준 카탈로그와 일치합니다. Point의 중심 tiepoint126/38은0.25도 셀의 반 픽셀0.125도를 보정해 외곽125.875/38.125가 되며 같은 외곽 Area와 양쪽 렌더링도 같습니다. 이전 후보의 선택 GFI와 변화0입니다. 서비스 HTTP80요청은 양쪽에서 새로 실행했고 과거 응답은 재사용하지 않았습니다.

같은 소스/의존성/툴체인·실제 로그/산출물 해시로 현재 GeoTIFF/COG 구성 요소28/28·린트/Format·Native 공통436/436(각 ignored8)·Clippy·Format·Release 실행파일과 Admin380/린트/빌드를 재사용했습니다. 과거18/18 전체 HTTP receipt의 후보 해시를 바꾸어 승격하지 않았습니다. 새 제품 결함·회귀가 없어 실행 소스와25언어 사용자 변경 사항 원고는 유지했습니다. 기준 WCS2의 GDAL_NODATA 정수형 문자열0.0 경고는 진단으로 보존하고 전체 NoData/태그 메타데이터 동등성으로 계산하지 않았습니다.

과거 정본1897개·원본/샘플242·기존 변경·초안/복구 키·캐시·이전 실행파일·검증 원본을 보존했고 소유 Native/GeoServer를 종료했습니다. 현재 제한 범위 바인딩은17개입니다. 생성된 다음 실행 단위는 **A-WFS-GLOBAL-SERVICE-LEVELS**입니다. 회전/일반 affine·넓은 CRS/포맷·전체 coverage payload/태그·WCS1 어댑터·community COG 설정/UI·전체 제품/공식 QA는 미완료입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/geotiff-anchor-native0098-20261101/{RESULT.ko.md,summary.json,differential-analysis.json,current-results.json,current-wcs2.json,component-reuse.json,raw-evidence-manifest.json,checkpoint.json,final-audit.json}.

## Native0098 PostGIS 연결 생명주기 재검증 — 2026-11-01

**SCOPED_POSTGIS_LIFECYCLE_CURRENT_REVALIDATED · A-POSTGIS-CONNECTION-LIFECYCLE**. 기준 커밋6a1aeca/0.2.32의 Native0098e374와 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 확인했습니다. 실제 WAR·297 JAR·런처 입력/클래스와 Native 소스·실행파일 해시를 확인했고 새 루프백 PostGIS와 두 GeoServer 사본에서 검증했습니다. 기존/운영 DB·원본 샘플·OS 신뢰 저장소는 변경하지 않았습니다.

새 DB에서 연결 획득 취소·메타데이터 세션 단절2건을 Debug/Release 각각 통과했습니다. 별도로 Native/고정 JDBC TLS8쌍·JDBC 무응답 인증/TLS 제한 시간2조건·실제 HTTP25건(DB 중단·재시작·연결 종료14,Native TLS5,GeoServer TLS6)을 통과했습니다. 정상 재조회 값 일치, CA/호스트 거부·인증서 교체·잘못된 CA 뒤 같은 프로세스 복구, 비관리자 life_app 역할과 전후 행 해시 동일성을 확인했습니다. Native 연결 종료 취소와 GeoServer 관찰 결과/소요 시간은 구분해 기록했습니다.

변경 없는 PostGIS 의존성 입력·툴체인/lock·실제 로그 해시로 구성 요소34/34와 린트/Format을 재사용했습니다. 현재 Native 공통436/436(각 ignored8)·Clippy·Format·Release 실행파일과 Admin380/린트/빌드도 입력·로그·산출물 해시로 재사용했습니다. TLS8과 새 환경 의존 생명주기2/2는 새로 실행했습니다. 이전36/36 전체를 새 실행으로 계산하지 않았고 과거 PG50/50·전체 쓰기/복구/UI 검증을 승격하지 않았습니다. Java 검증 도우미의 텍스트 복사 줄바꿈으로 초기 해시가 달라져 원본 바이트를 복원했고 기존 클래스·JDBC 해시가 맞아 재컴파일하지 않았습니다. 기존 양성 JDBC 로그인5초·Native TLS연결2초·무응답 JDBC로그인1초 예산을 유지했습니다.

새 제품 결함/회귀가 없어 제품 소스와25언어 사용자 변경 사항 원고는 유지했습니다. 과거 정본1774개·원본/샘플242·기존 변경·초안/복구 키·캐시·이전 실행파일을 보존했습니다. 검증 인증서를 원래 검증용 인증서로 복원하고 소유 Native·두 GeoServer·PostGIS를 종료했습니다. 현재 제한 범위 바인딩은16개입니다. 생성된 다음 실행 단위는 **A-GEOTIFF-PIXEL-ANCHOR**입니다.

GeoTools 연결 제한은 풀 대기이고 Native는 전체 연결/초기화 제한이라는 차이, JDBC require와 Native 검증 TLS의 차이, DB 장애의 HTTP 상태/XML, 풀 reload와 새 연결 CA 적용 정책 차이는 남아 있습니다. 풀 동등성·DDL 자동 재발견·전체 WFS 쓰기/복구/UI·확장/community·전체 제품·공식 QA는 미완료입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/postgis-lifecycle-native0098-20261101/{RESULT.ko.md,summary.json,native-gates-final.json,component-reuse.json,candidate-http-results.json,tls-results.json,reference-timeouts.json,checkpoint.json,final-audit.json}.

## Native0098 PostGIS 기본키·WFS 조회 재검증 — 2026-11-01

**SCOPED_POSTGIS_PRIMARY_KEY_CURRENT_REVALIDATED · A-POSTGIS-PRIMARY-KEY-DISCOVERY**. 기준 커밋b966eb8/0.2.32의 Native0098e374를 소스·실행파일 해시 확인 후 그대로 사용했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9와 실제 WAR·297 JAR·런처 입력/클래스를 확인했습니다. 소유 PostGIS의 절대 경로·마커·종료 기록·빈 포트를 확인한 뒤 기존 검증 전용 fixture를 조회했고 GeoServer는 새 격리 data_dir에서 실행했습니다. 운영 연결·데이터는 사용하지 않았습니다.

WFS1.0·1.1·2.0 전체/FID 조회6조건에서 피처 ID·전체 속성·좌표·건수와 선택한 조회 메타데이터/CRS가 일치했습니다. 버전별 익명3조건은 양쪽401이며 피처 데이터가 노출되지 않았습니다. 실제 WFS HTTP18요청과 GeoServer REST준비4요청을 구분합니다. 기본키1열·INCLUDE2열과 비관리자 store_app 역할을 확인했고 전후 행 해시는 동일합니다. 이전 Native38의 선택된 피처/메타데이터/상태와 변화0이며 소유 Native·GeoServer·PostGIS를 모두 종료했습니다.

새 제품 결함·회귀가 없어 실행 소스와25언어 사용자 변경 사항 원고는 유지했습니다. 동일 입력의 현재 Native Debug436/Release436(각 ignored8)·Clippy·Format·Release 실행파일과 Admin380/린트/프로덕션 빌드는 실제 소스·로그·산출물 해시로 재사용했습니다. 통과한 검증을 다시 컴파일하거나 반복 실행하지 않았습니다. 공통13개·COG1개와 이번 기본키 계약을 포함한 현재 제한 범위 바인딩은15개입니다.

과거 정본1721개·원본/샘플242·기존 변경·초안/복구 키·캐시·이전 실행파일·검증 fixture를 보존했습니다. PostGIS 연결 생명주기·전체 쓰기/잠금/롤백/복구·삭제 전체UI·과거 PixelIsPoint 전체HTTP를 이번 합격으로 승격하지 않았습니다. 복합키/키 없는 관계의 전체 FID 지원, WFS2 FEATUREID 별칭, 전체 JSON/XML/GML 스키마·인증 challenge/오류 본문 동등성·확장/community·전체 제품·공식 QA는 미완료입니다. 생성된 다음 실행 단위는 **A-POSTGIS-CONNECTION-LIFECYCLE**입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/postgis-primary-native0098-20261101/{RESULT.ko.md,summary.json,results.json,pg-proof.json,candidate-delta.json,reuse-binding.json,checkpoint.json,final-audit.json}.

## Native0098 공통 계약 재검증 — 2026-11-01

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. 기준 커밋cde8a9c/0.2.32의 Native0098e374를 재빌드하지 않고 실제 소스·실행파일 해시로 확인했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9와 WAR·297 JAR·런처 입력을 확인하고 격리 Server·Admin·GeoServer에서 검증했습니다. 운영 서버·데이터는 변경하지 않았습니다.

실제 OWS627쌍은597일치·기존30차이이며 이전 후보 대비 선택 요청·정규화 판정 변화는0입니다. XML/권한/무변경 안전9·공통168·설정117+추가6·HIDE/CHALLENGE/MIXED126+추가6·워크스페이스282·레거시 기본 XML6·현재 후보 Admin HTTP63/응답 주입 Chromium3을 확인했습니다. 새 제품 회귀는 확인되지 않았고30차이는 그대로 남아 있습니다. 전체 XML/스키마/렌더링 동등성으로 확대하지 않습니다.

Native Server/WFS/OGC-common Debug436/Release436(각 ignored8)·Clippy·Format을 통과했습니다. Release 첫 컴파일의 LLVM 메모리 부족 로그를 보존하고 동시 컴파일을2에서1로 줄여 Release부터 재개했으며 성공 Debug를 반복하지 않았습니다. Release 소켓 제한/IdP 조회 실패3건은 원 로그와 성공298건을 보존한 뒤 격리 루프백 접근이 가능한 환경에서 해당3건과 미실행 WFS118건·Server 바이너리17건만 재개했습니다. 동일 입력의 Native Release 실행파일·COG 구성 요소28/28·Admin380/린트/프로덕션 빌드와 도구21은 실제 입력·산출물 해시로 재사용했습니다. 사용자 영향 소스 변경이 없어25언어 next 원고를 보존했습니다.

과거 정본1601개·원본/샘플242·기존 변경·초안/복구 키·캐시를 보존했고 소유 검증 프로세스는 종료했습니다. 새 공통13개와 기존 COG 계약을 포함한 현재 제한 범위 바인딩은14개입니다. PostGIS 연결 생명주기·전체/FID6·WFS쓰기/잠금/롤백·삭제 전체UI와 과거 PixelIsPoint 전체 HTTP 검증을 이번 후보 합격으로 승격하지 않았습니다. 전체 제품·확장/community·독립 QA는 미완료입니다. 생성된 다음 실행 단위는 **A-POSTGIS-PRIMARY-KEY-DISCOVERY**입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/reference3-cog-current-20261101/{RESULT.ko.md,summary.json,native-gates-final.json,prior-current-comparison.json,raw-evidence-manifest.json,checkpoint.json,final-audit.json}.

## COG 원본 버전 고정과 취소 보호 — 2026-11-01

**SCOPED_COG_SOURCE_IDENTITY_DEV_VERIFIED · A-COG-SOURCE-IDENTITY**. 기준 커밋e995cd2/0.2.32에서 원격 COG 읽기의 길이만 확인하던 결함과 메타데이터/데이터 재열기 사이 원본 버전 미연결, 실패 요청 미계수, 진행 중 I/O 취소 공백을 수정했습니다. 새 개발 Native 후보는0098e374이며 이전38a1ac1c 실행파일은 보존했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9 기준과 실제 WAR·297 JAR·런처 입력은 유지했습니다.

강한 ETag·원본 길이·선택적 Last-Modified를 저장소/clone/재열기에 고정하고 이후 범위에 If-Match를 보냅니다. 원본 교체·검증자 변경·누락/weak ETag·잘못된 상태/범위/길이·인코딩 응답은 차단합니다. 실패한 시도도 요청 예산에 포함하고 자동 재시도와 실패 reader의 캐시 재사용을 막습니다. 원본이 달라지면 메타데이터와 래스터 모두 거부하며 명시적으로 새 저장소를 열어야 합니다. 기존 HTTPS·모든 DNS 주소 공개 여부 검사·주소 고정·프록시/리다이렉트 금지·크기/캐시/요청 상한은 유지했습니다.

실제 loopback HTTP fault server와 RasterStore 메타데이터/데이터 API로 Debug28/Release28·Clippy/Format을 통과했고 Server 개발 Release 빌드도 완료했습니다. 4종 원본 변경·11종 잘못된 응답·헤더/본문 취소와 저장소 재사용, 동일 길이 TIFF의 새 위치/픽셀을 확인했습니다. cfg(test)에만 기존 테스트 접근을 유지했고 production API는 private HTTPS를 요청 전 거부했습니다. OS DNS blocking 호출은 백그라운드에서 마칠 수 있으나 호출자는 제한/취소 뒤 기다리지 않으며 취소된 조회는 HTTP를 시작하지 못합니다. 실제 OS resolver hang을 주입한 검증으로 확대하지 않습니다.

컴파일 인자 누락·Windows 테스트 socket의 nonblocking 상속/정리 panic·HTTP client/runtime 수명·린트·줄바꿈 실패 기록을 보존했습니다. 테스트 socket을 명시적으로 blocking 처리했고 client는 실제 요청의 runtime 안에서 생성합니다. 형식 단계의 CRLF/LF만 바뀐 입력은 정규화 해시로 확인해 성공한28/28·Clippy를 재사용하고 실패 Format/미실행 빌드부터 재개했습니다. 변경 없는 Admin380/린트/빌드는 입력/산출물 해시로 재사용했습니다. 사용자 원고25언어에 강한 ETag 필수·원본 변경 거부·취소 처리를 추가하고 이전 항목을 보존했습니다.

과거 정본1562개·원본/샘플242·기존 변경·초안/복구 키·캐시·이전 Native·운영 데이터를 보존했습니다. 이번 runtime 검증은 COG 어댑터의 실제 HTTP/디코더/API 범위입니다. 새 Native의 전체 Server·Admin·GeoServer 공통 계약이나 두 브라우저·원격 COG plugin/settings/auth 동등성으로 승격하지 않았습니다. 진정한 원본 window I/O·넓은 래스터 메타데이터/보간·Admin/생명주기·확장/community·전체 제품/공식 QA는 미완료입니다. 실제 생성된 다음 항목은 **A-REFERENCE3-REVALIDATION**입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/cog-source-identity-20261101/{RESULT.ko.md,summary.json,gates-final.json,artifact.json,raw-evidence-manifest.json,checkpoint.json}.

## Native38 PostGIS 연결 생명주기 재검증 — 2026-11-01

**SCOPED_POSTGIS_LIFECYCLE_CURRENT_REVALIDATED · A-POSTGIS-CONNECTION-LIFECYCLE**. 기준 커밋82d685e/0.2.32의 Native38a1ac1c와 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 검증했습니다. 원본 트리·297 JAR·런처15입력/클래스와 Native 입력·산출물 해시를 확인했고 새 루프백 PostGIS와 두 GeoServer 사본만 사용했습니다. 기존/운영 DB·원본 샘플·OS 신뢰 저장소는 변경하지 않았습니다.

전송/저장소 구성 요소34건과 연결 획득 취소·메타데이터 세션 단절2건이 Debug/Release 각각36건 통과했습니다. 별도로 Native/고정 JDBC TLS8쌍, JDBC 무응답 인증/TLS 제한 시간2조건과 실제 HTTP25건(DB 중단·재시작·연결 종료14,Native TLS5,GeoServer TLS6)이 통과했습니다. 정상 재조회 값이 일치했고 신뢰/호스트 거부·인증서 교체·잘못된 CA 후 같은 프로세스 복구와 전후 행 해시 동일성을 확인했습니다. Native의 연결 종료 취소와 GeoServer 관찰 결과·소요 시간을 별도로 기록했습니다.

TLS 양성 JDBC 대조의2초 로그인 예산에서08001/2265ms 실패를 보존했습니다. 진단 대조는2초/5초 모두 성공했고 양성 대조 예산만5초로 조정해 TLS 실패 단계부터 재개했습니다. 이를 제품 결함이나 TLS 거부 성공으로 계산하지 않았고 Native2초·무응답 JDBC1초 제한과 통과한 검증은 유지했습니다.

새 제품 결함/회귀가 없어 실행 소스와25언어 사용자 변경 사항 원고는 유지했습니다. 변경 없는 Native 공통436/436·Clippy·Format·Release 실행파일과 Admin380/린트/빌드를 실제 해시로 재사용했습니다. PostGIS Clippy/Format은 변경 없는 지역 의존성 입력과 원본 로그 해시로 재사용했습니다. GeoTIFF2파일 변경은 이 의존성 범위 밖입니다. 기존 PostGIS50/50이나 쓰기/잠금/복구 전체를 이번36/36과 합쳐 현재 합격으로 승계하지 않습니다.

과거 정본1443개·원본/샘플242·초안/복구 키·캐시·이전 실행파일을 보존했습니다. 소유 Native·두 GeoServer·PostGIS를 종료했고 근거를 새 receipt에 연결했습니다. GeoTools 풀 대기와 Native 전체 연결 제한, JDBC require와 Native 검증 TLS, DB 오류 상태/XML, 풀 reload와 새 연결 CA 적용 방식의 차이는 유지합니다. 풀 동등성·DDL 자동 재발견·전체 WFS 쓰기/복구/UI·확장/community·전체 제품/공식 QA는 미완료입니다. 다음 실행 단위는 **A-COG-SOURCE-IDENTITY**입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/postgis-lifecycle-native38-20261101/{RESULT.ko.md,summary.json,native-gates-final.json,candidate-http-results.json,tls-results.json,reference-timeouts.json,checkpoint.json}.

## Native38 PostGIS 기본키·WFS 조회 재검증 — 2026-11-01

**SCOPED_POSTGIS_PRIMARY_KEY_CURRENT_REVALIDATED · A-POSTGIS-PRIMARY-KEY-DISCOVERY**. 기준 커밋215d77b/0.2.32의 Native38a1ac1c를 소스·산출물 해시 확인 후 그대로 사용했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9의 코어 트리·297 JAR·런처15입력/클래스를 확인하고 새 격리 data_dir에서 실행했습니다. 기존 소유 PostGIS의 실제 경로·마커·종료 기록·빈 포트를 확인한 뒤 검증 전용 fixture를 조회했으며 운영 연결은 사용하지 않았습니다.

WFS1.0·1.1·2.0의 전체/FID 조회6조건에서 피처 ID·전체 속성·좌표·건수와 제공된 조회 메타데이터/CRS가 일치했습니다. 버전별 익명 요청3조건은 양쪽401이고 피처 데이터가 노출되지 않았습니다. 실제 WFS HTTP18요청이며 새 GeoServer 카탈로그의 REST준비4요청과 구분합니다. 기본키1열과 INCLUDE2열의 실제 인덱스, 비관리자 store_app 역할을 확인했고 검증 전후 행 해시가 동일했습니다. 소유 Native·GeoServer·PostGIS는 모두 종료했습니다.

제품 코드에서 새 결함·회귀는 확인되지 않았으므로 실행 소스와25언어 릴리스 노트를 변경하지 않았습니다. 변경 없는 현재 후보의 Native Debug436/Release436(각 ignored8)·Clippy·Format·Release 실행파일과 Admin380/린트/프로덕션 빌드는 실제 입력·로그·산출물 해시를 검증해 재사용했습니다. 과거 PostGIS50/50·연결 생명주기·실제 쓰기/잠금/롤백/복구·전체 UI 인수를 현재 후보 합격으로 승계하지 않았습니다.

이번 기본키 receipt를 새 근거에 연결했고 기존 공통13개와 PixelIsPoint 계약을 유지해 현재 제한 범위 바인딩은15개입니다. 과거 정본1391개·원본/샘플242·기존 변경·초안/복구 키·캐시·이전 실행파일·DB fixture를 보존했습니다. 다음 생성 순서는 **A-POSTGIS-CONNECTION-LIFECYCLE**입니다. 복합키/키 없는 관계의 전체 FID 지원, WFS2 FEATUREID별칭, 전체 JSON/XML/GML 스키마·인증 challenge·오류 본문 동등성과 확장/community·전체 제품·공식 QA는 미완료입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/postgis-primary-native38-20261101/{RESULT.ko.md,summary.json,results.json,pg-proof.json,reuse-binding.json,checkpoint.json}.

## Native38 공통 계약 재검증 — 2026-11-01

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. 기준 커밋3c59b99/0.2.32의 소스와 Native38a1ac1c를 그대로 사용했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9의 코어 트리·297 JAR·런처15입력/클래스를 재확인하고 새 data_dir/격리 상태에서 실행했습니다. 운영 서버/데이터는 변경하지 않았습니다.

실제627쌍은597일치/기존30차이이며, 이전 후보 대비 선택 요청·판정 변화는0입니다. 전체 XML/스키마/지도 동등성으로 확대하지 않습니다. XML/권한/무변경 안전9·공통168·설정117+추가6·HIDE/CHALLENGE/MIXED126+추가6·워크스페이스282·레거시 XML 기본 설정6·같은 후보의 Admin HTTP63/응답 주입 Chromium3이 통과했습니다. 새로운 제품 회귀는 확인되지 않았고 기존30차이는 B단계 미디어/정상 데이터 프로파일 등 잔여 범위로 보존했습니다.

GeoTIFF 의존성 변경으로 무효화된 공통 구성 요소(Server/WFS/OGC)의 Debug436/Release436(각 ignored8)·Clippy·Format을 새로 통과했습니다. Native38 Release 실행파일은 실제 SHA/입력 동일성을 검증해 재사용했고 재빌드하지 않았습니다. 변경 없는 Admin380/린트/빌드(Jra2X8), GeoTIFF18/18와 로드맵 도구21검사도 원본 로그·입력·산출물 해시를 확인해 재사용했습니다. 실제 도구는 Rust1.99.1/Node24.22.2이며 SDK 세부 버전을 이전 기록에서 복사해 현재 사실로 주장하지 않았습니다.

입력 감사에서 비교 JSON8개가 원본과 공백 정규화본의 바이트 차이로 구분되지 않던 준비 문제를 확인했습니다. 기존 정규화 장부의 원문/검토 SHA와 JSON 의미가 같음을 확인해 새 작업 사본만 정확한 원문으로 복원한 뒤 실패한 입력 감사부터 재개했습니다. 이전 근거 파일은 변경하지 않았습니다. 사용자 영향 소스 변경이 없어 기존25언어 릴리스 노트도 그대로 보존했습니다.

현재 공통13개 receipt를 새 후보에 연결하고 유효한 PixelIsPoint 계약을 유지해14개 제한 범위 단위가 바인딩됐습니다. 실제 PostGIS 연결 생명주기/기본키 WFS6·쓰기/잠금/롤백·전체 연결 삭제 UI 인수는 이번에 실행하지 않았으므로 이전 후보 결과를 승계하지 않았습니다. 다음 생성 순서는 A-POSTGIS-PRIMARY-KEY-DISCOVERY입니다. COG 원본 일관성·원본 창 단위 I/O·설정/인증, 확장/community와 전체 제품/공식 QA는 여전히 미완료입니다.

과거 정본1277개·원본/샘플242·기존 변경·초안/복구 키·캐시·실행파일을 보존하고 모든 소유 Native/Admin/브라우저/GeoServer를 종료했습니다. PostGIS·패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/reference3-raster-current-20261101/{RESULT.ko.md,summary.json,gate-records.json,component-gate-reuse.json,checkpoint.json}.

## GeoTIFF·COG 계약 검토와 PixelIsPoint 수정 — 2026-11-01

**ASSESS-STORE-003 · SCOPED_GEOTIFF_ANCHOR_DEV_VERIFIED**. 기준 커밋441bb28/0.2.32의 미커밋 후보이며 새 Native38a1ac1c를 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9와 대조했습니다. 원본 Java7파일·Rust·REST/OWS·Admin·검증/미검증 범위를9계약 묶음으로 연결했습니다. STORE-003 전체는 부분 구현입니다.

확인한 제품 결함은 PixelIsPoint의 sample-centre tiepoint를 cell-edge 경계로 바꾸지 않아 발생한 반 픽셀 지리참조 오류입니다. 기본/PixelIsArea를 유지하고 Point를 보정했으며, 0이 아닌 raster tiepoint와 동등한 Area/Point 데이터의 nearest/bilinear/grid 값도 검증했습니다. 실제 HTTP에서 Point32×24의576픽셀 차이가0, 값 조회 불일치5조건이0, WCS2 유효 경계 불일치2조건이0이 됐습니다. 지도 RGB/알파8쌍·GFI 값24쌍·WCS2 원시 값8쌍/경계8쌍은 일치했으며, 변경 없는 기준 응답40개를 바이트/입력 해시 확인 후 재사용했습니다. 전체 PNG/XML/TIFF 메타데이터 바이트 동등성 주장은 아닙니다.

변경 구성 요소 GeoTIFF Debug18/Release18·Clippy와 Server Release 개발 빌드가 통과했습니다. 최초 Debug14성공을 유지하고 loopback 제한 실패2건만 권한 환경에서 재검사한 뒤 미실행 통합/문서 검사부터 이어갔습니다. 변경 없는 Admin380/린트/빌드는 실제 입력·산출물 해시로 재사용했고 새 브라우저 인수로 승격하지 않았습니다. 새 전체 Native 공통 검증은 별도이며 이전 후보 receipt를 새 후보에 맞춰 해시만 바꾸지 않았습니다.

COG는 HTTPS/public-DNS/redirect/proxy 제한과 기존 실제 범위 디코드 검사를 유지했지만 전체 호환이 아닙니다. 현재 선택한 전체 이미지/overview를 읽은 뒤 창을 자르며, 진정한 원본 window I/O와 범위 간 entity identity 고정은 미완료입니다. 고정 런타임에는 ImageIO COG JAR만 있고 community CogSettings/입력 변환기는 없어 설정·인증·클라우드 계약은 실행 비교하지 않았습니다. 넓은 GeoTIFF 메타데이터/CRS/NoData/압축·보간, COG 원본 일관성/설정, 실제 Admin 업무와 원본 생명주기를 명시적 백로그로 남겼습니다. WCS1.0 adapter/식별자 진단도 성공으로 계산하지 않았습니다.

호환성 표는 생성기와 고정 커밋 POM/REST 입력에서 재생성했습니다.221개 ID와 core97/extension57/future67을 유지하고 미해결 버전 placeholder를 동일한3.1.0-SNAPSHOT으로 해소했습니다. 기존 생성기의 canonical tastegeo- crate 접두사와 로드맵 단계 판정 불일치를 수정해 Python회귀21건을 통과했습니다.25언어 사용자 변경 사항을 추가하고 이전 노트를 보존했습니다.

과거 정본1202개·원본/샘플242·초안/복구 키·기존 변경과 이전 실행파일을 보존했습니다. 기존 샘플 TIFF29개는 Point 타입이 아니지만 이를 과거 지도 전체 재검증으로 계산하지 않습니다. 모든 소유 Native2개·GeoServer를 종료했으며 PostGIS/운영 서버는 실행·변경하지 않았습니다. 새 소스 후보의 다음 게이트는 A-REFERENCE3-REVALIDATION입니다. A단계/전체 제품/공식 QA는 미완료이며 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/store003-20261101/{RESULT.ko.md,contract-map.json,assess-store-003-review.json,summary.json,differential-analysis.json,checkpoint.json}.

## 현재 후보의 혼합·다중 저장소 WFS 쓰기 검증 — 2026-11-01

**SCOPED_ROUTED_WRITE_CURRENT_REVALIDATED · A-WFS-ROUTED-WRITE-PROFILES**. 커밋9f2f83a/0.2.32의 Native5f130f7c와 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 사용했습니다. 새 전용 PostGIS DB 두 개·공유 백엔드 두 저장소·SELECT 전용 저장소와 원본 샘플의 사본에서 WFS1.0/1.1/2.0의 실제 대상 선택·CRUD·잠금·해제·권한·커밋·롤백198조건/제품이 통과했습니다. 여섯 스키마의 실제 앱 권한을 확인했고, reader의 정상 조회 성공을 별도로 확인했습니다.

선택 응답은117일치/81차이입니다. 권한 오류 형식72·독립 DB 쓰기 사전 거부3·기존 WFS 오류 형식6이며 완전한 응답 동등성은 아닙니다. 같은 백엔드 두 저장소의 원자성을 확인했고, Native의 독립 DB 변경 요청은 첫 쓰기 전에 거부됐습니다. GeoServer는 독립 DB 양쪽을 변경할 수 있지만 Native에 분산 커밋을 구현했다고 표시하지 않습니다. 응답 FID와 대상 DB18쌍 및 같은FID HTTP조회18건, 두 쓰기 계정의 잠금 소유권33조건도 통과했습니다. 타 계정 잠금 해제에 대한 Native의 보호는 유지했습니다.

현재 복구 안전성17조건을 확인했습니다. 유일한 쓰기 백엔드에서는 데이터/처리 결과 원자성, 동일 키 재시도·조회, 응답 유실·프로세스 재시작, 실패 후 원래 키 재사용과 타 계정 조회 차단이 유지됐습니다. 여러 독립 쓰기 백엔드의 execute/lookup/generation은 키를 나누거나 임의의 DB로 실행하지 않고 차단했습니다. 이는 기존 키 안전성 검증이며 다중 DB 복구·복원 조정 구현 완료가 아닙니다. 과거 원본 키의 역사 근거를 새 후보 실행으로 바꿔 쓰지 않았습니다.

새 제품 실행 소스 결함은 발견되지 않았습니다. 준비 스크립트의 SQL 문자열 구문과 기준 서버 준비 대기만 수정했으며, 완료된 업무 게이트는 반복하지 않았습니다. Rust/TS·25언어 사용자 릴리스 원고를 보존하고 Native Debug436/Release436(각 ignored8), PostGIS50/50, Admin380/린트/빌드의 입력·로그·산출물 해시를 확인해 재사용했습니다. 이전 공통13·생명주기·기본키·전역 수준·레거시 receipt도 유지했습니다.

역사 정본1123개·원본·샘플242·초안/복구 키·캐시·기존 변경을 보존했습니다. 이전 기본키 fixture 데이터 해시는 유지됐고, 실제 쓰기는 새 시험 DB 두 개에만 발생했습니다. feature 잠금/변경 permit0을 확인한 뒤 소유 Native3개·GeoServer·PostGIS를 종료했습니다. 다음 생성 로드맵 항목은 ASSESS-STORE-003(GeoTIFF·COG 계약 검토)입니다. 전체 A단계·제품·외부 QA 인수 완료는 아니며 패키지·설치·운영 배포·버전/태그·커밋/푸시는 수행하지 않았습니다.

근거: resources/verification/wfs-routed-current-20261101/{RESULT.ko.md,summary.json,checkpoint.json,followup-profiles.json}.

## 현재 후보의 WFS 레거시 쓰기 검증 — 2026-11-01

**SCOPED_LEGACY_WRITE_CURRENT_REVALIDATED · A-WFS-LEGACY-WRITE-PROFILES**. 커밋0e9f0d3/0.2.32, Native5f130f7c를 재사용하고 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 새 data_dir로 실행했습니다. 새 전용 PostGIS DB의 독립 스키마와 최소권한 역할에서 WFS1.0/1.1 BASIC·TRANSACTIONAL·COMPLETE의 실제 CRUD·XML 잠금108조건/제품, Capabilities12쌍, GML2/3 좌표·FID 왕복10조건/제품을 확인했습니다. 실제 조회에 성공한 reader와 익명 쓰기/잠금 거부를 확인했습니다.

Capabilities12쌍은 일치했고, 업무 선택 응답108쌍은60일치/48권한 오류 형식 차이입니다. 추가 KVP·두 쓰기 계정·소유권·원자성24조건/제품과 익명 잠금 거부·소유 토큰 저장·커밋 후 잠금 해제16조건/제품을 통과했습니다. Native는 타 계정의 잠금 해제를 차단하지만 GeoServer는 허용하는 기존 보호 차이를 유지했습니다. 이 차이를 동등성으로 계산하거나 Native 권한을 완화하지 않았습니다.

실제 SQL CHECK 실패는 Native/GeoServer 각각4건이며, 두 버전×세 수준×두 제품의 롤백12조건에서 각 요청 전후 DB 스냅샷이 같았습니다. 모든12조건 통과 후 전체 행 대조가 의도된 소유권 보호 차이의 seed 상태와 재투영의 sub-ULP 차이 때문에 실패했습니다. 실패 상태를 보존하고 최종 비교만 의미별로 정정·재개했습니다. 투영 좌표는 명시적1e-7 허용 오차이며 바이트 동등성 주장이 아닙니다. 최초 준비 단계의 sandbox 루프백/프로세스 종료 후에도 소유 cluster만 재시작하고 DB 생성 이전 단계부터 이어갔습니다.

새 제품 실행 소스 결함은 발견되지 않아 Rust/TS·25언어 릴리스 원고를 변경하지 않았습니다. 동일 입력·로그·산출물 해시를 대조해 Native Debug436/Release436(각 ignored8), PostGIS50/50, Admin380/린트/빌드를 재사용했습니다. 기존 공통13·생명주기·기본키·전역 서비스 수준 receipt를 보존하고 이번 레거시 receipt만 갱신했습니다. 전체 GML/출력 형식·오류·라우팅/다중 DB·UI/외부 인수는 완료가 아닙니다.

원본·샘플·초안/복구 키·캐시·역사 정본1025개를 보존했습니다. 기존 기본키 fixture 데이터 해시는 변하지 않았고 실제 변경은 새 시험 DB에만 발생했습니다. 활성 feature 잠금/변경 permit0을 확인하고 소유 Native·GeoServer·PostGIS를 종료했습니다. 다음 로드맵 항목은 A-WFS-ROUTED-WRITE-PROFILES입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/wfs-legacy-current-20261101/{RESULT.ko.md,summary.json,checkpoint.json,followup-profiles.json}.

# TasteGeo implementation status

## 현재 후보의 WFS 전역 서비스 수준 검증 — 2026-11-01

**SCOPED_WFS2_GLOBAL_LEVELS_CURRENT_REVALIDATED · A-WFS-GLOBAL-SERVICE-LEVELS**. 커밋77ef642/0.2.32, Native5f130f7c를 그대로 사용하고 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 새 사본에서 실행했습니다. 기존 소유 cluster 안에 새 전용 DB를 만들고, 관리자/DB/역할/스키마 생성 권한이 없는 앱 역할로 두 제품 각각96개 업무 조건을 확인했습니다. BASIC·TRANSACTIONAL·COMPLETE의 설정·세 버전 Capabilities·실제 추가/수정/삭제·두 잠금 방식·반환·토큰 없는 쓰기 거부·조회 전용/익명 쓰기 거부를 확인했습니다. 조회 전용 사용자가 실제 조회에 성공하는지도 별도로 검증했습니다.

선택 응답은68일치/28차이(권한 오류 형식24·잠금 locator4)이며 전체 응답 동등성을 뜻하지 않습니다. 실제 PostgreSQL CHECK 위반은 Native/GeoServer 각각2건의 SQL 실패를 확인했고, BASIC 사전 거부를 포함한 롤백6조건에서 선행 수정이 남지 않았습니다. 정식 .xml 입력·JSON 조회·부분 갱신/잘못된 입력 보존6조건, Native의 수준별 재시작/권한/가상경로 대체6조건 및 동시60요청도 통과했습니다. 기능 광고와 명시적 잠금 호출의 허용 수준은 기준3.x처럼 별도로 취급했습니다.

검증 준비의 오래된 사용자 REST 경로, 잠금 마이그레이션 누락, 소유권 이전 후 시퀀스 권한 누락을 수정했습니다. 실패 자료를 보존하고 잘못된 DB 권한으로 실패한 업무 게이트만 올바른 최소권한 환경에서 재개했습니다. 서비스 수준 업무의 새 회귀는 없었으며 실행 소스와25언어 변경 사항 원고를 보존했습니다. 유효한 Native Debug436/Release436(각 ignored8), PostGIS50/50, Admin380/린트/빌드는 실제 입력·로그·산출물 해시를 확인해 재사용했습니다.

REST의 추가 미해결 차이는 B-OWS-DATA-MEDIA-PROFILES에 연결했습니다. XML 본문을 .json 경로로 보내면 GeoServer200/Native415이며, 잘못된 XML enum은 GeoServer500/Native400입니다. Native의 기존 명시적 접미사/입력 형식 계약은 유지했고 정식 .xml 경로는 양쪽에서 성공했습니다. 이 두 프로파일이나 기존28차이를 해결 완료로 표시하지 않습니다. 레거시 실제 쓰기·혼합/다중 백엔드 원자성·전체 UI/복구 인수도 별도입니다.

현재 글로벌 수준 receipt만 새 후보에 연결하고 기존 공통13·PostGIS 생명주기·기본키 근거를 유지했습니다. 기존 데이터·원본·샘플·초안/복구 키·역사 정본950개·캐시를 보존했습니다. 기존 기본키 fixture 행 해시는 유지됐고 실제 변경은 새 시험 DB에만 발생했습니다. 모든 소유 프로세스와 활성 잠금/변경 permit을 정리했습니다. 다음 생성 순서는 A-WFS-LEGACY-WRITE-PROFILES입니다. 전체 A단계/제품/공식 QA 완료가 아니며 패키지·설치·운영 배포·버전/태그·커밋/푸시는 수행하지 않았습니다.

근거: resources/verification/wfs-global-current-20261101/{RESULT.ko.md,summary.json,checkpoint.json,followup-profiles.json}.

## 현재 후보의 PostGIS 기본키·WFS 조회 검증 — 2026-11-01

**SCOPED_POSTGIS_PRIMARY_KEY_CURRENT_REVALIDATED · A-POSTGIS-PRIMARY-KEY-DISCOVERY**. 커밋3e7f5f0/0.2.32의 Native5f130f7c를 소스·산출물 해시 확인 후 재사용했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9의 새 사본과 소유 PostGIS에서 WFS1.0·1.1·2.0 전체/FID6조건을 실제로 비교했습니다. FID·전체 속성·좌표·건수와 공통 조회 메타데이터/CRS가 일치했고, 각 버전의 익명 요청도 양쪽401/데이터 비노출로 확인했습니다. 실제 WFS요청18건이며 REST준비4건은 별도입니다.

실제 PK1열+INCLUDE2열 인덱스와 비관리자 DB역할을 확인했습니다. 검증 전후 테이블 행 해시가 같고 소유 Native·GeoServer·PostGIS는 모두 종료했습니다. 현재 소스가 유지된 PostGIS Debug50/Release50·Clippy/빌드, 공통 Debug436/Release436(각 ignored8 별도), Admin380/린트/빌드 및 기존 공통13개 근거는 해시 확인 후 재사용했습니다. 제품 재컴파일·재패키징이나 통과한 전체 검사의 반복은 수행하지 않았습니다.

기존 기본키 수정이 현재 후보에서도 정상 동작했고 새 제품 결함은 발견되지 않아 실행 소스와25언어 사용자 변경 사항 원고를 보존했습니다. 현재 기본키 receipt만 새 근거로 연결합니다. 복합키/키 없는 관계의 전체 FID 지원, WFS2 FEATUREID별칭, 전체 JSON/XML/GML 및 쓰기·복구·관리 UI 인수는 이 결과로 승격하지 않습니다. 기존 변경·원본·샘플·복구 키·역사 근거·운영 데이터를 보존했습니다.

생성된 다음 실행 단위는 A-WFS-GLOBAL-SERVICE-LEVELS의 현재 후보 실제 쓰기 재검증입니다. 이후 레거시·다중 저장소 쓰기, B단계 응답/자료형/복합키 차이, 관리·복구·확장/community·통합 인수가 남습니다. 전체 제품/공식 QA 완료가 아니며 패키지·설치·운영 배포·버전/태그·커밋/푸시는 수행하지 않았습니다.

현재 근거·재개 지점: resources/verification/postgis-primary-current-20261101/{RESULT.ko.md,summary.json,checkpoint.json}. 기존 후보의 역사적 기록은 수정하지 않았습니다.

## 현재0.2.32 후보의 GeoServer3.x 공통 계약 재검증 — 2026-11-01

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. 커밋93b16ca/0.2.32, Native5f130f7c와 Admin Jra2X8n7RyXMt9HfjrTeo의 실제 입력·산출물 해시를 확인해 재사용했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a와 WAR fbf8bbc9의 코어 트리·JAR297·런처를 다시 확인하고 새 격리 사본에서 실행했습니다. 다른 버전/커밋이나 extension/community 전체의 검증으로 확대하지 않습니다.

실제627쌍은597일치/기존차이30, 이전 후보와 선택 판정 변화0입니다. XML/권한/상태 보존9, 공통168·설정117/후속6·가시성126/후속6·워크스페이스282·레거시 기본XML6, 현재 Native/Admin HTTP63·실제 Chromium 응답 격리3을 확인했습니다. 전체 XML/XSD·이미지 RGB 또는 전체 편집 GUI 인수의 성공 수가 아닙니다.

Server·WFS·OGC 공통 구성 전체 Debug436·Release436(각 ignored8 별도), Clippy/Format 통과. 변경되지 않은 Admin380/린트/빌드·PostGIS Debug50/Release50/TLS8쌍과 로드맵 도구20은 입력·로그·산출물 해시를 확인해 재사용했습니다. 새 제품 결함이 확인되지 않아 제품 소스와25언어 사용자 변경 사항 원고는 보존했습니다. 공통13개 단위만 현재 후보로 새로 연결하고 기존 PostGIS 생명주기 receipt의 유효성도 확인했습니다. 역사 정본787개·샘플242·캐시·운영 데이터는 보존했고 소유 프로세스는 모두 종료했습니다.

생성된 다음 실행 단위는 A-POSTGIS-PRIMARY-KEY-DISCOVERY입니다. 현재 PostGIS 직접 저장소 검증50건은 유효하지만 기존 기본키 계약의 전체 Native WFS6조건은 새 후보로 재검증하지 않았으므로 자동 승격하지 않습니다. 실제 WFS 쓰기198·복구·삭제UI10도 미재검증입니다. 전체 A단계/제품/공식 QA 완료가 아니며, 패키지·설치·운영 배포·버전/태그·커밋/푸시는 수행하지 않았습니다.

근거와 재개 지점: resources/verification/reference3-current-20261031/{RESULT.ko.md,summary.json,checkpoint.json}. 기존 기록을 수정하지 않고 현재 판정과 분리했습니다.

## PostGIS 연결 생명주기 — 2026-10-31

**SCOPED_POSTGIS_LIFECYCLE_DEV_VERIFIED · A-POSTGIS-CONNECTION-LIFECYCLE**. e33a5a7에서 시작했고 다른 세션의 출시 준비0134543/0.2.32를 보존했습니다. 새 Native5f130f7c와 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 구분해 검증했습니다. TCP만 제한하던 경로의 TLS·인증 전체 제한, 연결 획득/세션 준비/BEGIN의 요청 취소, 최초 세션 종료 후 직접 저장소 스키마 힌트 실패를 수정했습니다. 프로세스 전용 CA 파일과 검증을 유지한 인증서 교체를 지원합니다. 실제 WFS는 이전에도 상위 스키마 캐시로 복구됐으므로 이 부분은 새 HTTP 결함 수정으로 계산하지 않습니다.

적용 구성 전체 Debug50·Release50, Native/고정 JDBC TLS8쌍·무응답 JDBC2조건, 실제 DB 중단/재시작·요청 종료/재조회14·Native TLS5·GeoServer TLS6을 확인했습니다. Clippy/Format·개발 Release Server 빌드 통과. Admin380/린트는 버전 외 의미·의존성/산출물 해시를 검증해 재사용했고 버전 입력이 바뀐 Admin production-equivalent 빌드는 별도 갱신했습니다. 현재 문서·receipt는 resources/verification/postgis-lifecycle-20261031에 연결했습니다.

GeoTools 풀 대기 제한과 Native 전체 연결 제한, HTTP 연결 종료 뒤 SQL 취소 시점 및 DB 장애 예외 응답은 동등하다고 주장하지 않습니다. Native는 잠금 대기 SQL을 약113ms에 취소했고 GeoServer는 관찰한 약5.7초 동안 유지했습니다. 인증서 오류·호스트 불일치는 실제 TLS 원인으로 거부됨을 확인했습니다. 운영 데이터·원본·복구 키·과거505개 정본·캐시를 보존했고 소유 프로세스만 종료했습니다. 이전 후보의 공통/WFS 쓰기/복구 근거는 역사적 기록이며 현재 후보 전체의 합격으로 재연결하지 않습니다. 전체 STORE-001/A단계/제품/공식 QA 완료가 아니며 패키지·설치·운영 배포는 이번 세션에서 실행하지 않았습니다.

생성된 로드맵의 다음 실행 단위는 A-REFERENCE3-REVALIDATION입니다. 새 전송/저장소 소스와 동시 세션의 버전 변경으로 기존 후보 receipt가 무효화된 상태이며, 확인된 새 공통 회귀 실패를 의미하지 않습니다. 이번 생명주기 receipt만 현재 후보에 연결합니다.

## 새 Native의 GeoServer3.x 공통 계약 재검증 — 2026-10-31

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. 기준 커밋 `2e14c0b`, 버전0.2.31과 Native `81747d8f998558492ee0cc10baeda8b70545fad60c9725c0b781e6df391da057`를 보존했습니다. 소스 입력과 실행 파일 해시가 유지돼 개발 Release 실행 파일을 재빌드하지 않았습니다. GeoServer3.1.0-SNAPSHOT/43aad8a와 WAR fbf8bbc9의297 JAR·코어 트리·런처 바이트를 재확인하고 새 격리 사본에서 비교했습니다. extension/community와 원본 전체의 호환성은 확대하지 않았습니다.

공통627쌍은597일치/기존차이30이며 이전 후보와 선택 판정 차이는0입니다. 전체 XML/XSD·지도 RGB 동등성의 합격 수가 아닙니다. XML/권한/상태 보존9, 공통168·설정117·가시성126/후속6·워크스페이스282·legacy 기본 XML6, 새 Native/Admin HTTP63·응답 주입 실제 브라우저3을 확인했습니다. Windows Node loader URI와 격리 advertised origin 준비 실패는 기록하고 실패 단계만 재개했습니다.

Native 세 구성 요소 전체 Debug436·Release436(각 미실행8건 별도), 해당 전체 Clippy/Format을 현재 소스로 수행했습니다. 이미 유효한 Admin380·린트/빌드와 PostGIS Debug/Release42를 해시 확인 후 재사용했습니다. 실제 PostGIS WFS 쓰기198·FID/DB·잠금/복구 및 연결 삭제 UI10을 이번 실행으로 재인증하지 않았습니다. 이전 기록과 실행 파일은 보존합니다. 공통13개 단위만 새 후보 receipt로 연결하고 나머지 미검증 단위는 남깁니다.

로드맵 검증기가 receipt의 기준 버전·커밋을 검사하지 않던 결함을 재현·수정했습니다. 해시/게이트가 같아도 누락·다른 주버전·동일 버전의 다른 커밋을 거부하고, 기준 근거 파일이 연결된 경우 존재·SHA256·프로젝트 경계를 확인합니다. 도구 회귀20건 통과. 제품 런타임 소스 변경은 없고 사용자 변경 사항 원고도 보존했습니다.

근거: resources/verification/reference3-common-20261031/RESULT.ko.md. 생성된 로드맵의 다음 실행 단위는 A-POSTGIS-CONNECTION-LIFECYCLE입니다. 실제 DB 쓰기의 A-WFS-GLOBAL-SERVICE-LEVELS 및 legacy/routed·복구 재검증도 미완료로 유지하고 생성기의 의존성·위험 순서를 따릅니다. 전체 A단계·제품 완료나 공식 QA 합격은 아닙니다. 소유 Native/Admin/GeoServer를 종료했고 운영 데이터·기존 변경·키·과거 근거·캐시를 보존했습니다. 패키지·설치·운영 배포·버전/태그 변경·커밋/푸시는 수행하지 않았습니다.

## PostGIS 공통 계약 대조·기본키 안전성 — 2026-10-31

**SCOPED_POSTGIS_PRIMARY_KEY_DEV_VERIFIED · ASSESS-STORE-001**. 기준 커밋 `57e1847`에서 STORE-001을15개 외부 계약으로 분해하고 Java ResourcePool·REST 두 Controller의 고정 객체와 GeoTools JDBC JAR 해시를 연결했습니다. 기준 GeoServer3.1.0-SNAPSHOT/43aad8a와 실행 WAR fbf8bbc9는 구분합니다. 전체 STORE-001/제품 완료가 아닙니다.

PostGIS 기본키 탐색이 INCLUDE payload 열을 복합키로 오인하던 문제와 자동 탐색이 복합키 일부를 피처 ID로 사용하던 문제를 수정했습니다. 실제 단일 기본키의 첫 키 열만 사용하며 복합키/키 없는 관계는 현재 프로파일에서 명시적으로 거부합니다. 최소권한 DB 역할에서 단일/카탈로그 조회, 값 변경 후 ID 유지,1행 수정·롤백과 거부를 검증했습니다. 영속 형식·운영 스키마·복구 키 변경은 없습니다.

PostGIS 구성 요소 Debug42·Release42·전체 해당 Clippy/Format·서버 개발 Release build를 확인했습니다. 초기 C 로캘의 Unicode 실패는 남기고 해당1건만 별도 ICU DB에서 재검증했습니다. Debug32건과 나머지 성공 게이트를 재실행하지 않았습니다. 정상 서버 빌드의 오래된 WFS 메타데이터로 발생한 E0425는 소스 바이트/캐시를 보존한 채 해당 의존성만 무효화해 빌드부터 재개했습니다. Native SHA256 `81747d8f998558492ee0cc10baeda8b70545fad60c9725c0b781e6df391da057`입니다. GeoServer WFS1.0/1.1/2.0 조회13건 중 Native의 지원 INCLUDE 경로6쌍이 ID·속성·기하 일치하며 익명 요청1건을 거부했습니다. 앞선5쌍은 재사용하고 마지막 ID 조회는 양쪽에 표준 RESOURCEID를 보냈습니다. WFS2 FEATUREID 별칭은 기준200/Native400으로 원문을 보존하고 B-OWS-DATA-MEDIA-PROFILES에 남겼습니다. 복합키의 원본 동작6건도 미구현 경계로 보존합니다.

Admin631 입력·3869 산출물과 기존380검사의 로그 해시가 같아 재사용했습니다. 새 브라우저 인수는 수행하지 않았습니다. 기존17개 통합 receipt는 이전 후보에 고정된 역사 근거로 보존하며, 새 소스 전체의 합격으로 재연결하지 않습니다. 새 기본키 계약만 현재 후보로 증명합니다. 생성된 로드맵의 첫 실행 단위는 A-REFERENCE3-REVALIDATION 재검증입니다. 이전 후보 통합 기록을 새 후보로 조용히 승격하지 않고, 해당 공통 계약 재검증 이후 A-POSTGIS-CONNECTION-LIFECYCLE과 STORE-003/002 순서로 이어갑니다. 복합 FID·로캘·확장 타입/뷰·다중 DB 복구는 분리된 후속 항목입니다.

근거: resources/verification/store-contract-20261031/RESULT.ko.md 및 ASSESSMENT.ko.md. 격리 Server·GeoServer·PostGIS만 실행·종료했고 기존 변경·원본·운영 데이터·유효한 근거를 보존했습니다. 패키지·설치 시험·운영 배포·버전/태그 변경·커밋/푸시는 수행하지 않았습니다.

## 연결 삭제 — 2026-10-31

**SCOPED_CONNECTION_DELETE_DEV_VERIFIED**. 서버 트리의 삭제 메뉴·Delete 키와 연결 요약의 삭제 단추를 기존 연결 관리 API에 연결했습니다. 확인 창에서 최신 연결 이름·주소·revision을 서버에서 조회하고, 기본 연결과 비관리자의 쓰기는 차단합니다. 중복 클릭과 처리 중 닫기를 막고 실패를 확인 창에 표시합니다. URL 확인 창 취소 후 같은 연결을 다시 열 수 있습니다.

실제 삭제204가 완료된 뒤 공통 브라우저 응답 처리기가 빈 스트림으로 Response를 재생성하며 오류를 내던 결함을 수정했습니다. 204·205·304의 본문 없음과 실행 대상 재검증을 함께 보존합니다. 다른 창의 수정은409로 거부하며, 삭제된 연결을 다른 서버로 대체하지 않고 원래 카탈로그 초안 바이트를 보존했습니다. 연결 대상 서버의 데이터 삭제 요청은0건입니다.

Admin 단위380·린트·타입/운영 모드 빌드, 현재 Native/Admin HTTP63·응답 주입 브라우저3, 실제 두 브라우저 삭제10건과 밝게/어둡게 화면을 확인했습니다. Admin build `t9fRDDEw8gaO6KL46ASzc`. Rust 소스·의존성·Native `3e19eb3df34ef521b32f0ca5bfa0e99edc991da6db9cb27cc325b0b8d90dbc1a`는 해시가 같아 기존 검증·실행 파일을 재사용했으며 재컴파일하지 않았습니다. 이전 정본은 그대로 보존하고 변경된 Admin 후보와 재사용 경계를 분리했습니다.

근거: resources/verification/connection-delete-qualified-20261031/RESULT.ko.md. 기존 변경·운영 데이터·샘플·초안·복구 키·캐시를 보존했습니다. 패키지·설치 시험·운영 배포·버전/태그·커밋/푸시는 수행하지 않았습니다. 전체 제품·공식 QA 완료는 아닙니다.

## 기본·레거시·XML OWS 예외 — 2026-10-31

**SCOPED_OWS_EXCEPTION_PROFILES_DEV_VERIFIED · A-OWS-EXCEPTION-PROFILES**. 소스 기준 `c56fe57` 이후 미커밋 변경이며 버전0.2.31을 보존했습니다. 기준 GeoServer3.1.0-SNAPSHOT/43aad8a, WAR 내장fbf8bbc9의 기존 코어 동등성 경계를 유지합니다. Native SHA256 `3e19eb3df34ef521b32f0ca5bfa0e99edc991da6db9cb27cc325b0b8d90dbc1a`, 재사용 Admin build `m-OAMxlN6W1uFRWyhZRiY`입니다.

XML service·version·operation과 URL/KVP의 선택을 예외 envelope 선택과 분리했습니다. 기본·legacy WMS/WFS/WCS·WMTS 오류의 MIME/HTTP/XML 보고 버전과 선택적 code, XML/query 충돌·불완전 reader, VERSION 생략과 AcceptVersions·비활성 버전 조합을 수정했습니다. Schema 조회도 canonical namespace 권한 검사를 공유하며, 외부 워크스페이스 이름의 존재 여부와 그룹 구성원을 오류로 노출하지 않습니다. HTTP200 XML 예외를 내부 피처 분류에서 성공 JSON으로 해석하던 결함을 수정했습니다.

동일 요청627쌍 중 선택 필드 일치597·차이30입니다. 차이는 보존한 WMTS /ows 확장16, 엄격한 namespace URI 검사4, 유효 WCS 형식 지원6, 정상 JSON charset4로 분류합니다. 이는 XML 전문·XSD·지도·정상 데이터 전체 합격 수가 아닙니다. XML/권한/상태 보존9, legacy 기본·설정6, 실제 최소권한 DB 쓰기198건씩·FID/DB18·HTTP18·소유권33, 기존 OWS168·설정117·워크스페이스282와 Admin 기록66건(HTTP63·브라우저 응답 주입3건)을 현재 후보로 검증했습니다.

Debug506건(미실행8), 변경 관련 Release·Clippy·개발 Release build를 확인했습니다. Admin 실행 입력·산출물 해시가 같은 기존 build와 단위/린트 근거를 재사용했습니다. 상세 수와 입력 경계는 resources/verification/ows-exception-profiles-qualified-20261031/gates-final.json 및 reuse-boundary.json을 확인합니다. 중간 후보와 실패 원문은 보존하며 현재 합격으로 합산하지 않습니다. 실제 XML 루트와 미사용 namespace 선언의 구분3건도 동일 후보에 포함했습니다.

다음 실행 단위는 생성된 전체 백로그의 A단계 ASSESS-STORE-001입니다. 정상 데이터·MIME·스키마 및 legacy WFS payload 동등성은 B단계 후속 격차로 기록했습니다. 다중 DB 복구·확장/community·공식 QA·제품 전체 완료는 남아 있습니다. 원본·기존 변경·운영 데이터·복구 키·샘플242·캐시·과거 정본을 보존했습니다. 패키지·설치 시험·운영 배포·버전/태그 변경·커밋/푸시는 수행하지 않았습니다.

## 혼합·다중 저장소 WFS 쓰기 — 2026-10-31

**SCOPED_WFS_ROUTED_WRITE_DEV_VERIFIED · A-WFS-ROUTED-WRITE-PROFILES**. 초기 `266e536` 및 동시 사용자 출시 커밋 `75dd52a`의 변경·0.2.31을 보존한 미커밋 후보입니다. 고정 GeoServer **3.1.0-SNAPSHOT/43aad8a** 코어와 비교했습니다. WAR의 fbf8bbc9 리비전 및297 JAR·호스트15·클래스 동등성 경계는 유지하며 extension/community로 확대하지 않습니다. Native SHA256 `109bfd57654452a524d1c4012aad42087f17f721d86eb13e2f345591c9fc02fc`, Admin build `m-OAMxlN6W1uFRWyhZRiY`입니다.

읽기 전용 샘플이 있어도 실제 쓰기 대상을 선택하며 같은 백엔드 두 저장소를 원자적으로 커밋·롤백합니다. 서로 다른 DB의 한 요청 변경은 첫 쓰기 전에 차단합니다. 여러 미매핑 PostGIS 원본을 POSTGIS_URL 하나로 합치던 위험을 제거하고 명시적 secretReference를 적용했습니다. 토큰만 해제할 때 쓰기 DB를 열지 않으며 계정 소유권을 유지합니다. 기존 복구 키가 DB별로 분할되지 않도록 복구 API는 유일한 쓰기 백엔드에서만 허용합니다. 최초 복구 응답에만 커밋 뒤 버전 속성이 붙던 결함을 수정하고 기존 저장 결과·원래 키를 보존했습니다.

최소 권한 두 DB·같은 백엔드 두 저장소·SELECT 전용 저장소에서 Native/기준 **각198조건 PASS**입니다. 선택 응답은117일치/81차이이며72건은 인증·권한 봉투,3건은 독립 DB 요청 사전 거부,6건은 기존 WFS2 오류 상태·코드 차이입니다. 성공 수를 완전한 XML 호환성으로 계산하지 않습니다. 응답 FID/실제DB18쌍과 같은FID HTTP조회18건, 잠금 소유권33건, 복구·응답 유실·재시작·기존 키/계정 격리18건을 확인했습니다. 전체 복원 세트/DB중단 인수나 사용자 정의 쓰기 역할 전체는 아닙니다.

현재 회귀: 워크스페이스282·공통OWS168·설정117·WFS2업무96·모드126/수명6·동일 Server/Admin HTTP63/응답주입 브라우저3 PASS. WFS2 선택 응답은68일치/28기존 차이입니다. Debug 고유459·제외11, 관련 Release144, 적용 Clippy·Format·Release 개발 빌드 및 Admin0.2.31 빌드·검사378·린트가 통과했습니다. 소켓 제한 실패1건만 외부 권한으로 재개했습니다. 추가 출시 typecheck 오류는 테스트 fixture의 ArrayBuffer 타입만 수정하고 현재 typecheck·관련9검사·린트를 통과했습니다. 테스트 파일만 바뀌어 기존 Admin 런타임 빌드는 재사용합니다. 단계 전체 완료 게이트가 아닙니다.

다음 로드맵은 **A-OWS-EXCEPTION-PROFILES**입니다. **D-MULTI-BACKEND-EDIT-RECOVERY**에 다중 DB 복구 키 대상 바인딩·세대/유지보수·복원 조정·Admin 차단 안내를, **B-WFS-LEGACY-PAYLOAD-PARITY**에 전체 GML/형식 동등성을 남겼습니다. WFS-004·A단계·전체 제품 및 사용자 설치 인수는 미완료입니다.

과거 정본405파일·샘플242·기존 변경·운영 데이터·원본·초안·복구 키·캐시를 보존했습니다. 소유 격리 PostGIS만 종료하고 최종5엔드포인트의 부재를 확인했으며 DB 자료는 유지했습니다. 운영103 변경·패키지·설치 시험·배포·버전/태그 변경·커푸는 하지 않았습니다. 정본: `resources/verification/wfs-routed-write-qualified-20261031/RESULT.ko.md`. 아래 기록은 당시 후보의 역사입니다.

## WFS 1.0·1.1 쓰기·잠금 — 2026-10-31

**SCOPED_WFS_LEGACY_WRITE_DEV_VERIFIED · A-WFS-LEGACY-WRITE-PROFILES**. main `6dea4c2` 위 기존 변경을 보존한 미커밋 후보입니다. 고정 GeoServer **3.1.0-SNAPSHOT/43aad8a81dec0d5376ad58f7929b3cac60a7dbbb** 코어와 비교했으며 WAR의 fbf8bbc9 리비전·JAR297·호스트15 입력을 재확인했습니다. Native SHA256 `6501a32a923ccf032f94180a748b565bdfcfda03d600cf1c03fb6894febccf77`, Admin build `AUCS_TvrxYrHDIE168ahR`입니다. extension/community 동등성으로 확대하지 않습니다.

지원하는 단일 원자적 쓰기 백엔드에서 1.0·1.1 Insert·Update·Delete, XML/KVP LockFeature·GetFeatureWithLock, 직접 LockId, 분 단위 expiry, 기본 GML2/GML3.1 응답과 서비스 수준별 광고를 구현했습니다. 1.0 실행 실패는 롤백 후 FAILED, 1.1은 OWS 예외를 반환합니다. 1.1의 엄격한 EPSG URN 입력과 GML 출력 축 순서를 수정했습니다. 기존 WFS2 복구 저장 API는 1.x를 실행 전400으로 거부해 기존 복구 키와 결과 형식을 보존합니다.

최소 권한 PostGIS 역할에서 Native/기준 각각 업무108·추가24·FID/재투영10조건이 통과했습니다. Capabilities의 전역/피처 작업·GET/POST 바인딩·MIME12조건은 일치합니다. 기본 일반/잠금 GML8, 복구 API 버전 경계3, 기존 WFS2 업무96, 재시작/동시 설정60을 확인했습니다. legacy 선택 응답60일치/48차이, WFS2는68일치/28차이입니다. legacy48건은 기존 Native401/403 인증·권한 경계와 기준의 HTTP200 예외 차이이며, 기준의 타 쓰기 사용자 토큰 해제 허용도 따라 하지 않았습니다. 전체 XML/메시지/스키마가 같은 것으로 계산하지 않습니다.

회귀는 워크스페이스282·공통OWS168·설정버전117·모드126+생명주기6·동일 Native/Admin HTTP63+응답 주입 브라우저3이 통과했습니다. Debug WFS117·Server294(ignored8), 관련 Release125·적용 Clippy·변경 파일 Format·Release 개발 빌드·Admin 새 생산 설정 빌드·도움말6이 통과했습니다. 소켓 제한으로 실패한 Debug3건만 외부 권한에서 재개했고 나머지 통과 구간을 재사용했습니다. Admin 기존378검사/린트는 코드·설정·의존성 동일 해시 범위로 재사용했습니다. 과거 UI26은 현재 후보의 실제 UI 인수라고 주장하지 않습니다.

다음은 **A-WFS-ROUTED-WRITE-PROFILES**, 이후 **A-OWS-EXCEPTION-PROFILES**입니다. legacy의 전체 GML 스키마·예약 속성 이름·추가 형식/ID 생성 모드는 **B-WFS-LEGACY-PAYLOAD-PARITY**로 남깁니다. 혼합/다중 백엔드 원자성, 완전한 오류·페이로드 동등성 및 외부 인수는 미완료입니다. WFS-004·A단계·전체 제품 완료가 아닙니다.

과거 정본 409파일·샘플242·원본 구성·기존 변경·운영 데이터·초안/복구 키/캐시를 보존했습니다. 소유한 격리 서비스만 종료했고 DB/자료는 유지했습니다. 패키지·설치 시험·운영 배포·버전/태그·커푸는 수행하지 않았습니다. 정본: `resources/verification/wfs-legacy-write-qualified-20261031/RESULT.ko.md`. 아래 이전 섹션은 각 당시 후보의 역사적 기록입니다.

## 전역 WFS 서비스 수준 — 2026-10-31

**SCOPED_WFS2_GLOBAL_LEVELS_DEV_VERIFIED · A-WFS-GLOBAL-SERVICE-LEVELS**. 고정 GeoServer **3.1.0-SNAPSHOT/43aad8a81dec0d5376ad58f7929b3cac60a7dbbb**와 동일 코어 런타임을 사용했습니다. 원본 WAR의 fbf8bbc9 리비전과 JAR297·호스트 입력을 재해시했으며 extension/community 동등성으로 승격하지 않습니다. main `6dea4c2` 위 기존 변경을 포함한 미커밋 후보입니다. Native SHA256 `3bb3bbf9d0c28be868e1bc635d1c88d03fc1ff5067a1873fdff9a9b247ba217b`, Admin build `F7Z6kVSEUNWxyz9FAFZ4K`를 동결했습니다.

기존에는 전역 WFS가 BASIC을 반환/수락하면서 지원 백엔드에서 실제 WFS2 추가를 실행했고 TRANSACTIONAL·COMPLETE 설정을 거부했습니다. 이를 새 격리 PostGIS에서 재현하고, 원본 wfs.xml 가져오기·REST JSON/XML·영속 상태·Capabilities·실제 DML이 같은 수준을 사용하도록 수정했습니다. 잘못된 수준은 저장 전에 거부하고 부분 갱신·재시작 시 수준을 보존합니다. BASIC 가드는 복구 저장 가로채기 이전에도 적용됩니다. 워크스페이스 재정의가 없으면 전역 정책, 있으면 기존 로컬 계약을 사용합니다.

기준3.x의 전역 정책은 낮은 수준에서도 명시적 LockFeature와 GetFeatureWithLock XML 호출을 처리하므로, 잠금 광고와 실제 호출을 분리했습니다. 백엔드 잠금 지원·인증·쓰기 권한·토큰 소유권은 유지합니다. Capabilities에 잠금이 보이지 않는 것만으로 접근 차단을 판단하지 않습니다. 미지원 백엔드나 여러 독립 백엔드의 원자적 쓰기를 새로 허용하지 않습니다. 기존 저장 BASIC이 실제 편집을 차단하므로 쓰기를 의도한 관리자는 권한·백엔드를 확인하고 수준을 명시적으로 변경해야 합니다.

**최소 권한 PostGIS에서 두 제품 각각 업무96조건 통과**: 세 수준 설정/조회, 세 버전 Capabilities, WFS2 추가·수정·삭제, 관리자·조회 전용·익명, 실제 두 잠금 방식·토큰 없는 쓰기 거부·반환, 권한 없는 설정 변경의 DB 보존을 확인했습니다. 별도 수준별 재시작/잘못된 입력/설정 권한/가상 경로 대체와 동시60요청을 통과했습니다. 공개 응답의 선택 필드 비교는 **64일치·32차이**입니다. 24건은 Native 인증 우선401/403과 기준의 WFS 권한 예외 형식, 4건은 잠금 오류 locator, 4건은 기존 WFS1.0/1.1 쓰기·잠금 비지원 광고입니다. 96건 통과를 전체 응답 동등성으로 표시하지 않습니다.

새 후보에서 기존 워크스페이스282/282·공통168/168·전역 버전117/117·모드126/수명주기6을 재검증했습니다. 같은 Native·Admin 쌍의 HTTP63·응답 주입 브라우저3도 통과했습니다. 기존 UI26은 당시 후보의 역사적 근거이며 새 후보에서 전체 화면26을 재실행했다고 주장하지 않습니다. Native 단독 쓰기 카탈로그가 업무 검증 대상이고, 읽기 전용 샘플 혼합 카탈로그에서는 공통 백엔드 원자성 제한이 남아 있습니다.

영향받는 Debug는 Server276 lib(기존 기대값 실패1만 수정/재개)+17 bin=293/제외8, Catalog28 lib+sample1=29/제외3입니다. 구성 요소 전체 Clippy, 최적화 Native 빌드, 관련 Release11을 통과했습니다. 마지막 소스 수정은 기존 테스트 기대값3개뿐이며 Release 런타임 생산 코드는 변경하지 않았습니다. 최종 Release 테스트는 수정된 현재 소스로 실행했습니다. Admin은 TS 코드/경로 목록 불변과 sourceSha 메타데이터만 변경된 경계를 확인해 기존378/lint를 재사용하고 도움말6과 최종 production build/TypeScript를 확인했습니다. 전체 Rust Release/설치/공식 인수 완료가 아닙니다. 기존 vendor/cache 경고, 전체 fmt의 catalog_visibility.rs·strict i18n188/185·standalone 추적 경고는 보존합니다.

다음은 **A-WFS-LEGACY-WRITE-PROFILES**, **A-WFS-ROUTED-WRITE-PROFILES**, 이후 **A-OWS-EXCEPTION-PROFILES**입니다. 미구현1.x 작업을 광고하거나 혼합 백엔드 원자성 검사를 해제하는 방식으로 차이를 숨기지 않았습니다. 권한·locator28건의 응답 차이와 기준 KVP 변환 오류, 0 피처 한도의 원본 스트림 실패를 별도 제한으로 남겼습니다. 지원 WFS2 전역 수준의 범위 검증이며 WFS-004·A단계·전체 제품 완료가 아닙니다.

기존 변경·샘플242·과거 정본·원본 GeoServer·운영 데이터·초안/복구 키/캐시를 보존했습니다. 이번 작업이 시작한 모든 격리 서비스를 종료하고 자료는 유지했습니다. 패키지·설치 시험·운영 배포·버전/태그·커푸는 수행하지 않았습니다. 정본: `resources/verification/wfs-global-levels-qualified-20261031/RESULT.ko.md`. 아래는 역사적 후보 기록입니다.


## 워크스페이스 서비스 설정 — 2026-10-31

**SCOPED_WORKSPACE_SERVICES_DEV_VERIFIED · A-OWS-WORKSPACE-SERVICES**. 고정 GeoServer **3.1.0-SNAPSHOT/43aad8a81dec0d5376ad58f7929b3cac60a7dbbb** 기준입니다. WAR의 fbf8bbc9 리비전은 보존하고 코어 소스/JAR297/호스트 동등성만 재사용합니다. 현재 main `6dea4c2` 위 기존 변경을 포함한 미커밋 후보입니다. 최종 Native SHA256 `fcd924bdea12b9003620127f14dab405b49f068eb2fc3a3c92f4dceccfa1b019`, Admin build `A-fnb3o5y1O-xV_ei7m4z`를 동결했습니다.

전역과 독립된 WMS·WFS·WCS 워크스페이스 enabled·disabledVersions·제목/설명 및 WFS 한도·수준을 원본 XML/REST JSON·XML/원자적 runtime 저장으로 연결했습니다. 로컬 REST 설정 부재는404, OWS 실행은 기존 전역 실행으로 위임합니다. 빈 비활성 목록은 별도 재정의이며 DELETE가 전역 대체를 복구합니다. 잘못된 대상에 대한 설정 쓰기는 전역 쓰기로 바뀌지 않습니다. 기존 schema1의 필드 누락은 빈 재정의로 읽고, 백업·복원·재시작은 catalog.workspace_services를 함께 보호합니다.

신규 부분 생성에 전역 차단 값을 복사하던 결함을 수정했습니다. 실제 GeoServer 역직렬화/파일 재로딩은 enabled=false·빈 비활성 목록·WFS 미지정 수준/한도0이며 생성자 선언값을 그대로 쓰지 않습니다. 설명의 abstrct 입력 별칭, NULL 수준 출력, 기존 정상 COMPLETE 가져오기와 WCS 선택적 설명 검증도 수정했습니다. 요청별 불변 설정과 신뢰한 경로 스코프를 사용하며 질의 WORKSPACE로 대상을 바꾸지 못합니다. 로컬 수준 제한은 피처 저장 가로채기 이전에도 검사하고, 재정의가 없으면 합성된 수준으로 기존 전역 기능을 제한하지 않습니다. Capabilities 작업 주소도 공개 접두 경로와 워크스페이스를 유지합니다.

**282조건 통과**: 기본237(REST57·OWS180), 신규 생성 기본값42, 광고된 주소 추적3. 별도로 원본 XML 누락 필드 재로딩/Native 가져오기3을 확인했습니다. 기존 전역117/117·공통168/168·모드126/수명주기6을 보존했습니다. 최종 동일 Native·Admin 쌍에서 브라우저26/오류0, HTTP63/응답 주입3, 병렬40·권한 거부·잘못된 XML·재시작·삭제 후 대체도 통과했습니다. 브라우저는 실제 두 제품의 연결을 사용했으며 새 UI 흐름은 WMS 도움말 저장/조회/삭제/404 조회입니다. WFS/WCS는 실제 HTTP와 유형별 샘플 테스트로 검증했습니다. 전체 XML/JSON·오류 원문·지도 RGB·전체 가상 서비스 데이터 동등성 판정은 아닙니다.

최종 Server 전체 Debug291/제외8, Catalog28/제외3·REST28·WCS10을 통과했고 변경 없는 OGC15·WMS70을 유효한 범위에서 재사용했습니다. 전체 workspace Clippy 후 변경 구성 요소 재검사, 최종 Release 빌드·관련 Release32, Admin378 고유 테스트/lint/최종 production build를 확인했습니다. 중간 후보/오류/산출물은 보존하고 신규 기본값·WCS12차이·전역 위임·주소 수정으로 무효화된 게이트만 재개했습니다. 전체 fmt의 기존 catalog_visibility.rs 실패·strict i18n188/185·standalone 추적 경고는 남습니다.

**다음은 A-WFS-GLOBAL-SERVICE-LEVELS**입니다. 전역 WFS가 BASIC을 보고/수락하지만 실행은 별도 쓰기·잠금 플래그를 사용하는 소스 격차를 발견했습니다. 쓰기 가능한 격리 백엔드에서 실제 정책을 측정해야 하며 현재 데이터 우회 재현으로 주장하지 않습니다. 이후 A-OWS-EXCEPTION-PROFILES의 기본/구버전/XML/가상 오류·별칭을 진행합니다. WMTS/GWC 워크스페이스 정책과 전체 가상 데이터 동등성도 미완료입니다. OWS-001·A단계·A~F·전체 제품 완료가 아닙니다.

과거 정본600개·샘플242·기존 변경/운영 데이터·초안/복구 키/캐시를 보존했습니다. 패키지·설치·운영 배포·버전/태그·커푸는 수행하지 않았습니다. 정본: `resources/verification/ows-workspace-services-qualified-20261031/RESULT.ko.md`. 사용 안내: `resources/guides/ows-workspace-services-20261031/README.ko.md`. 아래는 역사적 후보 기록입니다.

## 전역 서비스 비활성 버전 계약 — 2026-10-31

**A-OWS-CONFIGURED-VERSIONS · 전역 범위 개발 검증 완료**. 기준은 GeoServer **3.1.0-SNAPSHOT/43aad8a81dec0d5376ad58f7929b3cac60a7dbbb**이며, 원본 WAR의 fbf8bbc9 리비전은 그대로 보존하고 코어 소스·JAR297·호스트 입력의 동등성만 적용합니다. 현재 소스는 main `6dea4c2` 위 기존 변경을 포함한 미커밋 후보입니다. Native SHA256 `2e7b02614e0a70dbe7ceacea750848eca2a7c4b2fd43b16da7e6df7c68d1d999`, Admin build `l7UzGMvvnU9FlmMIjM9IE`에 실행 근거를 연결했습니다.

WMS·WFS·WCS의 전역 `disabledVersions`를 원본 XML에서 가져오고 REST JSON/XML로 읽기·부분 갱신·초기화하며 재시작 후 유지합니다. 기존 schema1의 필드 누락은 빈 목록으로 읽습니다. 잘못된 제어 XML·JSON은 거부하고, 제목 누락으로 서비스 차단 설정이 사라지지 않게 했습니다. KVP 협상과 XML 명시 버전 오류를 측정된 GeoServer 계약에 맞췄습니다. 확장자 없는 설정 PUT의 XML Content-Type 처리 결함도 수정했습니다. Admin 서비스·대시보드는 실제 협상 버전과 HTTP200 오류 문서를 구분합니다.

새 비교 **117/117**(KVP72·XML16·REST 상태/목록29), 기존 **168/168**, 공개 모드126·수명주기6, HTTP63·응답 주입 브라우저3, **실제 Native·GeoServer 두 연결 브라우저18**, 원본 설정 가져오기5 및 권한·비정상 입력·재시작 확인을 통과했습니다. 비교 범위는 HTTP/Content-Type/XML 루트·버전/예외 code·locator와 설정 목록이며 전체 문서·메시지 원문·지도 RGB 동등성 판정은 아닙니다. 잘못된 참조 XML 객체 모양으로 얻은 최초101건은 진단 기록으로만 보존하고 올바른 객체 모양으로 다시 측정했습니다.

Debug·Clippy·Release 빌드·관련 Release12 및 Admin377개 고유 테스트·lint·최종 production build를 변경 범위와 입력 유효성에 따라 검증·재사용했습니다. 상세 실행·재사용 경계는 정본 `gates-final.json`에 기록합니다. 전체 rustfmt의 기존 catalog_visibility.rs 실패는 남고 변경7파일은 통과했습니다. strict i18n188/185·standalone 추적 경고도 남습니다.

**다음: A-OWS-WORKSPACE-SERVICES** — 원본의 워크스페이스별 서비스·버전 정책과 전역 대체 동작을 실제 측정하고 구현해야 합니다. 현재는 전역만 지원하며 WMTS/GWC의 비활성 버전 설정은 지원으로 간주하지 않습니다. 관측된 WFS/WCS XML의 VERSION 생략 동작은 버전 비활성 목록을 따르지 않을 수 있으므로 접근 차단에는 서비스 enabled·인증·레이어 권한을 사용해야 합니다. 이후 A-OWS-EXCEPTION-PROFILES의 미측정 기본/구버전/XML 예외를 진행합니다. OWS-001·A단계·A~F·제품 전체 완료가 아닙니다.

기존 변경·샘플242·원본 구성/WAR·과거 정본471개·운영 데이터·초안·복구 키를 보존했습니다. 패키지·설치 시험·운영 배포·버전/태그 변경·커푸는 수행하지 않았습니다. 정본: `resources/verification/ows-configured-versions-qualified-20261031/RESULT.ko.md`. 아래는 당시 후보의 역사적 기록입니다.

## GeoServer3 공통 예외 계약 — 2026-10-30

**SCOPED_REFERENCE3_EXCEPTION_CONTRACT_DEV_VERIFIED · A-OWS-EXCEPTION-CONTRACT · 3.1.0-SNAPSHOT/43aad8a · Native d1276c0eb6de**. 서비스 선택 전 SERVICE·REQUEST·VERSION·WMTVER 중복은 HTTP200/OWS1.0/소문자 locator로 반환합니다. WFS2의 ACCEPTVERSIONS·UPDATESEQUENCE 중복은 서비스 읽기 단계의 HTTP400/OWS1.1 보고서2.0/대문자 locator로 구분합니다. WMS1.3·WFS2·WCS2·WMTS의 REQUEST 누락과 알 수 없는 작업에 대한 상태·Content-Type·네임스페이스·보고서 버전·locator를 실제3.x 계약에 맞췄습니다. WCS2 알 수 없는 작업은501이며 실행 권한 확인 뒤 진단합니다.

기존3.x136조건의125성공을 보존하고11차이를 해소했습니다. 동일한 검증된 런타임 입력·JAR297·컨테이너·호스트 클래스 해시를 확인해 기존 응답을 재사용했고, 추가 GET/폼 POST32조건을 새 격리 GeoServer에서 측정했습니다. 최종 단일 Native에서 **168/168일치**, 공개 모드126/수명주기6, Admin HTTP63·응답 주입 브라우저3·일반 브라우저11 및 익명 실행 차단을 확인했습니다. 비교는 HTTP/Content-Type/XML 루트·버전/예외 code·locator이며 메시지 원문·전체 XML·RGB 동등성 합격이 아닙니다. 일반 브라우저는 두 Native 연결을 사용했고 GeoServer 비교는 별도 HTTP입니다.

전체 Server Debug283/제외8·전체 workspace Clippy와 마지막 Server Clippy·Release 빌드·관련 Release7을 검증했습니다. 변경 없는 다른 Rust 구성 요소와 Admin375/마지막16/lint/build/순수HTTP11은 입력·산출물 해시로 재사용했습니다. 중간 테스트의 이전 기대값·잘못된 WMTS 테스트 경로·실행 중 테스트 EXE 링크 잠금 실패를 보존하고 수정/종료 후 해당 게이트부터 재개했습니다. 전체 rustfmt의 기존 catalog_visibility.rs 실패는 남아 있으며 변경3파일 검사만 통과했습니다. strict i18n188/185·standalone 추적 경고도 미해결입니다.

다음은 **A-OWS-CONFIGURED-VERSIONS**입니다. 구성·기본/구버전 조합·XML 협상 및 나머지 예외 프로필을 실제3.x 기준으로 검토해야 합니다. OWS-001·A단계·A~F·제품 전체는 미완료입니다. 기존 변경·샘플242·원본 WAR·과거 근거·운영 데이터·초안·복구 키를 보존했습니다. 패키지·설치 시험·운영 배포·버전/태그·커푸는 수행하지 않았습니다.

정본: `resources/verification/ows-exceptions-qualified-20261030`. 아래 내용은 당시 후보의 역사적 기록입니다.

## GeoServer 3.x 코어 재검증・버전 협상 — 2026-10-30

**REFERENCE3_CORE_REQUALIFIED_VERSION_PROFILE_DEV_VERIFIED · 기준3.1.0-SNAPSHOT/43aad8a · Native 2a4c494fdcc6**. 원본 WAR의 내장 커밋fbf8bbc9는 보존했습니다. 현재43aad8a와의 전체 변경8개 및 루트 의존성 변경을 대조하고, 변경된 모듈·의존성이 WAR에 없으며 코어 입력이 같음을 확인한 범위에서만 재사용합니다. extension/community 및 전체 제품 동등성은 판정하지 않습니다.

실제3.x 응답으로 HTTP KVP GetCapabilities의 VERSION·ACCEPTVERSIONS·WMTVER 선택, WFS 두 단계 협상, WMTS 게이트웨이 동작, WCS2 갱신 순서(같으면 빈 Capabilities, 미래·잘못된 값은 오류)를 구현했습니다. XML·데이터 요청의 기존 읽기 경로와 명시적으로 활성화한 Native WFS2.0.2 확장은 보존했습니다.

기존118조건은65일치/53차이에서107일치/11차이로 개선했고, 새 판별18조건을 포함한136조건은125일치/11차이입니다. 비교는 HTTP·Content-Type·XML 루트/버전·예외 코드/locator 및 갱신 순서의 빈 결과 여부입니다. 전체 Capabilities 리소스·RGB·데이터 값·설정별 버전 목록·XML 협상·공식 적합성 합격이 아닙니다. 카탈로그 공개 모드126조건·수명주기6, 실제 Admin HTTP와 Chromium 검증은 동일한 최종 Native 후보에 결합했습니다.

현재 서버 Debug280건과 마지막 MIME 경계1건, 전체 Clippy·Release 빌드 및 관련 Release 테스트를 검증했습니다. 변경 없는 타 crate와 Admin375/마지막16/lint/build/순수HTTP11은 입력·산출물 해시 확인 후 유효 범위에서 재사용했습니다. 샌드박스 파일 교체/소켓 거부 실패와 실패한 중간 후보는 보존했습니다. 전체 rustfmt의 기존 catalog_visibility.rs 실패는 보존하며 변경 파일 검사만 통과했습니다.

다음은 **A-OWS-EXCEPTION-CONTRACT**의 실제3.x 예외11차이입니다. 구성별 서비스 버전·XML 협상은 별도 미검증 계약이며 기본 프로필 검증으로 완료 처리하지 않습니다. 기존2.27.1 수치는 역사적 비교로만 보존합니다. A~F 및 제품 전체는 미완료입니다. 패키지·설치 시험·운영 배포·버전/태그·커푸는 수행하지 않았습니다.

정본: `resources/verification/reference3-runtime-qualified-20261030`. 아래 내용은 당시 기준의 역사적 기록입니다.

## GeoServer 3.x reference correction — 2026-10-30

**REFERENCE_SOURCE_ALIGNED_RUNTIME_REVALIDATION_PENDING · active GeoServer3.1.0-SNAPSHOT / 43aad8a81dec0d5376ad58f7929b3cac60a7dbbb**. 사용자 정정과 원본 프로젝트 TARGET_VERSION, 현재 src/pom.xml 및 Git blob을 대조했습니다. TASTEGEO는 GeoServer3.x 기반입니다. 앞서2.27.1/c7e6e87을 제품의 현재 호환 기준으로 고정한 판단을 정정합니다. 현재 소스 기준은3.1.0-SNAPSHOT/43aad8a이며 원본 checkout은 변경하지 않았습니다.

기존2.27.1 비교의60조건40일치·버전9/예외11 차이와251/48/29 등의 과거 성공 수치는 당시 비교 기록으로 보존합니다. 이 숫자들을3.x 성공 또는 현재 결함 수로 사용하지 않습니다. Native 구현·단위/컴파일·Admin 동작 근거와 특정 GeoServer 버전의 동등성 근거를 분리합니다. 기존 구현은 되돌리지 않으며3.x 계약에 맞는지 다시 확인해야 합니다.

로드맵 생성기는 review의 참조 버전과 커밋까지 활성 기준과 대조하도록 수정했습니다. 로컬 개발 게이트가 유효하더라도 참조가 다르면 **reference_revalidation_required**이며 현재3.x 호환성 합격이 아닙니다. 같은 SNAPSHOT 버전명에 다른 커밋도 통과시키지 않습니다. 기존 CAT/SEC/OWS 검토는3.x 재검증 대상입니다.

기존 원본 경로의 WAR는3.1.0-SNAPSHOT이지만 내장 Git-Revision은fbf8bbc9e2c82271c1129fc77effbb09b1f20ae3입니다. 활성43aad8a와 달라 matching reference로 채택하지 않았습니다. 실제3.x 동등성 검증은 아직 실행하지 않았습니다. 다음 선행 작업은 **A-REFERENCE3-REVALIDATION**: 소스 커밋에 맞는 격리3.x 런타임을 결합하고 CAT/SEC/OWS의 실제 응답을 재확보한 뒤 버전 협상·예외 수정을 재개합니다.

이번 정정은 도구·문서·근거 메타데이터 변경입니다. 제품 Native/Admin 코드·실행 파일·샘플·운영 데이터·기존 검증 원본을 변경하지 않았고 Rust/Admin 재컴파일·패키지 생성·설치·운영 배포·버전/태그·커푸는0입니다. 사용자용 동작 변경이 없어 docs/releases/next.md에 내부 기준 정정 항목을 추가하지 않았습니다. 전체 A~F 및 제품 완료는 미완료입니다.

정본: `resources/verification/reference3-alignment-qualified-20261030/source-binding.json`, `RESULT.ko.md`, `checkpoint.json`. 아래는 당시 기준의 역사적 기록입니다.

## OWS common contract assessment and fixes — 2026-10-30

**SCOPED_DEV_VERIFIED_WITH_BASELINE_FORMAT_FAILURE · ASSESS-OWS-001 · baseline6dea4c2 / 0.2.30 / Rust1.99.1 / Node24.22.2**. OWS KVP·디스패치·버전 협상·예외·전송·권한 계약을 Java 원본, Native 경로, Admin 연계와 검증 방법으로 분해했습니다. 기준은 GeoServer2.27.1/c7e6e87입니다. 원본 checkout의 현재 HEAD43aad8a가 다른 점을 확인해 고정 커밋의 Dispatcher·KvpUtils·RequestUtils·WCS RequestUtils blob을 추출하고 실제2.27.1 런타임의 JAR 해시·응답에 결합했습니다. 기준 버전을 현재 HEAD로 바꾸지 않았습니다.

Java String.trim 범위로 SERVICE·REQUEST·VERSION 앞뒤 공백을 처리하고 비공통 레이어/필터 원문과 중복 거부를 보존했습니다. WMTS 게이트웨이 REQUEST 공백의 별도 동작은 실측대로 유지합니다. WCS2의 빈/공백/소문자 SERVICE가 성공하던 결함은 권한 승인 뒤 검증하고 OWS2.0 네임스페이스·보고서 버전·locator·HTTP400으로 거부합니다. 검증 과정에서 발견한 익명401보다400이 먼저 나오던 순서 결함도 수정해 익명401·정책 거부403·허가된 진단400을 분리했습니다.

새 격리 GeoServer의 동일60조건에서 상태·Content-Type·루트 네임스페이스/버전·예외 code/locator 일치는 **23→40**, 확인된 차이17개를 해소했고 이전 일치23개의 회귀는0입니다. 부가7검사(실제 HTTP6+상태 해시1)에서 읽기·폼 POST·쓰기 거부·익명 거부와 데이터 보존을 확인했습니다. 최종 Native에서 기존 공개 모드126+수명주기6, Native/Admin HTTP63+응답 주입 브라우저3, 두 연결 실제 브라우저11을 재검증했습니다. 순수 Admin HTTP11은 변경 없는 입력/production 산출물 해시를 확인해 재사용하므로 기존 HTTP74의 현재 범위는 fresh63+reuse11입니다. 서로 다른 Native 후보 결과를 합친 전체 합격이 아닙니다.

공통 변경 뒤 전체 Rust Debug1134/제외28·전체 Clippy·workspace Release 빌드가 통과했습니다. 마지막 권한 순서 수정은 Server 전체 Debug275/제외8·Server Clippy·Release 빌드·관련 Release2로 재검증했고, 변경 없는 공통 crate Release15는 재사용했습니다. 다른 crate는 Server crate에 의존하지 않습니다. 변경 파일 포맷은 통과했지만 전체 rustfmt는 시작 때와 바이트가 같은 catalog_visibility.rs의 기존 서식 차이로 실패했습니다. 이를 전체 포맷 합격으로 표시하지 않습니다. Admin375·마지막 helper16·lint/production은 컴파일 입력과 실제 산출물 해시 확인 후 재사용했으며 Admin 재컴파일은0입니다.

남은 실측 차이는 **버전 협상9·예외 응답11, 총20개**입니다. 다음 공통 실행 단위는 **A-OWS-VERSION-NEGOTIATION**, 다음은 A-OWS-EXCEPTION-CONTRACT입니다. 짧은 버전·VERSION/ACCEPTVERSIONS/WMTVER 우선순위·WMTS 협상과 서비스별 파싱/실행 단계의 오류 봉투를 원본대로 맞춰야 합니다. XML/query+body 우선순위, 모든 OGC 버전·중복 변형·잘못된 escape, Capabilities 전체 자원/작업 목록·RGB·값 조회·성능·공식 적합성은 이번60조건의 합격 범위가 아닙니다. OWS-001 전체·A단계·A~F·제품 전체는 미완료입니다.

기존 변경·샘플242·이전 정본·실행 파일/심볼·초안·복구 키를 보존했습니다. .env 부재를 기록하고 이번에는 명시적인 격리 런타임·샘플·localhost 입력만 사용했습니다. 운영 endpoint·운영 DB·103서버를 접촉하지 않았습니다. 기존 i18n188/185·standalone 추적 경고는 미해결입니다. 패키지·설치·배포·QA·버전/태그·커푸는 수행하지 않았습니다.

정본: `resources/verification/ows-common-qualified-20261030/RESULT.ko.md`, `contract-review.json`, `differences.json`, `checkpoint.json`. 아래는 당시 후보의 역사적 기록입니다.

## Admin response resource bounds — 2026-10-30

**SCOPED_DEV_VERIFIED · A-RESPONSE-RESOURCE-BOUNDS · baseline6dea4c2 / 0.2.30 / Node24.22.2**. 일반 성공 응답은 실제 압축 해제 바이트16MiB와 연결의 수신 시간 한도를 적용합니다. 지정된 인쇄·피처 다운로드·추출·타일 패키지 경로만512MiB까지 허용하며 임시 파일에 저장한 뒤 EOF와 연결 버전을 확인합니다. MIME/첨부 헤더로 한도를 높일 수 없습니다. 다운로드는 프로세스 공통4개 슬롯과 소비자 유휴30초 한도를 적용하고 취소·오류·정상 종료 때 파일과 슬롯을 반환합니다. 비밀 데이터를 쓰기 전에 열린 파일을 unlink하고 빈 디렉터리를 제거합니다. 원래409 충돌이 임시 저장의 I/O502로 바뀌던 결함도 수정했습니다.

전체 Admin375(일반371+server4)·전체 lint가 통과했고, 마지막 충돌 수정은 관련16건·변경 파일 lint로 재검증했습니다. 마지막 단일 production build에서 실제 HTTP74(이전 보안·입력57+응답17), 두 격리 Native 연결 브라우저11+응답 주입 브라우저3이 통과했습니다. 20MiB SHA·206 범위 헤더·압축 해제 한도·느린/잘린 응답·위조 다운로드 헤더·다른 경로 간 슬롯·취소·전송 중 연결 변경을 확인했습니다. Windows 자체 프로세스 강제 종료 후 이름 있는 데이터 파일0도 검증했습니다.

Native472 입력·실행 파일/PDB2 및 이전 정본을 해시로 확인해 해당 범위의 Native/GeoServer126 근거를 재사용합니다. Rust 재컴파일·새 GeoServer 실행은 없습니다. 샘플242·운영 데이터·기존 변경·초안·복구 키는 보존합니다. strict i18n 기존 누락188/185와 standalone 소스 추적의 기존 경고는 미해결로 남습니다. 이 경고는 앞선 두 후보에도 동일하게 존재합니다.

전송 후 연결 변경은 이미 전달된 접두부를 회수할 수 없어 스트림을 실패시킵니다. 큰 저장 응답의 거부는 이미 커밋된 쓰기를 롤백하지 않으며 자동 재시도하지 않습니다. 브라우저 Blob 다운로드의512MiB 한도는 전체 메모리 SLO가 아닙니다. Linux 파일 정리는 소스 검토 범위이며 이번 Windows 실행 증거와 구분합니다. CAT/SEC 전체·A단계·A~F·제품 전체는 미완료입니다. 다음 실행 순서는 생성된 백로그의 **ASSESS-OWS-001**입니다. 패키지·설치·배포·외부 QA·버전/태그·커푸는 수행하지 않았습니다.

정본: `resources/verification/response-resource-bounds-qualified-20261030/RESULT.ko.md`, `contract-review.json`, `checkpoint.json`. 아래는 당시 후보의 역사적 기록입니다.

## Admin request resource bounds — 2026-10-30

**SCOPED_DEV_VERIFIED · A-REQUEST-RESOURCE-BOUNDS · baseline 6dea4c2 / 0.2.30 / Node24.22.2**. 인증·역할·계정·연결 확인 뒤 실제 스트림 바이트 수와30초 읽기 시간을 제한합니다. 일반 관리/복원16MiB, 로그인·비밀번호8KiB, 인쇄16KiB, REST 샘플4KiB, 발행 요청8KiB이며 Native 복원 기본 한도1MiB는 유지합니다. 최대16MiB 허용은 로컬 연결 선택에서 검증했으며 Native 복원 용량 확대가 아닙니다. 감사용 clone/tee와 인증 전 본문 읽기를 제거하고 조각 수에 비례하는 배열/대기 콜백 누적 없이 단일 제한 버퍼와 전체 읽기1회 deadline으로 읽고 본문을 NextRequest로 재생합니다. 거부·초과·중단·지연 요청은 upstream 전달/데이터 변경 전에 끝나며, 감사에는 초과·불완전 JSON을 남기지 않습니다. 감사 생략 표시의 재처리 오류와 취소/reader 오류 도착 순서 경합도 수정했습니다. upstream 오류 진단은4KiB만 읽고 입력408과 gateway504/503을 구분합니다.

Admin 고유361(전체 일반356·추가 조각 입력1·기존 server2·신규 server2), 전체 lint와 후속 변경 파일 lint, production/TypeScript를 검증했습니다. 마지막 변경의 본문9·timeout1·감사12·도움말17 재검사는 고유 사례 수에 더하지 않습니다. 최종 단일 production build에서 실제 Native/Admin HTTP57(기존 보안36+입력 경계21) 및 실제 브라우저11이 통과했습니다. 관측 프록시는 요청 도착 즉시 계수하며 차단14조건의 upstream 시도0·Native 상태 해시 불변, 인증/권한401/403 선행·초과413·지연408·정상 최대 경계·multipart·접속 중단·비밀 접두부 미기록을 확인했습니다. 브라우저는 두 격리 Native 연결을 사용했고 이번에 새 GeoServer 프로세스를 실행하지 않았습니다.

Native 소스·샘플·툴체인472 입력과 기존 실행 파일/PDB2가 같음을 확인해 Native/GeoServer126 성공 근거를 해당 범위에서 재사용했습니다. Rust 재컴파일/재검사0, 이전 근거77 불변, 샘플242·운영 데이터·기존 변경·초안·복구 키를 보존했습니다. strict i18n 기존 누락188(대부분)·185(영어), placeholder0은 그대로 남습니다. 실패한 EPERM·TypeScript·검증기303/307 기대값·감사 표시·취소 순서 기록은 보존하고 실패 또는 변경으로 무효화된 단계만 재개했습니다.

현재 완료는 요청 입력 경계의 개발 검증입니다. 정상 upstream 응답을 목표 재검증 전에 arrayBuffer로 전부 모으는 별도 소스 격차를 **A-RESPONSE-RESOURCE-BOUNDS**에 등록했으며 이것이 다음 공통 실행 단위입니다. 성공 응답/대용량 스트리밍/전체 동시성·메모리 SLO나 CAT/SEC·A단계·A~F·제품 전체 완료를 주장하지 않습니다. 패키지·설치 시험·운영 배포·외부 QA·버전/태그·커푸는 수행하지 않았습니다.

정본: `resources/verification/request-resource-bounds-qualified-20261030/RESULT.ko.md`, `contract-review.json`, `checkpoint.json`. 아래는 당시 후보의 역사적 기록입니다.

## Catalog visibility modes and embedded Node — 2026-10-30

**SCOPED_DEV_VERIFIED · A-CATALOG-VISIBILITY-MODES · baseline 6dea4c2 / 0.2.30 / Rust1.99.1 / Node24.22.2**. 새 런타임은 HIDE를 저장하고, 모드 없는 기존 보안 상태·백업은 CHALLENGE로 읽습니다. HIDE·CHALLENGE·MIXED의 목록/메타데이터/실제 데이터 접근을 분리하며 모드는 영속 저장 성공 후에만 적용합니다. 전역 레이어 REST 조회, 연결·버전에 고정된 Admin 공개 모드 변경·저장 후 재조회와 관리자 전용 도움말 샘플을 추가했습니다. 탭의 도움말이 전역 선택 연결을 대신 사용하던 결함, 보안 관리 별칭·인코딩 경로의 권한 우회, HIDE DescribeFeatureType 예외 항목 및 HTTP200 XML 범례 오류 처리를 수정했습니다.

기준 GeoServer2.27.1/c7e6e87은 그대로 고정했습니다. 최종 Native 동일 조건126과 재시작·XML·기존 백업 등6, 실제 두 연결 브라우저11, 기존 공통 보안 계약36을 현재 후보로 검증했습니다. 비교 범위는 HTTP/인증 challenge/예외 코드·locator/목록 식별자/REST 주요 필드/피처 ID/PNG·TIFF 서명입니다. 전체 RGB·알파나 모든 OGC 버전의 동등성 판정은 아닙니다. Native Debug290의 범위 결과와 마지막 수정 관련4 재검사, 관련 Release 검사, Clippy·Release 빌드가 통과했습니다. Admin 고유350은 전체 검사에서349 통과와 부하 시간 초과 lease1의 단독 통과로 확인했으며, 전체 lint·production/TypeScript 및 로드맵16 검사가 통과했습니다. 별도 검사의 재시도를 고유 사례 수에 더하지 않았습니다.

Windows·macOS의 기존 Node24.22.2 pin을 보존하고 Linux tar.gz·AppImage 입력의 누락을 수정했습니다. 모든 Linux 페이로드에 동일 런타임·LICENSE·VERSION을 포함하고 tar 설치는 시스템 Node 대신 내장24.22.2를 확인해 사용합니다. shell 문법·pin·기존 실행 파일 버전/해시를 확인한 소스 검증이며 패키지·설치 결과를 생성하거나 합격 처리하지 않았습니다.

이전 근거74와 샘플·운영 데이터·복구 키·기존 변경은 보존했습니다. 디스크 부족으로 실패한 링크는 대체된 동일 컴파일 단위 캐시2만 독점 잠금 확인 후 정리하고 재개했습니다. 실행 파일·심볼·검증 근거는 보존했습니다. strict i18n 기존 누락(대부분188, 영어185)은 남아 있고 새 모드 문구는24개 번역에 추가했습니다. 공통 upstream 자격 증명을 사용하는 연결의 사용자별 투명 위임, 모든 카탈로그·보안 기능이나 A단계 전체 완료를 주장하지 않습니다. A~F 및 전체 제품 완료는 미완료입니다. 다음 실행 단위는 **A-REQUEST-RESOURCE-BOUNDS**, 이후 OWS 계약 검토입니다. 패키지·설치 시험·운영 배포·버전/태그 변경·커푸는 수행하지 않았습니다.

근거: `resources/verification/catalog-visibility-qualified-20261030/RESULT.ko.md`, `contract-review.json`, `checkpoint.json`. 아래는 당시 후보의 역사적 기록입니다.

## Catalog/security common contracts — 2026-10-30

**DEV_VERIFIED_SCOPED_COMMON_CONTRACTS** · ASSESS-CAT-001·ASSESS-SEC-001 공통 경계를 검토하고 4개 실제 결함을 수정했습니다. 중복 dryRun 옵션을 통한 편집자의 실제 복원, 조회자의 비밀번호 해시 포함 백업 조회, 공유 upstream 관리자 인증을 이용한 편집자의 보안 API 실행을 차단했습니다. 저장된 관리자 자격 증명 파일이 손상·읽기 실패 상태이면 초기 비밀번호로 돌아가지 않고 인증을 거부하며 파일을 보존합니다.

Admin 고유349 검사(초기 로컬 lease 1실패는 새 격리 fixture에서 해당 검사만 재개), 변경 후 인증·정책9 재검사, 전체 lint 및 후속 변경 파일 lint, 격리 production/TypeScript, 실제 HTTP36, 로드맵15 PASS입니다. strict i18n의 기존 언어별188 누락은 미해결입니다. 공통 리뷰는 해시로 연결된 부분 검토이며 CAT/SEC 전체 동등성이나 A단계 완료가 아닙니다. 다음 공통 격차는 HIDE/MIXED 카탈로그 공개 모드와 스트림 입력 자원 제한, 이후 OWS 계약 검토입니다.

작업 중 다른 출시 세션의 main73c9f8b/0.2.29 메타데이터 변경을 보존했습니다. 이번 Admin production은 현재 소스로 검증했습니다. Native는 해시가 일치하는 기존0.2.28 실행 파일을 제한된 프로토콜 fixture로 재사용했습니다. Native155 입력 동일·Cargo2 파일은 버전 문자열만 변경됨을 확인했으며 현재0.2.29 Native 실행 인수로 계산하지 않습니다. 샘플242와 이전 근거를 보존했습니다. 운영 데이터·운영 서버는 변경하지 않았으며 실제 브라우저·PostGIS·새 GeoServer 차등·패키지·설치·운영 배포·커푸는 수행하지 않았습니다.

[근거·제한](resources/guides/catalog-security-20261030/RESULT.ko.md) · [공통 계약](resources/guides/catalog-security-20261030/contract-review.json) · [재개 지점](resources/guides/catalog-security-20261030/checkpoint.json). 아래 내용은 당시 후보의 역사적 기록입니다.


## Whole-product completion program — 2026-10-30

**IN_PROGRESS_WHOLE_PRODUCT** · baseline main0b4e204 + 현재 DEV 변경. core/extension/community 전체가 최종 대상이며, 과거 core 완료와 전체 제품 완료를 분리했습니다. 고정GeoServer2.27.1 Git 객체로 기존221행을 보존하고 추가77발견·419매핑후보 및 A–F 의존성/인수 백로그를 생성합니다. 후보는 확정API/완료수가 아니며 상세 계약 검토는 미완료입니다. Native 소유권19그룹/30crate 계약과 실제버전 기반 생성기 검증을 보완했습니다.

첫A단위 A-CREDENTIAL-INTEGRITY는 잘못된 키/손상 비밀의 익명 upstream 쓰기 결함을 실제 재현해503으로 차단했습니다. Admin346·전체lint/최종route lint·production/TypeScript·격리production HTTP5 PASS, 로드맵13회귀 PASS. 591입력/5248산출물 해시가 맞는 제한된 결함 영수증이며 집계기능/단계 전체 합격이 아닙니다. 기존i18n 언어별188누락은 HEAD에서도 재현됐고 C-I18N-COVERAGE로 남았습니다. 이번 안내문/노트25언어는 반영했습니다.

전체와 A–F는 미완료이며 다음은 ASSESS-CAT-001·ASSESS-SEC-001 공통계약 검토입니다. Native157입력/샘플242 보존, Rust변경·재빌드0. 실제두브라우저 전체업무/새GeoServer차등/독립QA/패키지/설치/운영배포·커푸는 미실행입니다. 아래는 당시 입력·범위의 역사적 기록입니다.

[전체 실행 계약](docs/PRODUCT_COMPLETION_PLAN.md) · [생성된 전체 지도](docs/compatibility/product-roadmap.md) · [근거·제한](resources/guides/product-completion-20261030/RESULT.ko.md) · [재개 지점](resources/guides/product-completion-20261030/checkpoint.json).


## Node.js security runtime baseline — 2026-10-29

**DEV_VERIFIED_SOURCE** · 0.2.28 · 기준 main051590d + 현재 변경. Admin의 빌드/시작·Windows 준비/등록·Linux 내장 런타임 검사에 >=24.22.2 <25 정책을 통일하고 Docker24.22.2, macOS 공식 SHA를 반영했습니다. 실제 구버전 거부/수정런타임 허용·DNS/TLS 확인, Admin고유344·전체lint·TypeScript·production build·PS2/Bash2 구문 PASS. sandbox EPERM/compile 정체는 실패 범위만 재개하고 원래 로그/캐시를 보존했습니다. 기존 설치본·시스템Node·운영·Rust는 미변경이며 패키지/설치/배포·Linux/macOS 실행 인수는 미실행입니다.

[결과·제한](resources/guides/node-security-20261029/RESULT.ko.md), [현재 입력](resources/guides/node-security-20261029/input-manifest.json). 아래는 당시 입력과 검증 범위의 기록입니다.


## Current publication persistence boundary recovery — 2026-10-29

**DEV_VERIFIED_PUBLICATION_PERSISTENCE_BOUNDARIES** · 0.2.28 · main `168f652` + 미커밋 Native/Admin 수정. 기존 실행 파일에서 읽기 불가 처리 결과가404가 되는 결함을 실제 재현했습니다. 검증된 현재 주 파일만 결과 부재를 증명하도록 수정하고, 백업만 존재/읽기 실패/실행 상태보다 새 주 파일은503으로 조회·재실행을 차단합니다. 교체 후 실패는 실행 리비전을 유지하며 동기화 신호를 보내고 재시작/기존 동기화 후 원래 키로 결과를 확인합니다. Admin에 복구 상태·후속 조치와 확인 불가/충돌의 실행 차단을 추가했습니다.

실제 전용 Server·Admin·최소 권한 PostGIS에서 저장 경계36 PASS(장애34·기준전체발행1·기본제품제어무시1), 두 브라우저4 PASS/pageerror0입니다. 쓰기/파일동기화/교체/디렉터리동기화 전후, 쓰기5단계, 백업 교체, 프로세스 중단18·실패반환16에서 카탈로그/결과는 이전 또는 새 상태의 쌍이었으며 원래 키로 WFS1피처/PNG까지 복구했습니다. 확인 불가 상태의 재실행 거부·타 계정404/이전계정409·주파일복구 후 원래 키 재개·재시작 후 반영확인과 추가 POST 없음도 확인했습니다.

Server 패키지 전체 Debug269/Release269 PASS·각8 ignored, 기본/비기본 검증 기능 all-targets 엄격 Clippy·Release build·변경 Rust 포맷 PASS. Admin342(340+2)·전체 ESLint·production/TypeScript PASS. 기존 NODE_ENV fixture 누락은 최소 수정 후 단독 typecheck·관련7·파일 lint만 갱신했습니다(중복 합산/재빌드 없음). 기존 외부 freetype/NFT 경고는 로그에 보존했습니다. 이전 근거144·샘플242·변경 없는 이전 Rust120 해시 보존. Native 기존소스2파일 수정/새2파일이며 실행 파일과 심볼은 artifacts/build의 product/fault로 분리했습니다.

Windows 프로세스 중단·저장 API 실패 검증이며 Windows 디렉터리 동기화 함수의 전후는 논리 경계입니다. 전원 손실/OS충돌·Linux/macOS fsync·다중 장비 장애·독립 QA·패키지·설치·운영 배포·커밋/푸시는 수행하지 않았습니다. 기본 제품에는 검증 제어 모듈이 컴파일되지 않습니다. 실제 DB경로/원본1행/SELECT전용역할을 확인하고 소유 브라우저·프로세스·전용DB만 종료했으며 데이터·복구 키·캐시를 보존했습니다.

[결과·범위](resources/guides/publication-persistence-20261029/RESULT.ko.md), [입력·게이트](resources/guides/publication-persistence-20261029/input-manifest.json), [타입 수정·출시 후보 인계](resources/guides/publication-persistence-20261029/RELEASE_HANDOFF.ko.md). 아래는 당시 소스와 범위의 역사적 기록입니다.

## Current full PostGIS publication target recovery — 2026-10-28

**DEV_VERIFIED_FULL_PUBLICATION_TARGET_RECOVERY** · 소스0.2.28 · main `5e0a7ad` + 미커밋 Admin 변경. 발행 작업 결과 조회의404가502로 바뀌어 같은 키 재시도를 막던 결함을 수정했습니다. 본인 서버 기록 목록에서 이전 대상도 조회 전용으로 찾고, 새 브라우저에서 서버의 실제 입력·원래 작업 키·기록 대상 버전을 복원합니다. 서버에 도달하지 않은 로컬 create 의도도 다른 기록 선택 전 이력으로 보관합니다.

실제 격리 Server A/B·Admin·최소 권한 PostGIS에서 전체6단계/WFS1피처/PNG 완료, 단계별 연결 변경6건·쓰기5단계 응답 유실·미도달404 같은 키 재시도·동시 재개/연결 변경409·Admin 중단 잠금 복구·Native 재시작을 포함한 HTTP16 PASS입니다. 두 실제 Chromium 브라우저8사례 PASS/pageerror0이며 브라우저를 실제 종료한 빈 포인터 상태에서 본인 서버 기록 선택→발행 완료,200/409 동시 재개, 이전 대상 읽기 전용, 계정/연결404·조회 전용 쓰기403, 최종 확인ACK 유실 복구, 서버 미도달 로컬 키 보관을 확인했습니다.

최종 Admin 단위339(337+2)·ESLint 경고0·production/TypeScript PASS. Node 별도 Debug/Release 시험 구성은 없으며 optimized 빌드는 별도 검증했습니다. 처음 후보 HTTP16/브라우저7은 최종 UI 키 보관 분기와 독립한 통과 근거로 보존하고 추가 브라우저1건을 최종 후보에서 실행했습니다. 사례별 빌드 ID·최종 전체 번들 해시를 기록했습니다. Native Rust122·과거 근거123파일 해시 동일, 원본 샘플242파일 변경 없음. 전용 PostGIS 원본1행 보존과 SELECT 전용 역할을 확인했습니다.

기존 Native 실행 파일을 재사용했으며 소스0.2.28 Native 재빌드를 주장하지 않습니다. Native 처리 결과 기록 후 중단/재시작을 검증했으며 Native 파일 커밋 도중 종료·다중 장비·외부DB대상교체·IdP·패키지·설치·운영 배포·독립 QA는 수행하지 않았습니다. 서버에 기록되지 않은 입력의 브라우저 데이터 자체 유실은 서버 복구 대상이 아닙니다. 소유 격리 브라우저/프로세스/DB만 종료하고 데이터·키·캐시를 보존했습니다.

[결과·제한](resources/guides/publication-targets-20261028/RESULT.ko.md), [입력·게이트](resources/guides/publication-targets-20261028/input-manifest.json). 아래 기록은 당시 소스·버전·검증 범위로 보존합니다.

## Current connection target versions and recovery protection — 2026-10-26

**DEV_VERIFIED_CONNECTION_TARGET_VERSIONS** · 0.2.27 · main `1d93db9` + 미커밋 Admin 수정. 작업 중 다른 출시 세션의 소스·버전 변경을 보존했습니다. 연결 설정 CAS와 실행 대상 세대를 분리하고 탭·요청·초안에 대상 버전을 고정합니다. 대상 변경 시 이전 요청/저장/발행을 거부하고 초안 보존·공개 연결 재확인·현재 데이터 비교/명시적 기준 갱신 후 진행합니다. 기존 기본 연결·계정/연결 키·발행 멱등성 기록을 보존하며 이전 발행 완료 단계는 조회 전용 이력으로 남깁니다.

실제 격리 Server A/B·Admin·GeoServer와 두 Chromium 브라우저 17사례 PASS/pageerror0, 실제 지연 PNG3,891바이트의 EOF 이후 이전 응답409 차단 PASS입니다. 동시 연결 수정409·저장 ACK 대기 중 변경409, 복원 후 동시 수정412·삭제 거부, SLD 재기준, 재로그인·Admin/Native 재시작, A→B→A, 다른 계정 기록404·쓰기403, 조회 전용 단추 비활성화를 확인했습니다. 초기 조회가 복원 입력을 덮어쓰던 결함과 이전 발행 기록/새 준비가 막히던 결함도 수정했습니다.

Admin 단위336(334+2), ESLint, production/TypeScript PASS입니다. Node의 별도 Debug/Release 검사 구성은 없으며 optimized 빌드를 따로 실행했습니다. 사례별 빌드 ID와 재사용 범위·최종 전체 번들 해시를 기록했습니다. Native122 Rust·기존 탭 근거18/래스터 근거81 해시 동일, 원본 샘플242파일 HEAD 대비 변경 없음, GeoServer 복사본399파일 동일입니다. 기존217·251·스타일48·범례29는 당시 조건의 근거로 보존합니다.

발행 새 검증은 기록/키와 워크스페이스 생성 단계까지입니다. PostGIS 전체 발행·IdP·Native 재빌드·패키지·설치·운영 배포·독립 QA는 수행하지 않았습니다. 브라우저 세션 소실 후 이전 포인터 fixture 재구성은 브라우저 종료 후 자동 복원 근거가 아닙니다. 소유 격리 프로세스와 브라우저만 종료하고 데이터/캐시/기존 변경을 보존했습니다.

[결과·제한](resources/guides/connection-versions-20261026/RESULT.ko.md), [입력·게이트](resources/guides/connection-versions-20261026/input-manifest.json). 아래 기록은 당시 소스와 범위로 보존합니다.

## Current tab-bound connections and map restoration — 2026-10-26

**DEV_VERIFIED_TAB_CONNECTION_ISOLATION** · 0.2.26 · main `ffba948` + 미커밋 Admin 변경. 탭의 연결 ID를 URL·서버 렌더링·API 요청에 고정하고, 탭/트리 화면 이동에서는 기본 연결 쿠키 쓰기와 전역 전환 대기를 제거했습니다. 기존 기본 연결 명시 선택은 별도로 유지합니다. 지도 중심·배율·레이어·스타일·투명도·GetFeatureInfo는 계정·연결별로 복원합니다.

실제 격리 Native·GeoServer와 Chromium 브라우저 16개 시나리오 PASS/pageerror0입니다. 두 지도 탭의 실제 클릭, BBOX·캔버스 해시·조회 복원, 기본 연결 불변·전체 전환 문구 없음, 실제 지도/조회 응답 지연 후 혼입 방지, SSR 링크·새로고침·밝음/어둠, 조회 전용 쓰기403·이전 계정 요청409·계정별 복원, 유효한 암호문을 가진 만료 세션401·재로그인, 삭제/알 수 없는 연결409를 확인했습니다. 조회 API의 이전 계정 검사 누락과 초기 지도 이동이 저장 조회를 지우는 결함을 수정했습니다.

Admin 단위324 PASS, ESLint 경고0, production/TypeScript PASS입니다. Native 소스122·기존 근거81·샘플242개 해시를 재확인했습니다. 기존217·251·스타일48·범례29 결과는 당시 입력의 역사적 근거로 보존하며 이번 Admin 후보에서 전부 다시 실행했다는 의미가 아닙니다. 기존 0.2.26 Native 실행 파일을 재사용했고 이전 바이너리와 버전 메타데이터 차이를 기록했습니다. 패키지·설치 시험·운영 배포·Native 재빌드·독립 QA는 수행하지 않았습니다.

[결과·범위](resources/guides/tab-connections-20261026/RESULT.ko.md), [입력·게이트](resources/guides/tab-connections-20261026/input-manifest.json). 아래 기록은 당시 소스와 범위로 보존합니다.

## Historical raster ColorMap parity and SLD map binding — 2026-10-26

**DEV_VERIFIED_RASTER_COLORMAP** · 0.2.25 · 시작 d70855b / 현재 main8793f61 + 미커밋 소스. 다른 세션의 Windows 경로 수정을 보존했습니다. ramp·intervals·values·항목별 투명도·수치/NaN NoData와 원본 값 조회, 범례의 유형별 배치·투명 X 기호를 구현했습니다. 실제 SLD 지도 요청의 연결 식별자 누락·종료 시 미취소도 수정했습니다.

최종 실제 HTTP217/217 PASS(지도59·범례24·조회134), 그림 크기·투명 RGB 포함 원본 RGB/알파 차이0입니다. 실제 Admin 새20 + 기존 범례18 PASS/pageerror0, 지도5쌍·범례5쌍·조회3쌍과 기존 범례4쌍 동일, 밝음/어둠 표시를 확인했습니다. 브라우저에서 발견한 범위 밖 투명 RGB 차이도 추가24조건으로 재현·수정했습니다. 기존 Native251·스타일48·범례29·예외2, 샘플242·JAR288·이전 정본46개 SHA를 보존했습니다.

전체 Rust Debug/Release 고유각1122 PASS/28 ignored 뒤 마지막 변경의 Render/WMS/Server 각426/8 ignored를 갱신했습니다(중복 합산 없음). 최종 Clippy/fmt/Native Release, Admin317/ESLint/production·TypeScript PASS입니다. 실제 소스·바이너리·번들 지문과 재사용 범위는 정본에 기록했습니다. 25개 언어 출시 원고 갱신, 소유 격리 런타임·브라우저 종료·전용 포트 해제입니다. 패키지·설치 시험·운영 배포·독립 QA·커밋/푸시는 수행하지 않았으며 전체 WMS/모든 스타일 동등성 합격이 아닙니다.

[결과·제한](resources/guides/raster-colormap-20261024/RESULT.ko.md), [입력·게이트](resources/guides/raster-colormap-20261024/input-manifest.json), [checkpoint](resources/guides/raster-colormap-20261024/checkpoint.json). 아래 범례 기록의 9ad7aa4+미커밋 표현은 당시 검증 시점이며 해당 변경은 d70855b에 포함됐습니다.

## Historical WMS legend layout and Admin request isolation — 2026-10-24

**DEV_VERIFIED_LEGEND_PARITY** · 0.2.25 · main `9ad7aa4` + 미커밋 변경. 범례14종과 확장15조건을 수정해 최종 실제 HTTP29/29의 크기·원본 RGB·알파 차이0, 미등록 스타일2건과 기존 스타일 계약48 PASS입니다. 기호/행/Rule Title·글꼴, RULE/SCALE, 투명도·빈 행, 래스터 색상표·기본 아이콘을 맞췄고 서버 범례 안티앨리어싱 기본값도 수정했습니다.

실제 Admin 두 연결18건 PASS, 기본·접두사 원본 SLD·수정 스타일·상세 범례4쌍 RGB/알파 차이0, 밝은/어두운 표시를 확인했습니다. 이전 응답·에러 혼입을 막고 재시도를 제공하며 GeoServer 첫 임시 스타일 PUT400과 접두사 SLD 검증 거부도 수정했습니다. 기존 Native251/251을 현재 실행 파일에서 갱신했고, 비동기11·래스터 브라우저4쌍은 관련 입력/근거 SHA로 재사용했습니다.

전체 Native Debug/Release 각1119 PASS/28 ignored 후 영향 범위 Style34·WMS67·Server267을 프로파일별로 갱신했습니다. Clippy/fmt/Native Release, Admin317/ESLint/production·TypeScript PASS입니다. 원본242·JAR288·동일 폰트·기존 근거51개 SHA 보존, 소유 프로세스/브라우저 종료입니다. 패키지·설치 시험·운영 배포·독립 QA는 수행하지 않았습니다. 전체 WMS/모든 폰트 계약의 합격 주장은 아닙니다.

[결과·범위](resources/guides/legend-parity-20261024/RESULT.ko.md), [입력·재사용](resources/guides/legend-parity-20261024/input-manifest.json), [checkpoint](resources/guides/legend-parity-20261024/checkpoint.json). 아래 기록은 당시 소스와 검증 범위로 보존합니다.

## Historical WMS style identity and positive raster — 2026-10-24

**DEV_VERIFIED_STYLE_RESOLUTION** · 0.2.25 · main `0fe5c16` + 미커밋 변경. 시작446cf5a 이후 다른 세션의 릴리스 메타데이터를 보존했습니다. 기본 작업 공간을 가져와 외부 WMS 이름의 기본/전역/로컬 해석을 맞추고, 레이어·그룹에 저장된 스타일 참조는 재해석하지 않도록 분리했습니다. 그룹 전역 참조가 바뀌는 실제 지도26,761픽셀 회귀도 재현·수정했습니다. Admin에 기존 패턴의 레이어 범위 이동을 추가했습니다.

실제 스타일 계약48 PASS(지도 RGB·알파/조회 의미/범례 주 색상·예외), DEM/RGB 실제 표시·값 조회4쌍 일치, 최종 Native251/251 보존·비동기11 PASS·pageerror0입니다. **범례14종의 크기·기호·글꼴 픽셀 배치는 여전히 다르며 전체 범례 이미지 동등성을 주장하지 않습니다.** Native 전체 Debug/Release 각1116 PASS/28ignored 이후 Catalog각24·최종WMS/Server각333/8ignored를 갱신했습니다(중복 합산 없음). Clippy/fmt/Native Release build, Admin316/lint/최종productionbuild·TypeScript PASS입니다.

원본·Native샘플242개·참조JAR288개 SHA 보존, 유효 참조 원문 재사용, 소유 런타임·브라우저 종료와 전용 포트 해제를 확인했습니다. 패키지·설치 시험·운영 배포·커밋/푸시 없음, 독립QA/전체WMS 합격 아님. [결과·제한](resources/guides/style-scope-20261024/RESULT.ko.md), [입력·재사용](resources/guides/style-scope-20261024/input-manifest.json), [checkpoint](resources/guides/style-scope-20261024/checkpoint.json). 아래 기록은 당시 소스·범위로 보존합니다.

## Historical Admin map interaction and response isolation — 2026-10-24

**DEV_BROWSER_VERIFIED** · 0.2.24 · baseline main `c5a5d123966294203280f701deb04afd43fbeded` + 미커밋 변경. 실제 조회·카탈로그 응답 역전 2건을 재현하고 최신 요청/연결 확인·취소·이전 bitmap 제거·쿠키/요청 연결 불일치 409를 구현했습니다. 워크스페이스 스타일도 명시해 두 연결의 대상을 일치시켰습니다.

최종 Admin build/TypeScript·전체 lint 및 변경 lint PASS, 고유 단위316 PASS. 실제 두 연결의 기본/확대/이동/점선/스타일/1100px 지도6쌍 RGB·알파 차이0 + 조회6쌍 의미 일치입니다. 최종 비동기8건·추가 두 탭/이미지 역전/오류3건 PASS, pageerror0. 추가 빈 래스터 화면 비교4쌍은 양성 콘텐츠 검증으로 세지 않습니다. 현재 Native 실행 파일로 HTTP259개를 갱신해 제품251/251 및 기존251/251 보존을 확인했습니다. Rust 소스·폰트와 샘플242개·참조 JAR288개 해시를 확인하고 유효한 기존 근거를 재사용했습니다.

소유 격리 런타임·브라우저 종료 및 포트 해제 확인. 운영 데이터·기존 변경·증거 보존, 패키지·설치 시험·운영 배포·커밋/푸시 없음. 독립 QA/전체 GeoServer 기능 합격이 아닙니다. [결과·범위](resources/guides/map-ui-isolation-20261024/RESULT.ko.md), [입력·재사용](resources/guides/map-ui-isolation-20261024/input-manifest.json), [checkpoint](resources/guides/map-ui-isolation-20261024/checkpoint.json). 아래 기록은 당시 소스와 범위로 보존합니다.

## Historical sample map remainder parity — 2026-10-24

**SCOPED_MAP_PARITY_VERIFIED** · 0.2.23 · main `613f60d40290d7c6fac6aae3e9cfc69db06caeeb` + 미커밋 변경, candidate31. 이전 미완료 17건을 모두 해결했습니다. 고정 지도33/33·확장 지도108/108의 보이는 원본 RGB/알파 차이0, 유효 GetFeatureInfo110/110 의미 일치, 제품 유효251/251 및 기존 성공234/234 보존입니다. `--product-strict --preservation-strict` 종료0입니다. 양쪽 투영 거부8건·환경 대조33건과 숨은 투명 RGB 차이10건을 별도로 보존하며 전체 RGBA 바이트 동일성으로 확대하지 않습니다.

읽기 crop·float Warp 타일, 배율·세계 조회·역 affine 작은 도형, 조건부 도시 기호·표시 공간, 라벨 충돌/후광/FreeType 줄 간격, 순환 선의 잘린 조각 이음과 짧은 선분의 화면 변환을 수정했습니다. 최종 Release HTTP259개를 갱신했습니다. 영향 범위 고유 Debug/Release 각각452 PASS·기존8 ignored: 현재 Render88/WMS64/Server266 + 입력 불변 Style34 재사용. Clippy all-targets·fmt·Native Release build PASS, 래스터 경계483셀 포함. 원본·복사·pristine 샘플242파일과 원본 GeoServer288 JAR SHA 보존, 예상 밖 데이터 변경0, 소유 격리 프로세스·터널 종료입니다.

Admin/브라우저·설치/패키지·운영 배포·커밋/푸시는 이번 작업에서 실행하지 않았습니다. 지원25언어 다음 판 노트를 갱신했습니다. [결과·범위](resources/guides/map-remainder-20261023/RESULT.ko.md), [입력·검사 SHA](resources/guides/map-remainder-20261023/input-manifest.json), [checkpoint](resources/guides/map-remainder-20261023/checkpoint.json). 아래의 17개 미완료·0.2.22 표현은 당시 검증 시점의 기록으로 보존합니다.

## Historical header dropdown layering — 2026-10-23

**DEV_BROWSER_VERIFIED** · main `9049526` + 미커밋 변경. 상단 메뉴 잘림·본문 뒤 겹침과 모바일 연결·공지 메뉴의 화면 밖 배치를 수정했습니다. 실제 샘플 지도 위 1600/1100/390px·양 테마 16건, 원래 잘림 재현, 연결 관리 이동, Esc/바깥 클릭, pageerror 0을 확인했습니다. Admin 단위 고유 310 PASS(샌드박스 rename 실패 13건만 재개), 전체 lint 및 변경 파일 lint, 최종 production build/TypeScript PASS. Native·기존 지도 검증은 변경하지 않았고 GeoServer 동등성 미완료 17개 상태는 유지합니다. 운영 배포·패키지·설치 시험 없음. [근거와 제한](resources/guides/header-dropdown-20261023/RESULT.ko.md).

## Historical map interaction parity — 2026-10-23

**INTERACTION_VERIFIED_PARITY_OPEN** · 0.2.22 · main `9049526bf440d113571c5b8e809394bdf8b5e8a0` + 미커밋 수정, candidate16. 고정 지도 33/33과 유효 조회 110/110이 일치합니다. 확장 지도는 91/108로 **17개 미완료**이며 전체 GeoServer 동등성 게이트는 실패입니다. 제품 유효 234/251, 기존 성공 보존 234/234, `--product-strict` 종료 1 / `--preservation-strict` 종료 0입니다. 양쪽 투영 예외 8개와 TIFF IFD가 다른 이전 환경 대조를 성공 수와 분리합니다.

실제 Admin 두 연결의 국가·점선·Arc_Sample 30개 조작, 지도 12쌍 RGB·알파 0, 조회 3쌍 의미 일치, pageerror 0을 최종 실행 파일에서 확인했습니다. 두 단계 래스터 여백·WarpGrid 범위·확대 분기, 조회 캔버스의 작은 형상·pure stroke·날짜변경선, 폴리곤 라벨 묶음·여러 줄 기준선을 수정했습니다. Arc/Img 확대는 일치하고 DEM·라벨 차이는 줄었으나 Pk 확대 등 잔여 차이는 해결로 표시하지 않습니다.

Rust 영향 범위 Debug/Release 각 고유 470 PASS·기존 8 ignored, Clippy/fmt·Native Release build PASS. 최종 WMS/Server325를 갱신하고 입력 SHA가 같은 상위145개를 재사용했습니다. Admin 기존 standalone의 기능 검증 재사용이며 버전 메타데이터 차이를 기록했습니다. 원본·Native 복사·pristine 샘플242개 SHA 보존, 소유 runtime/브라우저 종료, 패키지·설치 시험·운영 배포·커밋/푸시 없음. [상세 결과·미완료 목록](resources/guides/map-interaction-20261023/RESULT.ko.md), [입력과 검사 SHA](resources/guides/map-interaction-20261023/input-manifest.json), [재개 checkpoint](resources/guides/map-interaction-20261023/checkpoint.json). 아래 기록은 당시 범위로 보존합니다.

## Historical fixed-sample render parity — 2026-10-23

**SCOPED_RENDER_PARITY_VERIFIED** · 0.2.22 · `59f9b1fe` + 미커밋 소스. 최종 격리 Release HTTP에서 **지도 33/33개 보이는 원본 RGB·알파 0 차이**, GetFeatureInfo 60개 의미 일치, Img_Sample 640×480 포함 추가 래스터 4개 full RGBA 0 차이입니다. 기존 기준 투영 예외 4개는 제외합니다. 극지 교차 링 순서·Shapefile 화면 치환·얇은 면·단일 MultiPolygon 구멍·글꼴 고정 소수점 간격을 보정했습니다.

현재 영향 범위 Debug/Release 각각 **417 PASS / 기존 8 ignored**, 관련 all-targets Clippy·fmt·Release 빌드 확인. 원본/격리 샘플 242파일 및 원문 기준 SHA 보존, 현재 입력·실행 파일 해시 연결. 고정 샘플 요청의 판정이며 모든 GeoServer 동작의 전역 동등성은 주장하지 않습니다. 운영 변경·새 Admin 브라우저·Linux 제품 빌드·패키지/설치·배포·커밋/푸시 없음. [현재 원인·범위·실제 근거](resources/guides/render-parity-20261023/RESULT.ko.md). 아래 이전 기록은 당시 범위로 보존합니다.

## Historical render recovery parity — 2026-10-22

**RENDER_RECOVERY_IMPROVED_PARITY_OPEN** · 0.2.22, `59f9b1fe` + 미커밋 소스. Img_Sample 640×480 271→0 RGBA 차이이며 추가 투영/지리 지도·DEM 팔레트도 0입니다. 지도 33개 중 **9개 일치·24개 잔여**로 전체 동등성은 미완료입니다. 타일 경계, 읽기 축약·좌표 매핑, 선/면/점선 커버리지·색 합성, 대체 글꼴·점 기호·라벨 충돌 순서를 수정했습니다. 증가한 차이와 남은 원인도 합격 처리하지 않습니다.

Debug 고유 1056 PASS/28 ignored, Release 고유 1056 PASS/28 ignored(유효 이전 범위 재사용 및 영향 검사 갱신), Clippy/fmt·Release 빌드·격리 HTTP 비교. 원본/격리 242파일 SHA 불변, GFI 60 의미 결과 재사용·기준 투영 예외 4 제외. 운영 변경·패키지/설치·배포·새 Admin 브라우저·커밋/푸시 없음. [현재 근거·입력·잔여 목록](resources/guides/render-parity-continuation-20261022/RESULT.ko.md). 아래 이전 결과는 당시 범위로 보존합니다.

## Historical sample render parity — 2026-10-22

**RENDER_IMPROVED_PARITY_OPEN** · 0.2.22, main `59f9b1f` + 미커밋 수정. Img_Sample 원본 JPEG·로컬 TIFF·WCS 원본 격자 RGB 587,834픽셀 일치. 원래 320×240 EPSG:3857 및 추가 EPSG:4326 지도는 RGB·알파 일치, ne:world 렌더링 오류는 수정되어 33개 지도 모두 PNG입니다. 4개 정확 일치·29개 픽셀 차이 및 추가 640×480 잔여는 미완료로 유지합니다. 팔레트·투명색·WorldImage 읽기/재투영·SLD 표현식·글꼴/라벨·선 접합/안티앨리어싱 작업 한도를 수정했습니다.

Debug/Release 고유 1041 PASS / 28 ignored, 전체 Clippy·최종 Release 빌드 성공. 유효한 사례를 재사용하고 영향 범위·미실행 단계만 재검사했습니다. 기존 GetFeatureInfo 60 의미 비교를 재사용하며 GeoServer 자체 4 투영 예외는 제외합니다. 원본/격리 샘플 242파일 SHA 불변. 동시 세션의 0.2.22 준비 커밋과 기존 자료 보존. 운영 변경·새 Admin 브라우저 검증·패키지/설치 시험·배포·커밋/푸시 없음. [현재 결과·남은 차이·입력 해시](resources/guides/render-parity-20261022/RESULT.ko.md). 아래 기록은 당시 범위로 보존합니다.

## Current sample WMS query fixes and rendering gaps — 2026-10-22

**API_RESULTS_VERIFIED_RENDER_PARITY_OPEN** · source `9f4c7fc` + 미커밋 수정, Native/Admin 0.2.21. GeoServer 2.27.1을 기준으로 공통 추가 샘플 27개와 기존 경계선 대조군을 비교했습니다. 클릭 격자/검색 범위·원본 래스터 셀/밴드·NAD27 변환·ID/CRS/형상 직렬화·날짜변경선·그룹 수 제한·점 심볼 조회를 수정했습니다. Admin은 BUFFER/FORMAT_OPTIONS를 보존하고, 속성 라벨/투명 색상 합성/선 AA와 명시적 cap도 수정했습니다.

유효 조회 60개에서 피처 수·ID·업무 속성·래스터 값·형상 구조 일치. 추가 샘플 투영 좌표 36,110개 최대 차이 0.0001558764m이며 비트 단위 일치는 주장하지 않습니다. 극점을 포함하여 GeoServer도 오류를 반환한 4개는 제외하고 EPSG:4326 양성 대조군 2개를 추가했습니다. 지도 33개는 1개만 가시 픽셀이 정확히 같고 32개는 차이가 남아 **지도/GeoServer 전체 동등성은 미완료**입니다. 폰트·라벨 배치·래스터 재투영/리샘플링·스트로크/AA의 후속 분리가 필요합니다.

Rust 1.99.1 Windows Debug/Release 각각 고유 1,023 PASS·기존 28 ignored, 전체 Clippy·최종 Native Release build PASS. Admin 고유 310검사·ESLint·production build/TypeScript PASS. 변경 전 유효 검사와 기준 응답을 재사용하고 변경된 의존성/요청만 갱신했습니다. 샌드박스 파일/통신 제한은 실패 단계만 격리 fixture로 재개했습니다. 원본/복사 샘플 242개 해시 보존·추가 파일 0·소유 포트 반환 확인. 지원 25언어 다음 판 노트 갱신. 운영 변경·배포·설치/패키지·커밋/푸시·독립 QA는 수행하지 않았습니다. [실제 범위·응답·검사·남은 차이](resources/guides/sample-parity-20261022/RESULT.ko.md). 아래 기록은 당시 범위로 보존합니다.

## Live WMS map and GetFeatureInfo parity diagnosis — 2026-10-22

**DIAGNOSED_LIVE_WMS_PARITY_GAPS** · source 9f4c7fc, actual TASTEGEO0.2.21 / GeoServer2.27.1. 103의 실제 두 연결에 동일 GET을 전송했습니다. GeoPackage·SLD SHA동일, 전체390피처의 업무 속성/형상 구조 동일. GetFeatureInfo 기본/0 버퍼는1개 대3개, 명시5는같은3개이나 ID/CRS/스키마 직렬화 차이가 남습니다. 지도 주요 차이는 안티앨리어싱이며 끄면 점선 표시차365→11픽셀, 실선54픽셀 잔여. Admin BUFFER 중계 누락도 소스에서 확인했습니다. 제품 수정·운영 반영·픽셀 동등성 합격이 아닌 진단 결과입니다. 기존 운영/소스/근거는 보존했습니다. [조건·원인·원문응답·이미지](resources/guides/map-parity-20261022/RESULT.ko.md). 아래 과거 통과는 당시 검증 범위로 보존합니다.

## Current Admin tree selection stability — 2026-10-22

**DEV_VERIFIED_ADMIN_TREE_SELECTION** · base 3720a42 + 미커밋 Admin 수정. 같은 연결의 트리 노드 선택 때 안내 줄 삽입·본문 숨김·중복 refresh로 인한 깜박임을 수정했습니다. 선택 쿠키 직렬화·응답 유실 복구·실제 서버 전환 차단은 유지합니다. Admin 고유308검사·ESLint·프로덕션 빌드/TypeScript와 격리 Windows Chromium 6사례 PASS. 원본/복사 샘플 242파일 불변, 기존 배포용 Native 해시 고정 재사용. 아래 과거 기록은 당시 범위로 보존합니다. 운영 브라우저·배포·설치·새 Rust 빌드는 인증하지 않습니다. 지원25언어 다음 판 원고 갱신. [근거와 정확한 범위](resources/guides/tree-selection-flicker-20261022/RESULT.ko.md).


## Current boundary line dash rendering — 2026-10-21

**DEV_VERIFIED_BOUNDARY_DASHES** · main `bca8aaa` + 미커밋 변경. GeoServer 샘플 SLD의 `stroke-dasharray`는 파싱되지만 렌더러에서 무시되어 실선으로 그려지던 결함을 수정했습니다. 네 축척의 점선/간격, 꼭짓점·화면 밖 위상 유지, 독립 선 조각, 홀수/0/소수 배열과 작업 한도를 검증했습니다. SLD·샘플 원본은 변경하지 않았습니다.

2026-10-22 사용자용 다음 판 원고 `docs/releases/next.md`에 이 수정의 한국어 원문과 지원 번역 24개를 반영했습니다. 원고 갱신은 출시/운영 반영을 뜻하지 않으며 문서 계약·공백만 검사했습니다.

Rust1.99.1 Windows Debug 고유1,018 PASS/28 ignored(렌더러25 재사용 + 나머지993), 렌더러 Release25·Release 라이브러리 빌드·전체 Clippy/fmt·Native0.2.20 Debug 빌드 PASS. 전후 실행 파일의 실제 WMS 세계·아시아·한반도 PNG6개를 비교하고 수정 후 점선 표시와 원본/복사본242파일 불변을 확인했습니다. 디스크 부족·PDB 실패 단계만 재개했으며 캐시 보존/복원 상태를 근거에 기록합니다.

Admin/탭 개선·운영103/사이트 적용·새 Native Release·설치/배포·GeoServer 전체 픽셀 동등성·독립QA를 인증하지 않습니다. 기존 변경과 서비스 진단 근거를 보존하고 커밋·푸시하지 않았습니다. [결과·이미지·정확한 범위](resources/guides/boundary-dashes-20261021/RESULT.ko.md).

## Current Linux service transition and runtime diagnostics — 2026-10-21

**DEV_VERIFIED_LINUX_SERVICE_DIAGNOSTICS** · main16ae9d4 + 최종 서비스 전환 보완/근거 문서. 동시 세션의 0.2.20 준비 커밋을 보존했습니다. Admin0.2.20 Linux production build/TypeScript PASS, 실제 서버는 해시 확인한 기존 Native0.2.19를 재사용했습니다. 아래 날짜별 기록은 당시 입력·실행 범위로 보존합니다.

구 유닛 파일 유실/구 실행파일 잔존, 현재 서비스의 실행파일 교체, 포트 충돌, 중지 실패, 시작 지연, 동시 실행/중단 후 재개를 보호합니다. Admin 관리자 전용 로컬 진단은 설치·응답 버전과 샘플 파일/설정/등록 상태의 원인·조치를 표시하며 외부 오류 본문·비밀 값·내부 경로를 반환하지 않습니다.

Admin 단위304개(샌드박스 EPERM 실패 파일만 재개, 유효 성공 재사용)·lint·현재 Linux build/TypeScript, 전환 단위10개, 실제 격리 systemd/Native/wrapper11개, Chromium 업무10개+실제 양테마2개 PASS. 원본242개 파일 해시 보존, 소유 컨테이너/네트워크/중계 종료. 운영103 변경·제품 패키지 생성/설치 시험·추가 커밋/푸시 없음. 신규 Rust1.99.1/Native0.2.20 빌드 및 독립 QA 합격으로 승격하지 않습니다. [근거와 재사용 범위](resources/guides/service-diagnostics-20261021/RESULT.ko.md).

## Current recovery actions — 2026-10-21

**DEV_VERIFIED_RECOVERY_ACTIONS** · main70614a3 + 미커밋 변경 / Admin0.2.19·Native0.2.15 실행. 피처/발행 복구 목록의 상태 조회(GET)와 후속 조치를 연결하고, 피처 결과 조회/명시적 동일 키 재시도를 분리했습니다. 발행 레이어 수정/삭제도 원래snapshot과 비교합니다. owner/연결·원래키·세대·완료단계를 보존합니다.

Admin301·전체/영향lint·최종 production build/TypeScript PASS. 실제 격리 Server/Admin/PostGIS·두 Chromium17종(초기빌드11·최종6, 입력/해시별 재사용) PASS: 모두 닫기·만료/재로그인·유실 후 GET/무중복·복원 후 수정/삭제409·발행 기준 갱신·계정/연결격리·양테마/390px·원본 checksum 보존. 소유4포트 종료, 운영/설치/실제IdP/독립QA/신규Rust컴파일러·Native0.2.19 합격은 별도. 커밋·푸시 없음. [결과·근거·재사용 범위](resources/guides/recovery-actions-20261021/RESULT.ko.md).

## Rust toolchain 1.99.1 — 2026-10-21

도구·설정 전용 변경: Windows/102에 Rust·Cargo 1.99.1 실행 및 clippy/rustfmt 구성 요소 확인.
제품 pin과 OCI builder의 공식 이미지 digest·검사 설정을 1.99.1로 맞췄다.
공용 툴체인 탐색·구문·소스 정책 검사는 수행하며 앱/OCI 빌드·패키징·설치·게시는 실행하지 않는다.
기존 실행 작업·패키지·체크포인트·검증 근거는 보존하며 이전 컴파일러의 앱 합격을 새 버전 합격으로 승격하지 않는다.

## Tree hierarchy alignment — 2026-10-21

DEV_VERIFIED · main41f518a + 미커밋 변경 / Admin0.2.18. 서버·분류·항목의 단계당20px, 화살표/아이콘/글자 칸을 통일하고 없음·로딩·오류를 자식 위치에 정렬했습니다. Admin296·전체lint·production build/TypeScript·실제 Chromium7 PASS. 트리/상태는 fixture이며 운영/Native/DB/설치/QA 합격이 아닙니다. 기존 스테이징 자료/변경 보존, 커밋·푸시 없음. [근거](resources/guides/tree-hierarchy-20261021/RESULT.ko.md).

## Linux build source path — 2026-10-21

설정 전용 변경: 공용 정책에 따라 Linux sourceRoot를 /mnt/data/build/tastedev-release-sources로 통일.
102의 기존 소스·패키징 출력·검증 근거는 checksum/메타데이터 검증 후 이전했다.
제품 버전·실행 코드·서비스·공개 패키지는 변경하지 않았으며 앱 빌드·설치 시험은 실행하지 않았다.
공용 경로·스키마·orchestration 검사 통과. 기존 동시 작업과 근거는 보존했다.

## Current 0.2.17 workspace draft isolation

**DEV_VERIFIED_WORKSPACE_DRAFTS** · main ead4a0f + 미커밋 변경. 작업 탭/카탈로그 창 닫기와 초안 삭제를 분리하고 탭·선택 상태를 계정별로 저장합니다. 빈 작업 영역에서 본인·현재 연결의 카탈로그/SLD/피처/발행 초안을 원래 서버·주소·버전으로 복원합니다. 미확정 피처/발행 키는 목록에서 삭제하지 않습니다.

Admin 고유296 단위·전체/영향 lint·최종 production build/TypeScript PASS. 실제 격리 Native6980/Admin3350·두 Chromium 컨텍스트 고유18 PASS(성공응답 mock 없음): 모두 닫기·새로고침·계정/연결 전환·실제 만료401/재로그인·복원 후 수정412/삭제404·명시 비교 후200·초안 삭제/캐시 제거·SLD 이름 격리·양 테마/390px. 피처/발행 목록의 미확정 의도 보호는 단위 범위이며 전체 PostGIS/발행 업무를 재인증하지 않습니다. Native0.2.15 hash 재사용/Admin0.2.17 조합으로 운영/설치/독립QA/실제IdP 합격이 아닙니다. 기존 변경과 근거 보존, 소유2포트 종료, 커밋·푸시 없음. [상세 결과·범위·실패 재개](resources/guides/workspace-drafts-20261020/RESULT.ko.md).

## Related 0.2.17 empty workspace — 2026-10-20

DEV_VERIFIED · ead4a0f + 미커밋 변경. 마지막/모든 탭을 닫으면 빈 작업 영역을 유지하고 대시보드는 명시적으로 엽니다. Admin292·lint·production build/TypeScript·격리 실제 Chromium6 PASS. 연결/트리는 fixture이며 Native/DB/설치/QA 검증은 별도입니다. 기존 발행 변경 보존. [결과와 근거](resources/guides/empty-workspace-20261020/RESULT.ko.md).

## Related 0.2.17 publication wizard recovery — 2026-10-20

**DEV_VERIFIED_PUBLICATION_WIZARD_RECOVERY** · 초기f26f0bc + 현재ead4a0f/이번 미커밋 변경. 새 /admin/catalog/publish와 기존 REST 도움말에 계정·연결별 입력/선택기록/생성 의도 복구를 연결했습니다. 생성 응답 유실은 원래 ID로 조회하고 미확정 단계는 Native receipt GET 후 확정404일 때만 원래 키로 재시도합니다. 연결 지문·owner/서버 ID·revision/lease·완료 리소스/저장소ETag로 잘못된 대상·중복 실행·동시 변경을 차단합니다.

Admin고유292/전체+새파일lint/production build·TypeScript PASS. 실제 격리 Native6960·Admin3340·PostGIS5578·장애프록시6961·두 독립 Chromium22고유 PASS(성공응답mock 없음): 만료/재로그인·계정/연결·생성/커밋응답유실·Admin중단·중간실패/동시단계/수동레이어변경·readonly·양테마390px·원본checksum보존. 성공단계 재사용과 하네스/외부DB메타데이터 조건 수정 뒤 남은 검사 재개를 기록했습니다.

Admin0.2.17/Native0.2.15 실행 조합입니다. Rust 동작소스/의존성은 같고 제품버전 메타데이터만 달라 기존 실행파일/검증을 재사용했으며 Native0.2.17 산출물 합격이 아닙니다. 새 워크스페이스/단일PostGIS·EPSG:4326 기존테이블 계약이며 기존 파일/GeoServer 저장소 마법사 전체·외부 스키마 자동갱신·다중장비/실제IdP/운영/설치/QA/출시는 별도입니다. 별도 릴리스ead4a0f·운영데이터·기존근거 보존, 소유4포트 종료, 커밋·푸시 없음. [결과·계약·근거](resources/guides/publication-wizard-20261020/RESULT.ko.md).

## Historical SLD commit handoff — 2026-10-20

이번 커밋은 전용 SLD 편집기의 계정별 초안 복구·조건부 저장과 검증 근거를 함께 포함합니다. 아래 미커밋/커푸 미실행은 검증 당시 기록입니다. COMMIT_CONTEXT.json에 입력·산출물·로그 재대조와 Admin0.2.16/Native0.2.15 검증 조합을 기록했습니다. 기존 릴리스 준비0140712를 보존했으며 설치·패키징·배포는 실행하지 않았습니다.

## Related 0.2.16 dedicated SLD draft recovery — 2026-10-20

**DEV_VERIFIED_SLD_DRAFT_RECOVERY** · main0140712 + 이번 미커밋 변경. 전용 SLD 초안을 owner·서버·화면별로 분리하고 원래 baseline/version을 보관해 만료·재로그인 후 복원합니다. 현재 스타일 비교와 명시적 기준 갱신, 조건부 POST/PUT으로 동시 수정·삭제·재시작 전 요청을 차단합니다. 알려진 비밀 값 보관 제외/표시자 저장 차단, quota 실패 안내, 미리보기·주제도 선택의 계정 분리와 임시 이름 분리를 적용했습니다.

Admin고유288/전체+최종범위lint/최종production build·TypeScript PASS. 실제 격리 Native6940·Admin3330·두 Chromium 컨텍스트22고유 PASS(응답mock 없음):200/201·401·403·404·409·412·428/재로그인/계정·연결/삭제·재시작/양테마390px. Native 동작 소스/로그/실행파일 해시를 확인하고 제품 버전 메타데이터 차이를 기록해 D/R각1014·28ignored와 lint/fmt/build를 재사용했습니다. 이번 실행 조합은 Admin0.2.16·Native0.2.15이며 Native0.2.16 산출물 검증은 별도입니다. 실패·입력 수정 게이트만 재개했습니다.

전체 카탈로그 version이며 저장 성공 후 추가 편집은 현재 기준을 다시 확인합니다. sessionStorage 한도/계정감지 지연·미지원 연결/임시 정리 실패의 한계를 기록했습니다. 실제 지도·주제도 전체 흐름, 발행마법사/일괄·실제IdP·운영/설치/QA/출시는 별도 범위입니다. 기존 변경·근거·운영 데이터 보존, 소유 프로세스 종료, 커밋·푸시 없음. [결과와 근거](resources/guides/sld-drafts-20261020/RESULT.ko.md).

## Historical commit handoff — 2026-10-20

이번 커밋은 카탈로그 초안 복구와 트리 빈 상태 들여쓰기 소스·검증 근거를 함께 포함합니다. 아래 미커밋/커푸 미실행은 검증 당시 기록입니다. 입력·산출물·원본 로그를 다시 해시 대조했고 각 근거의 COMMIT_CONTEXT.json에 범위와 재사용을 기록했습니다. 설치·패키징·배포는 실행하지 않았습니다.

## Tree empty-state indentation — 2026-10-20

공통 트리의 없음 표시를 실제 자식 라벨과 같은 깊이로 수정했습니다. 네임스페이스·워크스페이스·중첩 폴더의 좌표(x91/x91/x105, 부모x77)와 양테마를 격리 production Admin/Chromium에서 확인했습니다(tree/status fixture). 변경파일lint/새build·TypeScript PASS, 입력 불변 Admin285 unit·Rust 성공근거 재사용. 앞선 초안 구현·근거 보존, 운영/설치/커푸 없음. [근거](resources/guides/tree-empty-indent-20261020/RESULT.ko.md).

## Related 0.2.15 account-bound catalogue drafts — 2026-10-20

**DEV_VERIFIED_CATALOG_DRAFT_RECOVERY** · main3197f3f + 이번 미커밋 소스. 공통 ResourceManager 편집창을 owner·연결·화면별 초안으로 전환하고 만료·재로그인 복원/타 계정 비노출/인식 가능한 비밀 값 보관 제외를 구현했습니다. 현재 데이터 비교와 명시적 기준 전환 후에도 Native mutation gate가 generation/incarnation을 원자적으로 검사해 동시 수정·삭제·재시작 전 요청을 차단합니다. 미지원 연결은 보호 저장428로 거부합니다.

Rust 전체 Debug/Release 고유각1014 PASS·28 ignored, 최종 범위Debug4/전체Clippy/fmt/Native Release build PASS. Admin285/전체+최종범위lint/최종production build·TypeScript PASS. 실제 격리 Native6920·Admin3322·두 Chromium 컨텍스트23고유사례 PASS(응답mock 없음): 세션401/owner409/readonly403/경합412/삭제404/미지원428·재로그인·비밀값·재시작·양테마390px. 성공 범위는 재사용하고 권한/하네스 선택자 실패만 재개했습니다.

전체 카탈로그 version으로 보수적으로 충돌합니다. 전용 SLD 편집기·발행 마법사·일괄 작업의 초안 UI 전환, 모든 리소스 실제CRUD, 즉각적인 다른 탭 소거, 실제IdP/DB/운영/QA/설치/출시는 별도 범위입니다. 기존 무조건 REST 연동은 호환성을 유지합니다. 기존 소스·운영 데이터·근거 보존, 소유 프로세스/포트 종료, 커밋·푸시·배포 없음. [결과·정확한 검증 범위](resources/guides/catalog-drafts-20261020/RESULT.ko.md).

## Historical source and evidence handoff — 2026-10-20

구현 소스는 다른 세션의 `106fb3a`(0.2.15)에 이미 커밋됐습니다. 아래0.2.14/미커밋/커푸 미실행 표기는 당시 검증 기록입니다. 현재 카탈로그 검증 입력407개 중 package/package-lock의 version 필드만 달라졌으며 나머지 입력은 해시가 일치합니다. 이번 인계 커밋은 두 검증 근거 폴더와 이 안내를 추적하며, 앱 재컴파일·설치·운영 검증을 추가로 주장하지 않습니다. 각 근거 폴더의 COMMIT_CONTEXT.json에서 연결을 확인할 수 있습니다.

## Related 0.2.14 catalog loading and application tabs — 2026-10-20

**DEV_VERIFIED_CATALOG_LOADING_AND_APP_TABS** · baseline `72b0a39` + 기존 연결 전환 미커밋 변경 보존. 기존 운영 빌드에서 네임스페이스 1.2초483회 반복 조회와 삭제된 서버 ID에 묶인 연결 관리 탭 이동 실패를 재현했습니다. 공통 useTabState의 객체/배열 초기값 참조를 고정하고 ResourceManager 조회를 범위 값에만 의존하도록 했으며 이전 요청 취소·늦은 결과 배제를 추가했습니다. 연결 관리/비교/마이그레이션 탭은 앱 소유로 통일하고 기존 중복 탭을 병합합니다.

Admin전체282PASS(새 회귀3 포함), 전체ESLint+불필요한 주석 제거 후 해당 파일lint PASS, 새production build/TypeScript PASS. 공통 목록11종은 최초1회 후 추가 요청 없이 안정됐고, 목록/공통탭18사례와 기존 연결 전환20사례를 같은 운영 빌드에서 검증했습니다(공통 익명 인증1개를 제외한 고유37). 첫 하네스의 제목 기대값 오류 후 통과한 목록11종은 재사용하고 나머지만 재개했습니다. 상태/카탈로그 응답은 브라우저 fixture이며 실제 Admin 인증·쿠키·라우팅·저장을 사용했습니다. Native/PostGIS/운영·설치 합격과 구분합니다. 소유3320종료, 기존 변경/근거/운영 데이터 보존, 커밋·푸시 미실행. [결과·정확한 범위](resources/guides/catalog-navigation-20261020/RESULT.ko.md).

## Related 0.2.14 server selection consistency — 2026-10-20

**DEV_VERIFIED_SERVER_SELECTION_CONSISTENCY** · baseline `72b0a39` + 현재 미커밋 입력. 연결 선택의 쿠키 쓰기를 탭 안에서 직렬화하고 대기를 마지막 요청으로 합칩니다. 최종 성공 후 노드·속성·본문을 확정하며 실패·응답 유실 시 이전 연결을 복구합니다. 복구 실패는 본문을 차단하고 재선택·로그인을 안내합니다. 오래된 목록 응답과 전환 중 잘못된 탭 등록을 막습니다.

push/refresh 동시 실행의 뒤로가기 결함과 화면 로딩 중 후속 선택 실패 시 이전 본문 노출을 실제 재현·수정했습니다. Admin고유279(새 큐8 포함)·전체+변경범위ESLint·최종production build/TypeScript PASS. 전용3318 최종브라우저20고유사례 PASS. 실패한 임시파일 권한 게이트만 경로·권한을 바로잡아 재개했고, 이후 import가 바뀐8개만 재검사했습니다. Node/tsx에는 별도 Debug/Release 모드가 없어 중복 구성을 만들지 않았으며 운영 빌드 브라우저 검사를 구분했습니다.

상태 probe는 fixture이며 Native/PostGIS/실제IdP/다중탭 동시선택/운영·설치·배포 합격은 아닙니다. 기존 auth 관련12입력은 현재 기준커밋과 비교해 보존했습니다. 과거0.2.13 기록과 패키지 메타데이터 차이는 별도로 기록했으며 과거 빌드 재사용을 주장하지 않습니다. 운영 데이터·기존 근거 보존, 커밋·푸시 미실행. [결과·근거](resources/guides/server-selection-20261020/RESULT.ko.md).

## Artifact-root correction — 2026-10-19

사용자 지정 기준은 제품 루트의 `artifacts`입니다. 앞선 `resources/artifacts` 통일 결정을 정정하여 현재 출시·게시 설정 및 관련 스크립트를 `<제품>/artifacts`로 맞춥니다. 기존 산출물은 해시를 대조하여 이동하고 이전 근거는 보존합니다. 앱 빌드·패키지 생성·설치 시험·게시는 실행하지 않습니다. 최종 이동 근거는 `resources/verification/artifacts-root-correction-20261019/migration.json`입니다.

## Common artifact-root unification — 2026-10-19

공용 출시 설정과 관련 스크립트의 산출물 루트를 `resources/artifacts`로 통일했습니다. 기존 로컬 산출물 326개는 이동 전후 SHA256을 대조했으며, 패키지·체크포인트·과거 근거의 내용은 변경하지 않았습니다. 이전 경로와 파일별 해시는 `resources/verification/artifacts-unification-20261019/migration.json`에 보존합니다. 이 변경은 경로·오케스트레이션 작업이며 앱 빌드·설치 시험·게시·운영 검증은 수행하지 않았습니다.

## Related 0.2.13 server connection summary — 2026-10-19

**DEV_VERIFIED_SERVER_CONNECTION_SUMMARY** · baseline23e63c0 + 앞선 auth/tree와 현재 미커밋 입력. 서버 노드→연결별 요약, 하위 대시보드 별도 이동, URL/선택/탭 연결 ID 일치를 구현했습니다. 기본 연결의 UI/API 수정·되돌리기는 차단하며 기존 override를 보존하고 공개 필드/hasSecret만 전달합니다. 일반 연결 수정 시 override 누락과 편집 창 remount 소멸도 수정했습니다.

Admin고유271·전체/변경범위lint·최종production build/TypeScript PASS. 전용3316의 실제 브라우저12개로 두 서버 선택/본문전환·기본 PUT/DELETE403/파일불변·API/RSC/DOM 비밀값비노출·일반수정/조회권한·양테마390px를 검증했습니다. 상태 probe만 fixture이며 Native/DB 합격은 아닙니다. 이전 auth12입력해시 보존, 기존 변경/근거 보존, 소유runtime종료. 운영/설치본/배포/패키징/커푸 미실행. [결과·정확한 범위](resources/guides/server-summary-20261019/RESULT.ko.md).

## Related 0.2.13 same-route tree selection — 2026-10-19

**DEV_VERIFIED_TREE_SAME_ROUTE_SELECTION** · 서버 노드를 선택한 뒤 이미 열린 대시보드를 다시 눌러도 선택이 바뀌도록 수정했습니다. URL effect에만 의존하던 연결 선택을 노드/검색 활성화에서 해제하고 aria-selected를 맞췄습니다. 이전 빌드 실제 재현과 최종 클릭/Enter/Space/검색·양 테마 브라우저 확인, 전체lint/production build/TypeScript PASS. 변경 없는 Admin270 unit은 입력·로그 확인 후 재사용했습니다. 앞선 로그인 수정 보존, 운영/설치본/배포/커밋 미실행입니다. [결과](resources/guides/tree-selection-20261019/RESULT.ko.md).

## Related 0.2.13 public-origin authentication redirect — 2026-10-19

**DEV_VERIFIED_AUTH_PUBLIC_ORIGIN** · baseline23e63c0 + 현재 미커밋 입력. request.url의 내부 localhost 주소가 로그인 후 Location에 반영되는 결함을 공통 상대경로303 응답으로 수정했습니다. 로그인 성공/실패·로그아웃·SSO 내부 반환에 적용하고 CSRF/외부returnTo거부/cookie/IdP 설정 계약을 유지했습니다.

Admin고유270·전체ESLint·production build/TypeScript, 전용3312에서 공개origin/내부Host localhost:6740 조건의 실제HTTP7흐름 PASS. Rust/DB는 무영향이라 실행하지 않았습니다. 운영 서비스·실제 IdP/공개 로그인·설치/패키징·출시·Git게시 미실행입니다. [결과와 정확한 범위](resources/guides/auth-public-origin-20261019/RESULT.ko.md).

아래 미커밋/버전 표기는 이전 검증 당시 기록이며 현재 설치/출시 상태를 대신하지 않습니다.

## Historical 0.2.11 recovery set management — 2026-10-17

**DEV_VERIFIED_RECOVERY_SET** · baseline main `86e8ada` + 현재 미커밋 입력. 실제 백업 SHA·version3 명세 원문 SHA·카탈로그/대상/DB 식별자를 세트로 묶고 DB 밖 Native anchor로 신뢰를 고정합니다. 복원 확인/CAS/audit를 같은 트랜잭션에 기록하며 확인 없는 전환·잘못된 조합·복원 환경 재capture·검증 후 anchor 변경의 재개를 차단합니다. Admin 단계 안내·로컬 파일 해시·진행 재조회와 운영자 migration을 추가했습니다.

Rust Debug/Release 고유각1010 PASS·28 ignored, 최종 범위27 재검증/전체 Clippy/fmt/Native Release build PASS. Admin고유268·전체 lint/production build/TypeScript PASS. 실제 전용 Server/Admin/PostGIS·두 브라우저에서 일관/데이터·결과·카탈로그 불일치 SQL 복원·응답 유실·COMMIT 전 프로세스 종료·동시 재개·옛 요청·anchor 변경·양 테마/390px 포함 고유12 PASS. 성공 범위 재사용과 실패 재개는 정본에 기록합니다.

[결과와 제한](resources/guides/recovery-set-20261017/RESULT.ko.md), [운영 계약](resources/guides/recovery-set-20261017/PROTOCOL.ko.md), [checkpoint](resources/guides/recovery-set-20261017/checkpoint.json)가 현재 근거입니다. 단일 Native/명시 연결·외부 신뢰 기준·전체 작성자 중단 계약이며 Server가 외부 복원 실행을 자동 증명하지 않습니다. 기존 근거·원본 fixture/실제 백업·운영 데이터를 보존하고 소유 runtime4개를 종료했습니다. 미커밋 DEV 입력이며 독립 QA/설치/출시 합격이 아닙니다. 설치 패키지는 사용자 담당입니다.

이전 coverage 구현은 `dae43ee`, 근거는 `86e8ada`에 포함됐습니다. 아래 당시 미커밋 표현은 검증 시점의 기록입니다.

## Historical 0.2.11 recovery target coverage — 2026-10-17

**DEV_VERIFIED_RECOVERY_TARGET_COVERAGE** · 기준 main `6dd4e05` + 현재 미커밋 입력. WFS 피처 리소스와 등록 대상 대조, version3 카탈로그/연결 지문, 공유 async gate/HTTP 단절 후 COMMIT 임대로 누락·연결·점검 후 카탈로그 변경의 재개를 차단합니다. Admin에 원인·조치·대상 매핑을 표시합니다. 지도 Layer가 없어도 WFS에 남는 피처를 보호합니다.

Rust 고유 Debug/Release각1008 PASS·28 ignored, 전체/범위별 Clippy·최종 Native build/fmt PASS. lint-only 함수 분리 뒤 최종 Debug복구7개와 실제 최종산출물12사례로 갱신했습니다. Admin고유266·전체lint·production build/TypeScript PASS/재사용. 최소 역할·타 계정·누락/별칭·카탈로그/연결 변경·두 브라우저 재개200/409·실제SQL대기 중 발행/HTTPabort·한글/명세export/양테마390px를 검증했습니다.

[결과·정확한 재사용](resources/guides/recovery-coverage-20261017/RESULT.ko.md), [계약](resources/guides/recovery-coverage-20261017/PROTOCOL.ko.md), [checkpoint](resources/guides/recovery-coverage-20261017/checkpoint.json)가 정본입니다. Native `ce655bad6857…` · Admin `HBtQtgHZw214P9_0xloK3`. 원본피처1/결과0·활성잠금0·소유4개포트 종료, 기존6831산출물/266원본근거 보존. version2의 기존 결과를 version3 카탈로그 보호의 합격으로 바꾸지 않습니다.

단일 Native·명시 PostGIS 연결 계약입니다. 복수 연결/미지원 backend·직접 SQL·동기 임베딩API/다중노드·대형/물리/PITR·고객IdP·전체언어/접근성·독립QA/설치/출시를 인증하지 않습니다. 새 소스는 미커밋이며 설치 패키지는 사용자 담당입니다. 아래 0.2.10의 미커밋/버전 유지 표기는 검증 당시 기록입니다. 그 구현은 e4c7c18, 근거는6dd4e05에 커밋됐으며 현재 설치 자산의 합격으로 확대하지 않습니다.

## Historical 0.2.10 restore consistency — 2026-10-17

기준 main `2c40677` + 현재 미커밋 입력은 **DEV_VERIFIED_RESTORE_CONSISTENCY**입니다. 버전0.2.10 유지. version2 레코드 텍스트 지문으로 M 측정값도 보존하는 등록 대상·스키마·전체 행/결과·소유 시퀀스 명세와 외부 SHA256을 비교하고 verify/resume 때 다시 검사합니다. 불일치면 needs_verification으로 닫고 Admin에 원인·대상·조치를 표시합니다. 운영자 migration/대상 등록과 모든 작성자 중단이 필수이며 런타임 DDL은 없습니다.

Rust Debug/Release 고유1003각·ignored28각, 전체 Clippy와 변경 PostGIS 최종 D/R28/Clippy·Native build PASS. Admin265·전체/변경 lint·최종 운영 build/TypeScript PASS. 최소 권한 실제 Server/Admin/PostGIS·독립 Chromium2개로 업무15+UI2 PASS: 일관/불일치/M만 변경한 실제 복원·중단·동시 재개200/409·응답 유실·권한 취소/복구·재개 직전 변경 재검사·한도·한글 안내/양테마/390px/키보드. Native `2526c26e…`, Admin `AAuZewU8N5ouOaYkn_AvI`와 전체 파일 manifest에 연결합니다.

[정확한 결과·실패·제한](resources/guides/restore-consistency-20261017/RESULT.ko.md), [계약](resources/guides/restore-consistency-20261017/PROTOCOL.ko.md), [checkpoint](resources/guides/restore-consistency-20261017/checkpoint.json)가 현재 정본입니다. 이전7445산출물/129원본 근거 보존·소유4포트 종료. 초기 자체 Admin 출력 EBUSY 정리로 불완전한 초기 권한 근거는 역사 자료로 남기고 최종 산출물에서 재검증했습니다. 이전 지문의 M 누락을 확인해 그 단계의16사례는 역사 자료로 보존하고 새 exact 클러스터·백업에서 최종17사례를 확보했습니다. Admin 빌드와 영향 없는 자동 검증은 해시/소스 차이로 재사용했습니다.

등록 최대32테이블·각100000행/16MiB·명세256KiB의 논리 점검입니다. 미등록 객체·큰 DB·트리거/함수 구현·물리/PITR/다중 노드·고객 IdP·전체 접근성·독립 QA/설치/출시를 인증하지 않습니다. 미커밋 소스는 READY_FOR_QA가 아닙니다. 아래0.1.3/0.2.9 등의 당시 소스/산출물 기록을 현재 릴리스의 합격으로 해석하지 않습니다. 운영 데이터·기존 변경·설치 자산을 보존했고 설치 패키지는 사용자 담당입니다.

## Historical 0.2.9 recovery maintenance — 2026-10-16

기준 main `d7c415ff6fa8c65ef6ac704d13e003b4350a5275` + 이번 미커밋 소스는 **DEV_VERIFIED_RECOVERY_MAINTENANCE**입니다. 당시 검증 판 번호는 0.2.9입니다. 구현은 4ec179c에 커밋되었으며 아래 미커밋 표기는 검증 당시 기록입니다. 이전 0.2.8 표기는 당시 검증 입력을 뜻하며 구현은 `3115940`, 기존 근거는 `d7c415f`에 포함됐습니다. 과거 블록의 당시 미커밋/버전 유지 표현을 현재 배포 상태로 해석하지 않습니다.

PostGIS 영속 유지보수 상태·공유/배타 행 잠금·revision CAS로 진행 중 저장의 완료/롤백 뒤 쓰기를 차단하고 세대 전환 → 외부 설정 재시작 → 점검 → 명시적 재개를 연결했습니다. 상태/감사 기록은 같은 트랜잭션이며 실패 요청의 자동 재실행은 없습니다. Admin 제어는 관리자와 계정/전체 연결/레이어/revision의 서명 binding을 요구합니다. 차단된 본인 초안의 원본·요청·현재 값을 비교하고, 선택한 변경만 이전 의도를 보존한 새 요청으로 준비합니다. 재검토 후의 동시 수정은 기존 WFS 잠금/비교로 충돌 처리합니다.

Rust Debug/Release 각각 고유1,001 PASS·28 ignored(유효한 나머지720 + 최종 PostGIS26/Server255), 전체 all-targets/all-features Clippy/fmt·Native Release build PASS. Admin 고유263 PASS·전체/변경 lint·최종 production build/TypeScript PASS. 실제 전용 Server/Admin/PostGIS·독립 Chromium 2개·관리자2계정/편집자/조회 계정으로 업무12+추가UI2 사례 PASS. 처음13개는 이전 전체 Admin, 표시만 바꾼 마지막1개는 최종 Admin에 연결하고 역변환 해시로 기존 요청 로직의 재사용을 확인합니다.

[현재 결과/정확한 범위](resources/guides/recovery-maintenance-20261016/RESULT.ko.md), [복구 절차](resources/guides/recovery-maintenance-20261016/PROTOCOL.ko.md), [checkpoint](resources/guides/recovery-maintenance-20261016/checkpoint.json)가 이번 개발 검증의 정본입니다. 전용 DB 원본 id1 유지·4행/결과2개·활성 잠금0·소유4포트 종료, 과거 산출물/근거 보존을 확인했습니다. 모든 작성자/Native 중단과 새 외부 세대 설정은 운영 절차로 남으며 점검을 백업 무결성 인증으로 보지 않습니다. 같은 옛 외부 설정까지 함께 복원한 상황의 자동 탐지·다중 DB/노드·PITR/손상·고객 IdP·최소권한 DB 역할 수용·독립 QA·설치/출시 합격으로 확대하지 않습니다. 기존 변경·운영 데이터·버전/태그·설치 자산을 보존하며 설치 패키지 작업은 사용자 담당입니다.

## Historical 0.2.8 feature restore guard — 2026-10-16

당시 기준 main 360257a + 당시 미커밋 입력의 검증 상태는 DEV_VERIFIED_FEATURE_RESTORE_GUARD입니다. 외부 Native 설정·PostGIS·Admin/브라우저 의도에 복구 세대를 고정하고 옛/불일치 요청을 차단합니다. Admin의 본인 작업 목록과 읽기 전용 상태/결과 조회를 추가했으며, 실제 PG crash 후 durable WFS 잠금 Client가 닫힌 채 남는 결함을 제한 시간 내 재연결로 수정했습니다. SQL/COMMIT 자동 재실행은 없습니다.

Rust workspace Debug/Release 각각 distinct999 PASS·28 ignored(유효한 영향5개412 + 추가587 재사용/합산), all-targets/all-features Clippy/fmt와 최종 Native Release build PASS. Admin distinct259 PASS·전체/변경 lint·최종 production build/TypeScript PASS. 실제 격리15개 사례로 PG crash/재시작·일관/불일치 복원·과거 Admin 기록·계정 격리·세대 변경 경합·실제 blocked UI를 검증했습니다. 이전/최종 산출물과 전체 Admin BUILD_ID/파일을 보존해 정확한 단계로 연결합니다.

[현재 결과/제한](resources/guides/feature-restore-guard-20261016/RESULT.ko.md)과 checkpoint가 정본입니다. source/consistent/incomplete DB 원본 행 보존·source 전체 snapshot 불변·활성 잠금0·소유4개 프로세스/포트 종료. 복원 전에 외부 설정과 DB의 세대를 새 UUID로 바꾸고 데이터/결과를 함께 복원해야 합니다. 같은 옛 외부 설정까지 되돌린 복원의 자동 탐지·손상/PITR/다중노드·고객 IdP·독립 QA·설치/출시 합격은 주장하지 않습니다. 버전0.2.8과 설치 자산 유지, 설치 패키지 작업은 사용자 담당입니다.


## Historical 0.2.8 feature-save recovery — 2026-10-15

Baseline `5477eacbe281d77dd703e3b4f195d9cf86a45374` + 미커밋 입력 manifest는 DEV_VERIFIED_FEATURE_SAVE_RECOVERY입니다. Admin의 계정/연결/본문에 묶인 영속 의도와 브라우저 탭 저장 키, Native의 PostGIS 데이터·처리 결과 동일 트랜잭션 커밋 및 결과 우선 조회를 연결했습니다. 동일 키는 최초 생성 ID/개수를 복구하고 다른 계정·연결·내용은 거부합니다. 미확정 저장 중 편집/버리기/되돌리기를 고정해 재삽입을 막았습니다.

Native 적용 4개 컴포넌트 Debug/Release 각각 distinct410 PASS·21 ignored, Admin distinct255 PASS(기존250 + 신규3 + 해시 확인한 server2 재사용), 전체/변경 범위 lint·fmt·최종 Native Release 및 Admin production build/TypeScript PASS. 실패/무효화된 게이트만 재개하고 성공 결과는 입력 범위에 맞춰 재사용했습니다.

실제 격리 Server/Admin/PostGIS/proxy와 독립 Chromium 2개의 distinct18 사례 PASS. 최초5건은 잠금 미설정 환경의 영수증/계정/연결 경계이며, 환경 누락을 확인한 뒤 동일 산출물에 기존 durable PostGIS 잠금을 설정했습니다. 새 삽입 장애/동시성 사례를 포함한 후속13건이 그 환경에 결합됩니다. [현재 근거](resources/guides/feature-save-recovery-20261015/RESULT.ko.md)는 정확한 단계/산출물/실패/재사용을 구분합니다. 실제 앱 테마 단추로 밝은 테마와390px 검증을 보완했으며, 초기 이름만 light였던 어두운 캡처는 밝은 테마 근거에서 제외했습니다.

최종 원본 id1 행은 그대로이고 활성 token/feature/mutation 잠금은0, 처리 결과16건과 DB13행은 보존했습니다. 네 포트와 소유 프로세스를 종료했습니다. 인증 입력7개/의존성 동일성을 확인해 기존 실제300초 만료 근거를 재사용했고, 이번에는 인증 없는401 및 재로그인·계정 전환 후 저장 복구를 새로 검증했습니다. 운영 DB/IdP·설치/패키지·독립 QA·배포 승인으로 확대하지 않습니다. PG 프로세스/전원 단절·전체 DB 롤백·다중 독립 DB·브라우저 프로필 이관은 미검증입니다.

## Historical 0.2.7 REST publication recovery — 2026-10-15

Baseline `54a8733665a44350956a28764fad554bc9c67e49`와 미커밋 소스 해시를 기준으로 DEV_VERIFIED_REST_PUBLICATION_RECOVERY입니다. 단계별 UUID 의도를 먼저 보존하고 Native 카탈로그와 결과 영수증을 같은 원자적 상태 파일에 저장합니다. 같은 소유자·연결·요청의 재시도는 기존 결과를 반환하며 다른 본문은 409, 다른 소유자는 404입니다. 커밋 시점 지문과 현재 리소스가 다르면 자동 채택/덮어쓰기를 거부합니다.

Native Debug/Release 각각 253개 통과·8개 ignored, Admin 248개 distinct 사례 통과. 전체 및 변경 범위 lint, fmt, 최종 Native Release build와 Admin production build/TypeScript 통과. 최초 실패와 입력 변경 뒤 재개한 검증은 원본 로그로 보존하며, 유효한 성공 결과는 재사용했습니다.

동일한 최종 0.2.7 실행 파일로 실제 격리 Server·Admin·PostGIS·응답 제어 proxy의 13개 사례를 검증했습니다. 응답 유실, Admin/Server 중단 전후 복구, 두 브라우저 충돌, 실제 커널 잠금 보유/종료, 계정 격리, 조건부 PUT 재시도 및 외부 변경 거부, WFS/PNG와 밝은/어두운/390px UI가 포함됩니다. [현재 근거](resources/guides/rest-publication-recovery-20261015/RESULT.ko.md)에 소스·산출물·실패/재개·재사용 해시를 기록했습니다. 네 포트는 종료했고 원본 PostGIS 1행과 격리 상태를 보존했습니다.

기존 인증/연결/의존성 8개 입력의 해시를 재확인해 이전 세션 만료 검증을 재사용했습니다. 이번 실행은 고객 IdP·운영 데이터·설치/패키지·독립 QA·출시 검증이 아닙니다. 여러 호스트/이전 바이너리 혼용, 저장장치 손상·전원 단절·전체 상태 되돌리기는 검증하지 않았습니다.

## Historical 0.2.7 REST layer publication — 2026-10-15

`bf3714b` plus current uncommitted input hashes is DEV_VERIFIED_REST_PUBLICATION. Admin REST help provides explicit workspace → PostGIS datastore → feature type/layer → SLD → conditional style application → WFS/PNG verification. Account/issuer/connection-bound durable receipts, per-record file leases and revision checks support relogin and failed-stage recovery without adopting/deleting existing resources. Native layer GET/PUT now provides an opaque content ETag and optional If-Match checked under the catalog mutation gate. Native datastore ETags detect hidden connection/schema edits despite identical redacted JSON.

Thirteen actual isolated Chromium scenarios pass with phase/artifact-bound reuse: viewer denial, stale account/connection/input guards, two independent browsers, Native concurrent 200/412, explicit conflict resolution, PostGIS publication/map, intermediate style collision, missing-table read failure/recovery, real 300-second expiry/relogin, completed datastore change refusal, account-switch hiding and dark/light/390px UI. Admin coverage is 244 distinct cases (229 unchanged + final 13 targeted + 2 server), lint and final production build/types PASS. Native Debug/Release coverage is 250 each with 8 ignored in each configuration: failed socket-permission cases and subsequent changed datastore cases are resumed only; unchanged cases are reused. Final Clippy/fmt and changed Native Release build PASS.

Both final Server and Admin are source-version 0.2.7 development artifacts, not the old 0.2.4 executable. Exact hashes, reused/invalidated gates, original failures and shutdown are in [result/checkpoint](resources/guides/rest-publication-20261015/RESULT.ko.md). All three owned ports are closed; DB/catalog/receipts/builds remain. Operational data, packages/installers, signing/publication, independent QA and whole-product conformance are outside this work. Datastore checks are stage preflight checks; the workflow is not a distributed multi-request transaction or protection against direct SQL/file/environment changes.

## Historical 0.2.6 REST help and sample testing — 2026-10-15

Baseline `de00bcc` plus uncommitted source-bound changes is DEV_VERIFIED_REST_HELP. Admin help exposes 171 native REST/GWC REST route/method definitions, authentication, resource examples, response/error guidance and Markdown download. Twenty-five read and three explicit workspace CRUD samples use the selected connection with server-side role, owner, connection, name and size checks. Fixed JSON detail suffixes, control accessibility names and mobile header/response-grid overflow.

Admin 236 distinct unit cases PASS with unchanged-case reuse and failed/changed cases resumed; full lint plus changed-file lint and final production build/TypeScript PASS. Twelve real isolated native/production-Admin browser cases verify actual CRUD/errors, viewer denial, connection/input/size guards, help/search/download and dark/light/390px rendering. Owned processes stopped and fixtures/evidence preserved. The reused native artifact is explicitly 0.2.4; current Admin/source is 0.2.6. Router presence is not live acceptance of all 171 routes or all 28 samples. [Exact result/checkpoint](resources/guides/rest-help-20261015/RESULT.ko.md). No installer/package, operational, independent QA, Git or release action.

## Historical 0.2.5 edit-session recovery — 2026-10-15

- Baseline `483fe31` plus uncommitted source identified in the [result/checkpoint](resources/guides/edit-session-recovery-20261015/RESULT.ko.md) is DEV_VERIFIED_EDIT_SESSION_RECOVERY. Account/issuer-scoped browser-tab drafts preserve pending changes, originals, selection and unapplied fields across RP expiration/relogin. Old unowned drafts are preserved without automatic adoption. Account changes hide/reload the UI; scoped stale writes are refused before WFS processing.
- New owned PostGIS/Keycloak and production Admin with the hash-verified 0.2.4 native Server verify 10 primary scenarios including actual 303.77-second RP expiry and expired-cookie 401, account separation/409, relogin restoration and conflict/overwrite/DB readback. Six final-build scenarios verify raw-only recovery/original conflict, conflict/all/input discard, light-theme keyboard action and live account change on focus. The fixture has no WMS default style; captures do not qualify map/legend rendering.
- Admin distinct unit coverage 231 PASS assembled with valid unchanged cases, failed temp-permission cases resumed only, and changed owner/transitive-tab cases rerun. Final ESLint/TypeScript/production build PASS. Initial and final builds/evidence are retained; final discard changes do not invalidate the unchanged primary expiry boundary. No unrelated Rust recompilation or installer gate was run.
- Owned processes are stopped and five ports closed, DB/IdP fixtures retained, operational data untouched and pre-existing Git/branding changes preserved. Current Admin is 0.2.5; reused Server is explicitly 0.2.4, with runtime sources unchanged except package-version metadata and unused service-host changes. This is not qualification of a 0.2.5 Server package, independent QA or release acceptance. Browser/profile restart durability and storage-failure recovery are not asserted. Installation packages/tests remain user-owned.

## Historical 0.2.4 isolated Windows service integration — 2026-10-14

- Baseline `5e3e179` plus current source hashes in the [integration checkpoint](resources/guides/windows-integrated-20261014/checkpoint.json) is DEV_VERIFIED_ISOLATED_WINDOWS_SERVICE_INTEGRATION. Actual SCM services use a qa-only suffix, owned resources paths, LocalService and loopback ports; operational service names are not changed.
- Fixed service ownership preflight, running-service restart during reinstall, and inherited application environment contamination. Initial existing file catalog reads occurred without operational writes; that failed isolation receipt/state is preserved and excluded from successful editing evidence. The fixed host starts with the owned qa catalog.
- Installed Server/Admin/PostGIS/Keycloak verify editing CRUD, stale-save 409, explicit overwrite, atomic rollback, actual UI drawing/saving, two-browser conflict/draft/overwrite/discard in dark/light observations, actual 300-second expired-cookie refusal and SSO relogin. Actual foreign-path uninstall refuses mutation; removal preserves 14 file hashes and exact DB row bytes. Owned services and DB/IdP are stopped/removed; fixtures remain.
- Admin inputs 396/396, original critical SSO record hashes and unchanged native/Admin artifact identities support reuse. Only tastegeo-windows-service is rebuilt: Debug/Release 5/5 each, Clippy and Release build pass; PowerShell contracts/ownership regression pass. See [result and limitations](resources/guides/windows-integrated-20261014/RESULT.ko.md).
- Scripted SCM and same-version replacement/reinstall are development verified. MSI/NSIS UI, different-version installer migration, signed candidate packaging/publication and independent QA remain separate. Version remains 0.2.4; no commit/push is part of this work unit.

## GEO cross-platform service naming — 2026-10-14

- Windows registration/display names and Linux unit basenames are `tastegeo-server` and `tastegeo-admin`. Corrected remaining manual/NSSM installer defaults and Linux package metadata; legacy names remain only for compatibility removal with ownership checks.
- Existing configuration/data paths and service accounts are unchanged. PowerShell naming/product contracts, Linux Bash syntax and isolated legacy-transition/repeat-install/foreign-service-refusal tests pass. Actual SCM/systemd installation, package/signing/publication and application rebuild were not performed.
- Evidence: `resources/verification/service-naming-20261014/RESULT.md`. Other sessions' work is preserved; this work is GEO-only, with no commit/push.

## Current 0.2.4 SSO evidence recovery — 2026-10-14

- Current source baseline is `79404430792d97aed2fa572da29aab722b65bac1`; the SSO callback/logout fixes are committed. No product source, dependency, version, operational IdP or data change is part of this recovery task.
- Resource relocation succeeded. A later separate whole-product verification deletion in the `tastedev-ftp` chat included this product's resources/verification. The observed deletion command and GEO `Remaining:false` result are retained in [deletion provenance](resources/guides/evidence-recovery-20261014/deletion-provenance.json).
- Forty-one valid historical SSO assertions, the pre-fix failures, two browser logs, lint log, gate metadata and original Admin input manifests are recovered against the preserved pre-deletion SHA-256 manifest. Current Admin inputs match that manifest; the existing native executable also matches its original SHA-256. Reuse refers to these verified recovered records, not to missing raw logs or screenshots.
- Missing actual RP-expiry evidence and current-state screenshots are reacquired in an owned actual Keycloak/H2, native Server and production Admin environment under this product resources. Only the deleted Admin runtime artifact is rebuilt; successful recovered tests, lint, key rotation and Rust gates are not repeated. See [recovery result and exact boundary](resources/guides/evidence-recovery-20261014/RESULT.ko.md).
- Old PostGIS/other task fixture recovery is outside this SSO request. VSS could not be inspected without Windows administrator rights. The original H2 state, old runtime artifact and unverified historical screenshots are not reported as restored. Critical hash-verified records are additionally retained in one small product guide document.

## Historical 0.2.4 isolated SSO/IdP verification — 2026-10-14

- Commit-preparation refresh: the prior product resources/verification directory is currently absent. The runtime results below retain their original execution date but their local logs/fixtures cannot currently be verified or reused. Current Admin unit tests (228 PASS) and lint are freshly checked for this commit; see [commit preparation record](resources/guides/commit-check-20261014/RESULT.ko.md).

- Baseline `ef556e408de6245c24ad18da85d763bd2b1fb4ba` (main, clean at task start) contains the earlier Server/Admin/PostGIS fixes. Version remains 0.2.4; the current focused Admin authentication fixes are uncommitted.
- Actual portable Keycloak 26.8.1/JDK 25 and an owned H2 realm run on loopback with synthetic viewer/editor/admin/unmapped accounts. Native Server and production Admin use owned paths and credentials. Operational IdP, environment files, services and data are untouched.
- Fixed SSO callback navigation: the new SSO session uses SameSite=Lax so the cross-site IdP return can reach the authenticated dashboard; write requests retain origin and role checks. Fixed logout cancellation: deleting the OIDC transient cookie prevents a login started before logout from completing afterward.
- Actual-browser roles, direct viewer catalog/feature writes denied, normal and pending logout, native token expiration, configured Admin session expiration, native explicit JWKS refresh/overlap/retirement, and Admin automatic JWKS refresh are recorded in the current task result. Admin unit tests: 228 PASS; lint and production build including TypeScript PASS. Unchanged Rust source and native artifact are bound to verified prior hashes and reused. Next.js has no separate optimized unit-test configuration; actual production browser verification supplies that runtime gate.
- Evidence: [isolated SSO result](resources/verification/dev-01/tasks/tastedev-geo/sso-idp-20261014/RESULT.ko.md). Local RP logout does not terminate the independent IdP session or revoke already issued native bearer tokens; these have their own expiry. Role changes are applied at the next login. Native key refresh is explicit or periodic (600 seconds); immediate unknown-key refresh is only verified for Admin. Installed-service, real customer IdP, multi-node, official OGC and release acceptance remain separate.
- Product-specific evidence and original resources move to this product's resources with before/after hash and link verification: [migration result](resources/guides/resource-migration-20261014/RESULT.ko.md). Historical checkpoints retain original paths; the migration manifest resolves their current locations.

## Historical 0.2.4 Server/Admin/PostGIS integration — 2026-10-14

- Source baseline: `04bb1f30d4995386ae44e28a2f3784851455eccb` on main, clean at task start, plus the focused uncommitted fixes below. Cargo/Admin versions remain 0.2.4. The earlier aborted-commit fix and tests were included in that baseline commit; the 0.2.3 and 0.2.2 task records below describe their original verification times.
- Owned loopback PostgreSQL 18.6/PostGIS 3.6.2, native Release Server and production Admin standalone were connected end to end. Operational environment files, DSNs, installed services and data were not used or changed.
- Twelve business scenarios PASS: two independent Chromium browsers with a scheduled read/save race; explicit overwrite; reload/relogin requery; failed-batch atomicity; map drawing/insert with generated ID and geometry requery; UI deletion; deletion versus stale update; conflict discard; UI failure preserving two pending changes and DB data; active-lease denial; retry after lease release. The affected readonly ID field and configured WMS preview were also observed in light/dark themes.
- Fixed the Admin read/compare/save race: the server API acquires an owner-bound WFS lease before requerying/comparing originals, sends one Transaction with that lease, and cleans up on conflict or failure. The browser retains drafts and shows conflicting IDs. Explicit overwrite still requires a lease; deleted targets are rejected. A server without locking support refuses protected existing-feature edits instead of silently using unprotected writes; inserts remain independent of existing-feature locks.
- Fixed generated-ID insertion: DescribeFeatureType now marks defaulted/generated values omittable without changing nullability, adds standard XSD appinfo for GeneratedAlways, and Admin disables/omits those generated fields. Required writable fields and datastore validation remain enforced.
- Related WFS/server Debug and Release each cover 364 passing tests / 8 environment-dependent ignores. Debug reuses 214 passing server tests and resumes only 19 sandbox filesystem/socket failures, followed by previously unexecuted server binaries/WFS tests. Applicable Clippy and fmt PASS. Admin has 228 unique passing unit cases with input-scoped reuse/resume, ESLint and final TypeScript PASS, and a final production standalone build PASS. Rust has no rebuild for the initial integration; the later XSD code change invalidated and rebuilt the final native Server once.
- Evidence, input/log/artifact hashes, scenario accounting and stopped-runtime receipt: [Server/Admin editing result](resources/verification/dev-01/tasks/tastedev-geo/server-admin-edit-20261014/RESULT.ko.md). Status: DEV_VERIFIED_SERVER_ADMIN_POSTGIS. This is local isolated runtime evidence, not installed-service/installer, external IdP, operational DB, official OGC, signing/publication or independent QA acceptance. Concurrent-edit protection covers cooperating WFS mutations using the same backend; unrelated direct SQL writers are outside the tested lease contract.

## Historical 0.2.3 isolated PostGIS editing verification — 2026-10-13

- Basis: `d5ab94c1b2ad9219dd2cb861d6019b3c8ba4eab1` plus the focused working-tree fix; version 0.2.3 remains unchanged. The tree was clean at task start.
- Created an owned disposable PostgreSQL 18.6/PostGIS 3.6.2 cluster, verified its data-directory/system identity before each live gate, and never used the operational DSN, DB, configuration or installed services.
- Eight actual PostGIS scenarios PASS in both Debug and Release: WFS insert/update/delete/requery, failed-batch atomicity, single/catalog aborted commit, explicit rollback, guarded concurrent edits, persistent owner-bound WFS leases, deadlock/cancellation.
- Fixed one shared commit-reporting defect in both PostGIS stores: an aborted transaction could rollback while `commit()` returned success. A shared guarded commit now detects that state and preserves the stable error/rollback boundary.
- Full impacted store/WFS/server tests PASS in both modes: 388 passing / 21 default ignores; eight directly related ignored DB cases were executed separately and the other 13 remain unrun. Full workspace Clippy, fmt and server Release build PASS.
- Test cluster stopped, listener/pid absent, successful and failed fixtures preserved. This is datastore/WFS-executor evidence on an actual isolated DB; installed HTTP/Admin browser, operational DB, official OGC and release qualification remain separate.
- Evidence: [isolated PostGIS result](resources/verification/dev-01/tasks/tastedev-geo/postgis-edit-20261013/RESULT.ko.md), exact inputs/logs/artifact identity and scenario matrix in the same task directory. Status: DEV_VERIFIED_ISOLATED_POSTGIS, uncommitted source.

## Historical 0.2.2 development baseline — 2026-10-13

- Source: `54d96ffbb1a8dbbeb71b163c3bacc7c0373d68a8` plus the preserved working tree and the fixes documented below. Cargo and Admin package versions remain `0.2.2`; the current inventory contains 30 Rust crates and 71 Admin API route files.
- The `44b31bf` release-preparation commit predates the recent thematic classification, WFS export formats, tile packages, WPS extraction, SSO and WFS-T editor commits. A matching version string does not bind these newer sources to an already published package.
- Existing map-printing changes (nine files including Cargo.lock) are preserved byte-for-byte. They are included in local verification as working-tree functionality, not promoted to published-release or QA status.
- Current feature/scenario inventory and evidence: [0.2.2 verification task](resources/verification/dev-01/tasks/tastedev-geo/v022-scenarios-20261013/RESULT.ko.md), with `feature-verification.json`, input hashes, gate logs and `checkpoint.json` in the same directory.
- Fixed reproducible Admin defects: malformed WFS transaction responses accepted as success; incomplete transaction counts clearing pending edits; numeric property rounding hiding concurrent changes; OIDC signature algorithm/key-policy mismatch; Node-only alert initialization leaking into the webpack Edge bundle.
- Rust Debug/Release workspace tests each cover 992 passing tests with 21 explicit environment-dependent ignores; Debug is assembled from its preserved catalog PASS and the failed-gate continuation. Full Clippy and fmt PASS. Native optimized build and Admin production-build results are recorded in the checkpoint.
- Admin unit verification reuses unchanged successful tests and resumes only the filesystem-permission failures. Five selected Chromium workflows pass with a loopback mock upstream; this is browser behavior evidence, not live PostGIS/IdP or installed Server+Admin QA.
- Current status is scoped local development verification. No commit/push, version/tag change, official CITE rerun, production traffic, external IdP, real PostGIS, signing, packaging, publication or installation was performed by this task.

## Historical qualification baseline — 2026-09-21 (v0.1.3)

The following observations retain their original candidate identities. They are not current 0.2.2 release qualification and must not trigger the historical retry instructions automatically.

Status date: 2026-09-21
Verified functional source revision: `80611105ed20de31a9fb45d413dab787aaaace5b`
Current release revision: `0fed47ab71a924cd43fa3e6509f0f9bcfd810401` (`v0.1.3`)
Product: TasteGeo
License: GPL-2.0-or-later
Copyright: Copyright (c) 2026 GXSOFT Co., Ltd.

## Verified current state

- 2026-10-08 Rust 개발 툴체인 고정값을 1.99.0으로 변경했다. OCI 빌더도 공식
  `rust:1.99.0-bookworm` 이미지의 불변 index digest로 맞추고 관련 소스 정책 검사를 통과했다.
  로컬 Cargo metadata는 통과했지만, 이 새 툴체인으로 제품 전체 빌드·테스트 및 릴리스 후보의
  재자격 검증은 아직 수행하지 않았다. 이전 v0.1.3 산출물·검증 기록은 변경 전 후보의 이력이다.
- 2026-10-03 Per-server object tree in the admin explorer (DB tool style): server > workspaces > datastores >
  feature types / coverage stores > coverages / layers / styles / layer groups, and server > services. Children load
  lazily per server through `GET /api/servers/<id>/tree?path=` (works for servers that are not selected; a missing
  list is empty), expanded nodes persist per tab, a filter narrows loaded nodes, and clicking a node switches to that
  server and opens the catalog page with workspace/store preselected and the item detail open. 69 tests pass; checked
  in the browser against the local mock GeoServer. The reference GeoServer (127.0.0.1:8090) was not running.
- 2026-10-03 Admin multi-server connections (DB management tool style): connection list of TASTEGEO and GeoServer
  servers (base URL may carry a path prefix such as `/geoserver`; requests cannot leave it), auth none/basic/bearer,
  per-browser active server (cookie), server explorer on the rail, top-bar switcher, connection manager with
  test/add/edit/delete. Kind-specific health (`/health/ready` vs `/rest/about/version.json`); metrics only for TASTEGEO.
  The admin.env server stays built-in; added connections live in `TASTEGEO_ADMIN_SERVERS_FILE` with secrets
  AES-256-GCM sealed by the session secret; installers add the setting. Development hashes may use `:` separators
  because Next.js expands `$` in .env files. Typecheck, lint and 63 tests pass; adding a GeoServer (auth refusal and
  success with version), switching, dashboard counts and catalog listing were checked in the browser against a local
  mock GeoServer.
- 2026-10-03 Admin password change in the admin app (시스템 › 관리자 계정, `POST /api/auth/password`): verifies the
  current password (same failure limit as sign-in), stores only the new PBKDF2 hash atomically in
  `TASTEGEO_ADMIN_CREDENTIALS_FILE` (Windows `%ProgramData%\tastegeo\state\admin-credentials`, Linux
  `/var/lib/tastegeo/admin/credentials`, admin unit `ReadWritePaths`), which takes precedence over the installer hash;
  sessions carry a password tag so a change ends sessions elsewhere. Installers add the setting to existing
  `admin.env` files. Typecheck, lint and 54 tests pass; change, old-password rejection and new-password sign-in were
  checked in the browser.
- 2026-10-02 In-app announcements (spec 2-13) ported from TASTEMAIL into the admin app: shared module copy
  `apps/admin/lib/tastedev-announcements` (identical to `tastedev-common/web-announcements`, checked by
  `check-shared.ps1`), app-server fetch of `tastedev.net/api/announcements?product=tastegeo&locale=ko` with a 5-minute
  cache and image proxy (`/api/announcements`, `/api/announcements/image`, admin session required), strip at the top of
  the stage, bell in the top bar, toast/popup/bottom overlays, local read/dismiss memory, and the "공지 켬/끔" switch
  in the status bar. `TASTEGEO_ANNOUNCEMENTS=0` disables it on closed networks. Product licensing was not ported
  (user decision 2026-10-02). Admin typecheck, lint and 48 tests pass; the strip, bell, toast and switch were checked
  in the browser against a local mock announcement server.
- 2026-10-02 WebAdmin moved into this repository as `apps/admin` (copied without history from the separate
  `tastegeo-admin` repository, same layout as TASTEMAIL `apps/webmail`) and reskinned to the tastedev-admin IDE shell
  (top bar, rail, screen tree, stage, status bar; dark default with light toggle; Pretendard). Product brand replaced by the
  TASTEDEV soft-type mark and `TASTEGEO` wordmark (`assets/`, source `resources/branding/tastedev-geo-soft-type-20261002`).
  Admin `typecheck`, `lint` and 19 unit tests pass; a flaky session-tamper test was made deterministic. The REST/OGC
  contract, Rust server and qualification state are unchanged.
- 2026-10-02 Deployment package moved to the shared release tool in the TASTEMAIL layout: `release.adapter.json`
  (`rust-desktop`) + `release.desktop.json` (Windows zip/msi/nsis, Linux deb/AppImage + tar.gz on 192.168.0.102),
  `admin-web` is now active/included. Windows: new `tastegeo-windows-service` crate (`tastegeo-service.exe
  __windows-service <spec>`, same contract as TASTEMAIL) hosts `tastegeo_server_<v>` and `tastegeo_admin_<v>`
  (node admin\server.js, Node.js 24 required) registered by `packaging/windows/register-packaged-services.ps1`
  from the MSI/NSIS hooks. Linux: `tastegeo.service` + `tastegeo-admin.service` (bundled Node.js 24 in the DEB).
  First install generates the server bearer tokens, the admin session secret and an initial admin password
  (`%ProgramData%\tastegeo\setup\initial-admin-password`, `/var/lib/tastegeo/setup/initial-admin-password`).
  Ports: server 127.0.0.1:8081, admin 127.0.0.1:6740. Workspace version now lives in `[workspace.package]`.
  Verified locally: schema validation of all release JSON, `tastegeo-windows-service` clippy/tests, PowerShell 7/5.1
  parse, `bash -n`; no package was built, installed or released from this session. The previous geo-only scripts
  (`release.windows.json`, `release.linux.json`, `tools/invoke-product-release.ps1`, `tools/build-windows-release.ps1`,
  `tools/prepare-linux-release.ps1`, NSSM `packaging/windows/register-service.ps1`) are no longer used by the pipeline.
- Attempt 54 revalidated the exact five-suite prefix and ran WMTS 1.0 once against the unchanged
  source-bound candidate. WMTS reported 62 total / 55 pass / 2 direct fail / 5 inherited fail /
  0 skip; WCS was not invoked and no automatic retry occurred. Offline reproduction proved that the
  exact ImageMosaic request completes in under five seconds and returns the same valid 262,488-byte
  256 by 256 PNG stored in the attempt cache. ADR 0587 fixes the actual post-candidate defect: the
  authenticated forwarder removed `Content-Length` without selecting explicit chunked framing. A
  real loopback regression now preserves status, length and every response byte. Official WMTS and
  WCS remain HOLD; no candidate rebuild or official rerun followed the fix.
- Attempt 50 built revision `b7ee4f716657e377f19c4648353cde2d631a0173` exactly once. The optimized
  candidate SHA-256 is `53d40dfd7745f71e4e92313e6437a2a6ee09036d64b1a82c65a2f52c4d2396e8`.
  Complete live preflight passed. The same binary passed WMS 1.1 at 92/92, WMS 1.3 at 231/231,
  WFS 1.0 at 290/290 and WFS 1.1 at 99/99. WFS 2.0 stopped the ordered run at 926 total / 568 pass /
  36 explicit fail / 2 indeterminate / 320 skip; WMTS and WCS were not invoked and no suite was
  retried. Offline diagnosis proved a qualification fixture error: the 183-test focused WFS 2.0
  catalog had been replaced with the combined service catalog even though the same ETS JAR was used.
  Qualification tooling now pins and routes distinct WFS 2.0 and combined catalogs and runtime state;
  its scoped PowerShell tests pass. This correction has not executed another build or official suite.
- Attempt 51 reused the same candidate without rebuilding and created one zero-state fixture. Runtime,
  PostGIS, host TCP, final database readiness and WFS 1.0 table inventory passed. The focused WFS 2.0
  preflight then stopped before any official suite because it still applied combined WMS cardinality.
  No suite ran and no retry occurred. The WMS assertion is now limited to the combined `final7`
  profile while focused WFS authentication, mutation, lock and history checks remain enabled; the
  profile-scope regression test passes.
- The repeated-execution root cause is also closed in the candidate-set runner. It can now import
  only an exact, non-resumable completed-suite prefix whose source commit, candidate digest,
  cardinality, authentication identity and EARL/summary digests all validate. Attempt 50's four
  successful suites pass that admission; the pending suffix is exactly WFS 2.0, WMTS 1.0 and WCS
  1.0. The original evidence is not modified, a new aggregate records the reused checkpoint digest,
  and no application build or official suite ran while implementing this boundary.
- The core-required functional profile passes with WFS 2.0.2 at 183/183, WMTS 1.0 at 62/62, the
  complete 17-case/76-request differential matrix, 91 automated security cases and zero known
  blocker/high product defects. Historical failures remain preserved and are not relabeled.
- Revision 4 Linux preview Attempt 2 completed 86,400 seconds with 306,396 pairs, zero reference or
  Candidate errors, one Candidate start and preserved readiness/memory/source/binary/qualification
  binding. It remains `release_evidence=false`; signing and production gates are separate.
- A bounded native source snapshot based on local HEAD `d2e352c103efda38defe8567ca7deeafce70dd75`
  passed format, all-feature Clippy with warnings denied, workspace tests and explicit doc tests.
  Its source tree, dependency lock and one optimized build are bound to immutable SHA-256 digests in
  the attempt-local source/binary manifest. The same binary passed authenticated WFS 2.0 capability,
  transaction `previousRid`, durable-history write, planned restart readiness and post-restart NEXT
  navigation against a separate copied data directory and attempt-local PostGIS. Three earlier
  native runtime checkpoints are retained: runner pre-start syntax, missing operator-created lock
  tables, and missing explicit cleartext transport policy; none was reused or deleted.
- The isolated WFS 2.0 Dockerfile and attempt overlay resolve statically with exactly `geoserver`,
  `postgres`, and `teamengine`. Local attempt 3 has a project-scoped PostGIS volume, copied
  bind-mounted reference data directory, separate native candidate data/history/cache/state/log/
  result paths, and preflighted ports. A loopback-only authenticated forwarding boundary now keeps
  generated credentials in child environments, replaces inbound Authorization, binds the candidate
  to isolated lock/history/cache/state/PostGIS inputs, and records only digests. Both WFS 2.0 and
  WMTS preflights pass without binary/history mutation or materialized credentials. The same native
  binary then ran each official suite exactly once. WFS 2.0 observed 183 total / 114 pass / 34 fail /
  35 skip. WMTS observed 62 total / 30 pass / 15 fail / 9 inherited fail / 8 skip. Both verdicts are
  FAIL; reports are preserved, no automatic retry occurred, and historical applicability policy and
  component evidence remain unchanged.

- The automatic `main` fast gate passed for the exact source revision, including format, all-feature
  clippy with warnings denied, workspace tests, doc tests, the internal OGC matrix, independent signer
  policy, and release runbook source closure.
- The manual-only OGC CITE independent signer is present on `main`, pinned to Cosign 3.0.6, restricted
  to the `main` environment, and has never been dispatched.
- The release component policy declares nine components.
- The known-differences policy has zero pending entries and two resolved entries.
- No GitHub workflow, endurance process, OGC CITE process, or matching container was active during the
  audit.
- PR #9's bounded fast gate passed for the readiness rebaseline. The PR remains open and Draft; no
  merge, manual release, signer, or revision-4 workflow was triggered.
- A secret-safe release environment preflight now covers the differential, independent OGC verifier,
  and component verifier profiles. Its policy self-test passes locally and is wired into the bounded
  fast job. PostGIS credentials are conveyed only through the child `psql` environment, never a
  command-line argument or parent-process mutation. The probe is forcibly terminated after 15 seconds.
- The canonical core feature inventory contains 17 feature groups, owns all 28 workspace crates
  exactly once, and links all 17 differential compatibility cases. Every release state remains HOLD;
  the inventory proves source coverage, not external conformance or release completion.
- `docs/release.env.example` now provides the exact 12-name release input set with every value blank.
  Its CI policy rejects populated, malformed, missing, or duplicate assignments; it is preparation
  material only and does not satisfy the currently missing environment inputs.
- The differential environment identity producer now uses the same process/user/machine lookup
  scopes as the release preflight and reads only a bounded regular environment file. Duplicate
  assignments fail by variable name before any reference request; its no-disclosure self-test and
  direct fast-job policy gate pass locally.
- Both the preflight and identity producer reject reference base URLs containing embedded user
  information, queries, or fragments. The producer also validates bounded target-version and reader
  authorization formats before opening its HTTP client; invalid inputs are reported by name only.
- The operator-owned release environment now contains all 12 required names and passes value-shape
  and required-path validation without disclosing values. The bounded reference GeoServer probe
  passes. Connectivity mode now requires both reference and direct PostGIS results to be PASS and
  exits 4 for FAIL or TOOL_MISSING; its decision self-test and live fail-closed assertion pass.
- PostgreSQL client discovery is available and the complete environment connectivity preflight now
  passes for both the reference GeoServer and PostGIS without disclosing either endpoint.
- The missing differential matrix entrypoint and all 17 declared runner paths are source-closed in
  the independent repository and guarded by a bounded CI self-test. DIFF-015 is fully implemented:
  one isolated candidate passed all 10 reader/administrator cases and all eight OGC capabilities
  structural comparisons against the reference. The result was replayed from clean source revision
  `310b036f30ce69a0d17549849c4b08aa58a9b35a` with an explicitly verified candidate binary digest.
  It remains component-level HOLD until the other matrix cases and final component signature pass.
- The PostGIS reference parity runner now owns an isolated authenticated candidate, bounded
  response reads, strict clean-source/digest admission, and WFS 2.0/1.0 matched-count parsing. Its
  live diagnostic compares the published fixture with exact HTTP status, base media type, and
  matched cardinality; all three dimensions pass without persisting bodies or connection material.
  The result was replayed from clean source revision
  `6de2ba74299268cba62d4283b33879482a1afc7d` with the candidate digest verified.
- DIFF-016 now has a standalone, fail-closed backend cancellation runner. It takes an ephemeral
  access-exclusive fixture lock, observes the real WFS relation waiter, aborts the client socket,
  requires waiter removal before releasing the holder, then requires a successful follow-up on both
  servers. The holder is identified by a bounded application name and forcibly terminated through a
  separate observer connection so every probe rolls back without fixture mutation. Source-closure
  and decision self-tests pass. Initial diagnostics omitted the extension's explicit probe opt-in
  header and correctly failed; source diagnosis restored that contract. The corrected live diagnostic
  observes lock wait, disconnect cancellation, and follow-up recovery on both reference and candidate
  with exact early-result classification. The result was replayed from clean source revision
  `9ea7fc4d8db9172182ec52e6e6bcb5f5da76d10e` with an explicitly verified candidate binary digest;
  all six observations and all three early-result fields match across four requests.
- DIFF-001 now has a standalone 13-request WFS success runner using a shared secret-safe runner
  foundation. It covers versioned DescribeFeatureType, GeoJSON, default/projected/filtered GML,
  WFS 1.0/1.1 GML, and versioned hits. The live diagnostic passes exact status, base media type, and
  semantic body comparison for all 13 requests. Comparator diagnostics found that the only schema
  difference was the deployment context before the identical `/schemas/...` import path; the XML
  comparator now normalizes that base only and retains a regression rejecting changed schema files.
  The 13-request result was replayed from clean source revision
  `6967fd51e9d88f186e06803a9f39b510614681e4` with candidate binary digest admission enabled; all
  39 status/media/body dimensions pass.
- DIFF-005 now has a standalone six-request WFS error-boundary runner covering unknown types,
  zero count, negative start index, unsupported output format, and malformed Unicode CQL. Its live
  diagnostic passes exact status, base media type, and OGC exception semantics for all six requests.
  Clean source revision `b81d7926a0ecb9a00f02e0969e1dde02072a63af` with candidate binary digest
  admission repeats all 18 detailed dimensions successfully.
- DIFF-009 now has a standalone two-request WFS stored-query lock runner. It reads one bounded
  fixture identifier with the reference reader identity, creates a uniquely named probe-owned lock
  schema, and compares administrator KVP GET and XML POST rejection semantics. The live diagnostic
  passes the required 400 `ExceptionReport` / `InvalidParameterValue` / `STOREDQUERY_ID` contract,
  absence of a lock identifier, exact base media type, and semantic exception comparison for both
  requests. The temporary schema is validated before creation and deletion and is removed after the
  candidate stops; no shared fixture row is changed. Clean source revision
  `f43bedc2a7731666a3a3a315a5f9b04f575da889` repeats the 2/2 result with candidate binary digest
  admission enabled.
- DIFF-013 now has a standalone four-scenario WFS slow-reader recovery runner. Both reference and
  candidate return HTTP 200, `application/json`, and a first body byte in all four scenarios before
  the runner pauses and disposes each unfinished HTTP/1.1 transfer. Both unchanged HTTP clients then
  accept a successful GetCapabilities follow-up. The live diagnostic passes all 24 stream dimensions
  and both recovery observations without claiming backend cancellation timing. Clean source revision
  `3db8f4d6b5bc6ce6801ad6f0c37c298344411edb` repeats the 4/4 result with candidate binary digest
  admission enabled.
- DIFF-004, DIFF-006, DIFF-011, and DIFF-012 now use standalone live WMS image runners. They compare
  one exact BLANK exception image, two raster GetMap images, one ColorMap legend, and one RGB legend
  against the current authenticated reference. All five requests pass expected status, PNG media
  type, exact media parity, decoding, and their fixed pixel/MAE/SSIM policies. The shared helper
  bounds and deletes temporary bodies, and fixed failure propagation prevents PowerShell output from
  being mistaken for an exit code. Clean source revision
  `9ef659747aca7db7e9b9d32b7e316d41d88abf74` repeats all 5/5 requests with candidate binary digest
  admission enabled.
- DIFF-002, DIFF-003, DIFF-014, and DIFF-017 now use standalone live coverage/tile runners. Six WCS
  GeoTIFF variants pass status, media, structural metadata, and `1e-9` numeric comparison. Two WMTS
  KVP tiles and two REST tiles pass the fixed PNG image policy. The matrix-level 25 request passes
  exact HTTP 400, preserved `text/xml` media semantics, and OGC exception comparison. The prior
  reference WCS HTTP 500 did not recur in any of the six current requests. Clean source revision
  `b7a260e320fb95f2d7bfe32078d68d27d75081e5` repeats all 11/11 requests with candidate binary digest
  admission enabled.
- DIFF-007, DIFF-008, and DIFF-010 now use standalone bounded live runners. Cross-service errors
  pass 9/9 exact status, media, and OGC exception semantics; anonymous WMS/WFS/WMTS/WCS reads plus
  the denied REST request pass 5/5 exact authorization decisions; resource boundaries pass 7/7,
  including GeoServer-compatible ignored negative WFS paging values compared as normal XML.
  Clean source revision `435e07ff5e7f71ba6ee00dbb6caa47095eba055b` repeats all 21/21 requests with candidate binary
  digest admission enabled and no Authorization header on anonymous observations.
- A differential-component independent signer is implemented locally as a manual-only, protected
  GitHub workflow. Its signing-input validator requires the exact fixed seven-file package, approved
  report digest, source revision, candidate image digest, current release-component policy, five
  unique PASS checks, and exact artifact digest bindings. Local policy tests pass the valid package
  and reject digest drift, HOLD reports, missing artifacts, and duplicate JSON properties. The
  workflow is pinned to Cosign 3.0.6 and cannot run from push, pull-request, or schedule triggers.
  It has not been pushed, merged, or dispatched and therefore creates no release evidence yet.

## HOLD state

- Required project control files are present at the integrated repository root and were read in the
  mandated order before the current evidence update.
- The operator-owned environment file is outside the repository. Its 12 required assignments are
  present and structurally valid; their values are neither tracked nor recorded here.
- Every declared compatibility case has a standalone live runner and has passed its clean
  source/digest-bound replay. Clean source revision
  `e8b8d5853c92d852b21dee497f4dbb1c2dbd51f8` also passes one aggregate orchestration with 17/17
  cases, 76/76 requests, and zero pending cases. Signed, environment-identity-bound differential
  component evidence remains HOLD and is not implied by the unsigned local aggregate result.
- The independent differential signer source is present only in the local working branch. No fixed
  differential component package has been generated for `bbe8348`, committed at the signer input
  path, or signed by the protected workflow.
- External OGC CITE evidence remains `not_verified`; the checked-in manifest is a template and not
  release evidence. The first local authenticated WFS 2.0 and WMTS official-suite observations are
  preserved as failed diagnostics and are explicitly `release_eligible=false`.
- Security cases `FUZZ-002`, `DIST-001`, and `FFI-001` remain pending.
- The earlier Windows Revision 4 checkpoint remains an incomplete 17,880-second historical failure.
  A separate Linux preview Attempt 2 completed 86,400 seconds and passes all functional endurance
  checks. The completed preview evidence remains `release_evidence=false` and is not a substitute
  for independent attestation or production acceptance.
- No current-source immutable final artifact bundle or final acceptance report is proven.
- This tooling-only increment does not change an advertised OGC capability or compatibility case.

## Completion statement

The project is not complete. No blocker/high item is waived, and no missing external observation is
represented as PASS.
## 2026-08-29 — WFS 2.0 / WMTS official-failure remediation (official rerun pending)

- Preserved the failed attempt-3 WFS 2.0 and WMTS observations; no official suite was rerun and
  no applicability/component evidence was promoted.
- Implemented non-specific BBOX geometry binding, `GetFeatureWithLock resolve=local`, GML
  `codeSpace` mutation parsing, `totalReplaced`, transaction `InvalidValue`, and absolute
  `urn:uuid:` lock identifiers.
- Implemented operation-scoped reader/admin forwarding without logging credentials and retained
  explicit PostGIS lock, durable history, cache, and state bindings.
- Corrected WMTS matrix-set schema order, Web Mercator CRS identifier, update-sequence/version
  exception locators, and WMTS exception media type.
- Local evidence: filter, WFS, server, WMTS, and lock-postgis unit suites plus the CITE forwarder
  and console runner self-tests pass. The fresh optimized candidate build, zero-state preflight,
  and exactly-once official WFS 2.0/WMTS executions require a separate approval.

## 2026-08-29 — isolated attempt 4 observation (failed; no retry)

- Created a new `tastegeo-wfs20-attempt4` Compose project with a fresh PostGIS volume, copied
  attempt-local data directories, separate WFS/WMTS history, cache, state, logs and results, and a
  new lock schema. Attempts 1–3 and their failed evidence were preserved.
- Snapshotted the bounded 187-file native source surface and invoked the optimized locked offline
  server build exactly once. The build passed, the source tree was unchanged, and the resulting
  binary remains bound to the source-tree and dependency-lock digests in
  `.runtime/wfs20-cite-attempt-4/candidate/evidence/source-binary-binding.json`.
- Both authenticated preflights passed anonymous rejection, reader/admin forwarding, PostGIS hits,
  three lock tables, zero-state durable history and the WMTS sample dimension without changing the
  binary or either history document.
- The WFS 2.0 launcher was invoked once but failed before TEAM Engine started because the explicitly
  supplied shared environment file took precedence over the intended process-local PostGIS value.
  Its runner-error manifest is preserved at
  `.runtime/ogc-cite-observation-wfs20-a4-r1`; it was not retried.
- WMTS was executed exactly once with a dedicated attempt-local environment file. It observed 62
  total / 41 pass / 7 fail / 8 inherited failure / 6 skip and remains FAIL. Direct failures remain
  in UpdateSequence handling, LegendURL resource behavior, and GetTile image/optional-dimension
  behavior; prerequisite failures account for the inherited results.
- The candidate binary and both history documents remained unchanged. The sanitized WFS/WMTS
  publications contain zero exact matches for the bounded sensitive inputs checked. Applicability,
  component evidence and signing remain unchanged; no GitHub workflow or revision 4 was started.

## 2026-08-29 — attempt 5 admission and WMTS remediation (execution not authorized)

- Added fail-closed attempt-local binding to the authenticated CITE runner. An explicit attempt
  root and environment file are now required; environment, data, history, cache and state paths
  must remain below one root, the environment data path must match the candidate data path, and
  the loopback PostGIS port must match fresh isolated runtime metadata. The runner self-test proves
  both the valid isolated case and rejection of a shared environment file.
- Corrected the four direct attempt-4 WMTS causes: opaque UpdateSequence ordering, empty Sections
  exception semantics, default LegendURL style binding, and propagation of the selected WMTS style
  into internal WMS GetMap/GetFeatureInfo requests. The GetTile correction also covers the observed
  format, transparency and sample-dimension failures that inherited from the failed render request.
- Local verification passes: `cargo fmt --all -- --check`, full workspace/all-target/all-feature
  Clippy with warnings denied, workspace/all-feature tests and doc tests, WMTS unit tests (14/14),
  server WMTS tests (4 pass, one environment-dependent test ignored), and the CITE console runner
  self-test. Environment-dependent integration tests remain explicitly ignored by their existing
  contracts and are not represented as live evidence.
- Attempt 4, its Compose project, database volume, logs and results remain preserved. No optimized
  candidate, attempt 5 fixture, TEAM Engine suite, applicability/component evidence, signing,
  GitHub workflow or revision 4 execution occurred. Those actions still require separate approval.

## 2026-08-29 — isolated attempt 5 observation (failed; no retry)

- Created a fresh `tastegeo-wfs20-attempt5` Compose project and PostGIS volume without deleting or
  changing attempts 1–4. Two independent copied data directories, history/cache/state/log paths,
  an attempt-local lock schema and WMTS dimension fixture passed WFS 2.0 and WMTS authenticated
  preflight.
- Snapshotted the current bounded 187-file Rust source surface and invoked
  `cargo build --release --locked --offline --bin server` exactly once. Build count is 1 and the
  optimized candidate remains bound to source-tree and dependency-lock digests in
  `.runtime/wfs20-cite-attempt-5/candidate/evidence/source-binary-binding.json`.
- WFS 2.0 executed exactly once: 183 total / 104 pass / 44 fail / 0 inherited failure / 35 skip.
  Observable root failures cover stored-query drop authorization, lock-all/lock-some and lock-hits
  semantics, non-specific BBOX handling and invalid-feature insert authorization. The publication
  remains FAIL and was not rerun.
- WMTS executed exactly once: 62 total / 42 pass / 6 direct fail / 8 inherited failure / 6 skip.
  UpdateSequence is no longer a direct failure. Five GetTile image/sample-dimension assertions and
  the LegendURL resource assertion remain direct failures. The publication remains FAIL and was
  not rerun.
- Final read-only verification confirms exact cardinality accounting, unchanged source snapshot
  and candidate binary, unchanged zero-state history documents, and zero materialized matches for
  the bounded credential/connection inputs. The structured local observation is at
  `.runtime/wfs20-cite-attempt-5/candidate/evidence/official-attempt5-observation.json` and is
  explicitly `release_eligible=false`.
- Applicability policy and component evidence were not updated. No signing, GitHub workflow or
  revision 4 action was started. The official zero-error CITE gate therefore remains closed.

## 2026-08-29 — isolated attempt 6 observation (failed; no retry)

- Created fresh `tastegeo-wfs20-attempt6` attempt-local PostGIS, WFS/WMTS data, history, cache,
  state and result roots while preserving shared services and every earlier attempt.
- Fixed and validated the bounded source, then snapshotted 187 files and invoked the locked offline
  optimized server build exactly once. The source, lock and binary bindings are recorded under
  `.runtime/wfs20-cite-attempt-6/candidate/evidence`; build count is exactly one and the bound
  candidate binary remained unchanged.
- WFS 2.0 was invoked exactly once but did not reach readiness or TEAM Engine because the fresh
  fixture omitted the operator-created durable lock tables required by the fail-closed backend.
  The runner-error manifest and sanitized log are preserved; no cardinality is claimed and no
  retry occurred.
- Applied and verified the attempt-local lock migration before the independent WMTS execution.
  WMTS then ran exactly once and reported 62 total / 42 pass / 6 direct fail / 8 inherited failure /
  6 skip. Candidate readiness and source/binary binding passed; the suite remained FAIL and was not
  retried.
- The six direct WMTS failures are one LegendURL resource assertion plus five GetTile image/format/
  sample-dimension/transparency assertions. A bounded diagnostic proved that all return the same
  HTTP 400 `STYLES` exception because the CITE layer files omit `defaultStyle` and the importer did
  not apply GeoServer's existing global `generic` default. The next source now imports that implicit
  vector default only when the workspace or global style exists. Formatting, warnings-denied
  catalog/WMTS Clippy, 19 catalog tests and 14 WMTS tests pass.
- Structured evidence is preserved at
  `.runtime/wfs20-cite-attempt-6/candidate/evidence/official-attempt6-observation.json` with
  `release_eligible=false`. Applicability/component evidence, signing, GitHub workflows and
  revision 4 were not executed or changed. A fresh candidate and any official rerun require a new
  attempt and separate approval.

## 2026-08-29 — isolated attempt 7 observation (failed; no retry)

- Added fail-closed zero-state lock migration admission. The apply path creates and verifies the
  three durable lock tables transactionally; subsequent preflights verify the binding without
  recreating it. Empty feature-history fixtures must now contain an array-valued `chains` member.
- Created the fresh `tastegeo-wfs20-attempt7` Compose project, PostGIS volume, copied WFS/WMTS data
  directories and separate history/cache/state/result roots while preserving shared services and
  all earlier attempts. Both authenticated preflights passed after the malformed empty history
  fixture was corrected; the lock migration was not applied twice.
- Snapshotted 187 bounded source files and invoked the locked offline optimized server build exactly
  once. The candidate remains bound to source-tree, dependency-lock and binary digests under
  `.runtime/wfs20-cite-attempt-7/candidate/evidence`.
- WFS 2.0 ran exactly once: 183 total / 118 pass / 30 fail / 0 inherited failure / 35 skip. The
  failures are 12 transactional, 9 locking, 5 managed stored-query and 4 feature-version tests.
  The failed publication was preserved and not rerun.
- WMTS ran exactly once: 62 total / 42 pass / 6 direct fail / 8 inherited failure / 6 skip. A bounded
  diagnostic tied all six direct failures to HTTP 400 `Style` rejection: the public WMTS `default`
  pseudo-style was incorrectly coupled to the imported WMS `generic` catalog default.
- The next source separates the public WMTS default from the WMS catalog default and keeps the
  latter as an alias. Formatting, workspace/all-target/all-feature Clippy with warnings denied,
  workspace/all-feature tests and doc tests pass, but this post-run correction is not part of the
  attempt 7 candidate and is not official evidence.
- Structured evidence is preserved at
  `.runtime/wfs20-cite-attempt-7/candidate/evidence/official-attempt7-observation.json` with
  `release_eligible=false`. Applicability/component evidence, signing, GitHub workflows and
  revision 4 were not executed or changed. A fresh candidate and official rerun require separate
  approval.

## 2026-08-29 — isolated attempt 8 observation (failed; no retry)

- Closed the local WFS attempt-7 transaction cascade: GML metadata is separated from application
  properties, the CITE timestamp lexical form is normalized, required string primary keys are
  materialized from public feature identifiers, and temporal mutation parameters cross the SQL
  boundary as text before their database casts. Duplicate managed stored-query identifiers now
  return `DuplicateStoredQueryIdValue` with the query identifier as locator. Exact CITE-shaped
  insert, update, replace, lock and managed-query diagnostics pass against an isolated database
  clone while invalid inserts remain `InvalidValue`.
- `cargo fmt --all -- --check`, workspace/all-feature/all-target Clippy with warnings denied,
  workspace/all-feature tests and explicit workspace/all-feature doc tests passed. The 187-file
  bounded source snapshot was then built once with the locked offline optimized profile. Source,
  dependency-lock and candidate binary binding is recorded under
  `.runtime/wfs20-cite-attempt-8/candidate/evidence`.
- Created the fresh `tastegeo-wfs20-attempt8` Compose project and volume, two separately copied
  data directories, separate history/cache/state/log/result roots and a new lock schema. The WFS
  preflight applied the three-table lock migration exactly once; WFS and WMTS authenticated
  fail-closed preflights then passed.
- The single WFS 2.0 runner invocation failed admission before candidate or TEAM Engine suite
  startup because `CandidateAttemptDirectory` named the WFS profile directory instead of the
  common attempt root. The invocation marker and structured failure are preserved. It was not
  retried, so no attempt-8 WFS cardinality exists and the WFS fixes remain without official CITE
  proof.
- WMTS ran exactly once: 62 total / 42 pass / 6 direct fail / 8 inherited failure / 6 skip. The six
  direct failures remain LegendURL/GetTile image-response failures. A separate same-binary
  diagnostic observed a WMS legend exception representation and a WMTS `NoApplicableCode`
  response; no suite retry was performed.
- Structured evidence is preserved at
  `.runtime/wfs20-cite-attempt-8/candidate/evidence/official-attempt8-observation.json` with
  `release_eligible=false`. Applicability/component evidence was not updated. GitHub workflows,
  signing and revision 4 were not executed.

## 2026-08-29 — WMTS generic rendering and attempt-root regression closure

- Diagnosed the preserved attempt-8 Legend/GetTile failures to GeoServer's mixed global `generic`
  SLD. Added fail-closed support for its exact `isCoverage()` and `dimension(geometry())` dispatch
  filters plus `ElseFilter`; arbitrary unsupported filter functions remain rejected.
- Vector map acquisition now excludes raster-only symbolizers, geometry-dimension rules are applied
  per feature, and mixed generic legends render only their vector swatches. Existing raster-only
  legend rendering remains covered.
- Strengthened the authenticated CITE runner so the candidate binary must share the same common
  attempt root as its explicit environment, data, history, cache and state. The self-test rejects
  both the attempt profile directory and an external binary as invalid roots/bindings.
- Local regression evidence passes for the bounded style parser, mixed Legend, mixed generic vector
  map and runner self-test. A live ignored integration test using the preserved attempt-8 isolated
  data directory and PostGIS confirms the real `sf:AggregateGeoFeature` Legend and WMTS tile decode
  as PNG. Formatting, workspace/all-target/all-feature Clippy with warnings denied,
  workspace/all-feature tests and explicit workspace/all-feature doc tests also pass.
- No attempt-9 optimized candidate or official suite was started. Applicability/component evidence,
  signing, GitHub workflows and revision 4 remain unchanged and require their existing approvals.

## 2026-08-29 — isolated attempt 9 official observation (WFS failed; no retry)

- Created a fresh 187-file bounded source snapshot at revision `d2e352c`, then built the locked,
  offline optimized native candidate exactly once. Source, dependency-lock and binary digests were
  bound and all three remained unchanged after both official executions.
- Created the new `tastegeo-wfs20-attempt9` Compose project and PostGIS volume with separate copied
  WFS/WMTS data directories and independent history, cache, state, log and result roots. Shared
  GeoServer, PostGIS and data directories were not changed.
- WFS authenticated forwarding and lock/history/PostGIS preflight passed, with the lock migration
  applied exactly once. The first WMTS preflight rejected a drifted sample-dimension fixture before
  suite startup; the failure was preserved and the previously validated fixture was copied. The
  corrected preflight passed without consuming the exactly-once suite execution.
- WFS 2.0 ran exactly once: 183 total / 108 pass / 40 fail / 0 inherited failure / 35 skip. EARL
  identifies two failing functional groups: stored-query deletion and invalid-feature insertion.
  Logs and fixture were preserved and the suite was not rerun.
- WMTS ran exactly once and passed: 62 total / 58 pass / 0 fail / 0 inherited failure / 4 skip. The
  skips are the optional request, UpdateSequence request and two TileMatrixSetLimits boundary cases.
- Structured evidence is preserved at
  `.runtime/wfs20-cite-attempt-9/candidate/evidence/official-attempt9-observation.json`. Sanitized
  evidence contains no configured secret or connection-string value. Applicability/component
  evidence was not updated because WFS did not reach zero-error. GitHub workflows, signing and
  revision 4 were not executed.

## 2026-08-29 — attempt 9 WFS failure root cause closed locally (attempt 10 not executed)

- Diagnosed both direct attempt-9 WFS failures and the 38 dependent failures to one authenticated
  forwarding defect. TEAM Engine retained the initial GetCapabilities query on later XML POSTs;
  query-first operation selection therefore sent reader authorization for Transaction and
  DropStoredQuery and produced HTTP 403 before either WFS contract could execute.
- Changed the bounded forwarder classifier so a safely parsed XML entity is authoritative and KVP
  is only the fallback. Regression tests cover stale-read-query/write-body and
  stale-write-query/read-body conflicts without logging either credential.
- Strengthened the authenticated candidate preflight with the exact CITE conflict shape. Against
  the preserved isolated candidate, an invalid feature now reaches the WFS handler and returns HTTP
  400 `InvalidValue`; a managed stored query is created and dropped with HTTP 200. The lifecycle
  leaves managed-query state empty and does not mutate PostGIS, durable history or the binary.
- PowerShell parsing, forwarder and console-runner self-tests, `cargo fmt --all -- --check`,
  workspace/all-target/all-feature Clippy with warnings denied, workspace/all-feature tests and doc
  tests pass.
- No attempt-10 source snapshot, optimized candidate, zero-state fixture or official suite was
  created or executed. Attempt 9 remains preserved failed evidence. Applicability/component
  evidence, GitHub workflows, signing and revision 4 remain unchanged.

## 2026-08-29 — isolated attempt 10 WFS observation (failed; no retry)

- Fixed and bound the authenticated forwarder/preflight/runner tools alongside the existing
  187-file Rust source snapshot, then built one locked, offline optimized candidate exactly once.
  The resulting native binary is recorded in the attempt-local source/binary manifest.
- Created the fresh `tastegeo-wfs20-attempt10` Compose project and PostGIS volume with copied WFS
  data, empty durable history and independent cache, state, log and result roots. Shared GeoServer,
  PostGIS and data directories were not changed.
- The strengthened preflight passed the exact stale-GetCapabilities-query/XML-write contract:
  invalid feature returned HTTP 400 `InvalidValue`, stored query create/drop returned HTTP 200,
  and the attempt-local lock migration was applied exactly once.
- WFS 2.0 ran exactly once: 183 total / 112 pass / 36 fail / 0 inherited failure / 35 skip. It was
  not rerun. The attempt-9 403 authorization failures are removed, but HTTP-400 write/lock/query
  cascades, temporal lexical handling, lock response URI, exception identity, transaction response
  counts, updated properties and version-navigation assertions remain.
- Source, Cargo lock, candidate binary, bound execution tools and durable history remained
  unchanged. Sanitized published evidence contains no configured secret or connection-string
  value. The fixture and logs are preserved at
  `.runtime/wfs20-cite-attempt-10` and `.runtime/ogc-cite-observation-wfs20-a10-r1`.
- Attempt 10 remains `release_eligible=false`; applicability/component evidence was not updated.
  GitHub workflows, signing and revision 4 were not executed.

## 2026-08-29 — attempt 10 remaining-failure source closure (attempt 11 not executed)

- Classified the 36 nonpassing assertions as a small set of direct boundary defects plus
  transaction, lock, stored-query and feature-version cascades.
- Fixed the shared XML mutation parser to accept exactly one safe leading XML declaration. Exact
  official-shaped Transaction, LockFeature and CreateStoredQuery regression fixtures now pass;
  DTD/entity/PI and misplaced/duplicate declaration rejection remains fail closed.
- Added WFS 2.0 KVP `LockFeature` planning and routed empty-body KVP requests into the same bounded,
  authenticated owner-bound lease execution used by XML locking.
- Materialized the exact required string `id` field from validated `gml:id` for CITE Insert and
  Replace before schema validation. Added regression coverage using the actual required-key and
  date-time shapes.
- Normalized PostGIS date-time text at GML feature/property serialization, preventing the CITE
  comparison consumer from receiving the non-XSD date-time lexical form observed in attempt 10.
- Extended the bounded managed stored-query subset to cover the official Abstract-bearing template
  and bounded fixed PropertyIsLike literals. Exact HTTP lifecycle tests verify create, invoke,
  duplicate, unsupported-language, drop and nonexistent-drop response contracts.
- Verification passed: `git diff --check`, `cargo fmt --all -- --check`, workspace/all-target/
  all-feature Clippy with `-D warnings`, workspace all-feature tests and doc tests.
- No attempt-11 snapshot, optimized candidate, zero-state fixture or official suite was built or
  executed. Attempt 10 evidence remains preserved and failed. Applicability/component evidence,
  GitHub workflow, signing and revision 4 were not executed. Attempt 11 still requires separate
  exactly-once approval.

## 2026-08-29 — isolated attempt 11 WFS observation (failed; no retry)

- Created a fresh 187-file bounded source snapshot at revision `d2e352c` and built the locked,
  offline optimized native candidate exactly once. The snapshot digest, Cargo lock digest and
  candidate binary digest are bound under
  `.runtime/wfs20-cite-attempt-11/candidate/evidence`; all three invocation markers have
  cardinality one.
- Created the new `tastegeo-wfs20-attempt11` Compose project and PostGIS volume with a separately
  copied data directory, empty durable history and independent cache, state, log and result roots.
  The attempt-local PostGIS container remains running so the failed fixture can be diagnosed.
- The fail-closed preflight ran once and passed authenticated forwarding, PostGIS feature binding
  and the zero-state three-table lock migration in schema `tastegeo_wfs_lock_a11`. The preflight
  did not change the candidate binary or initial history.
- WFS 2.0 then ran exactly once: 183 total / 133 pass / 25 fail / 0 inherited failure / 25 skip.
  It was not rerun. Compared with attempt 10, eleven failures and ten skips were removed, but the
  suite remains nonconformant.
- The remaining direct groups are temporal filter (10 failures), transactional WFS (5), locking
  WFS (6) and feature versions (4). Diagnostics identify RFC3339 `Z`/period parsing and HTTP 400
  temporal requests; insert/replace/update response and mutation semantics; LockFeature/
  GetFeatureWithLock HTTP 400 plus non-absolute lock URIs; and version-transition prerequisites
  that leave predecessor/successor assertions without the expected result nodes.
- Durable history changed during the mutation suite as expected and is preserved with the
  attempt-local database. The bound binary still matches both the source/binary manifest and the
  official execution manifest. Sanitized reports are preserved at
  `.runtime/ogc-cite-observation-wfs20-a11-r1` and the structured observation at
  `.runtime/wfs20-cite-attempt-11/candidate/evidence/official-attempt11-observation.json`.
- Attempt 11 is `release_eligible=false`; applicability/component evidence was not updated.
  GitHub workflows, signing and revision 4 were not executed. A new official run requires source
  remediation, a fresh zero-state attempt and separate exactly-once approval.

## 2026-08-29 — attempt 11 remaining-failure source remediation (attempt 12 not executed)

- Accepted the exact bounded GML 3.2 temporal shapes used by CITE: temporal-object `frame`, direct
  period positions, RFC 3339 `Z` and offset lexical values. Reversed/mixed temporal types and
  unsupported attributes remain rejected.
- Added bounded GML 3.2 `MultiCurve` and `MultiSurface` transaction decoding through the existing
  validated multi-line and multi-polygon models, covering the observed Insert/Replace payloads.
- Restored inherited `gml:description` and `gml:name` output for declared AbstractFeature schemas
  that omit `boundedBy`, including the observed post-update property contract.
- Published absolute GET and POST bindings for the implemented LockFeature/GetFeatureWithLock KVP
  and XML paths; Transaction remains POST-only. Locked reads now validate against the published
  schema while retaining backing-schema CRS and datastore execution.
- Isolated four period failures to the pinned TEAM Engine implementation: it emits a valid
  whole-second `Z` instant internally and immediately reparses it with a fractional-seconds-
  mandatory formatter before issuing HTTP. Server data was not modified to conceal this harness
  defect. A corrected official suite revision or separately approved digest-bound harness patch
  is required. Upstream `master` (`1.44-SNAPSHOT`) still contained the same formatter when checked
  on 2026-08-29.
- Verification passed: `git diff --check`, `cargo fmt --all -- --check`, workspace/all-target/
  all-feature Clippy with `-D warnings`, workspace all-feature tests and doc tests.
- Attempt 12 was not built or executed. Attempt 11 fixture and logs remain preserved; no
  applicability/component evidence, GitHub workflow, signing or revision 4 action was performed.

## 2026-08-29 — digest-bound WFS 2.0 ETS 1.43 RFC3339 harness patch

- Bound the unmodified ETS source to revision `843c9f358d32cd5ef92c0dd5bbb6ff6c08f6092a`, Git tree
  `d91e4d58c3ae92407eb09e00bc275446ba51c513`, a deterministic source archive digest and a canonical
  tracked-source digest. The original checkout remains clean and unchanged.
- Added the two-file allowlisted patch
  `tools/ogc-cite-patches/wfs20-1.43/timeutils-rfc3339-z.patch`. Its fixed SHA-256 is recorded in
  `docs/ogc-cite-wfs20-143-rfc3339-patch-policy.json`; any revision, tree, path or patch-byte drift
  fails before the build.
- Replaced only the mandatory fractional-second formatter in the add/subtract-one-day harness paths
  with `ISO_OFFSET_DATE_TIME`. Four direct tests prove whole-second and fractional-second `Z` values
  retain the same instant and exactly the existing plus/minus-one-day meaning.
- The isolated policy-bound Maven 3.9.11 build passed all 10 `VerifyTimeUtils` tests with zero
  failures, errors or skips. The AIO JAR byte length and SHA-256, original source identities, exact
  patch diff/digest and patched-source digest are recorded in
  `.runtime/ogc-cite-harness-patches/wfs20-1.43-rfc3339-v1/wfs20-1.43-rfc3339-patch-manifest.json`.
- Four pre-artifact staging failures are preserved separately: a nested-worktree patch-application
  boundary rejected before Maven, a missing offline clean plugin, a missing offline Surefire
  provider and an incomplete Windows long-path checkout. None produced or promoted an artifact.
  The successful builder now uses an isolated long-path-enabled ETS clone and verifies a clean exact
  checkout before patching.
- Static policy/source/patch verification and independent archive, patch, artifact byte and class
  checks pass. The evidence remains `release_eligible=false`; attempt 12, applicability/component
  evidence, GitHub workflows, signing and revision 4 were not executed.

## 2026-08-30 — isolated WFS 2.0 attempt 12 with digest-bound ETS patch (failed; no retry)

- Confirmed no pre-existing attempt-12 root, output, container or volume, then created one bounded
  187-file source snapshot and built the optimized native candidate exactly once. Source,
  Cargo.lock, binary and harness patch identities are bound under
  `.runtime/wfs20-cite-attempt-12/candidate/evidence`.
- Created fresh `tastegeo-wfs20-attempt12` PostGIS, a separate 64-file data-directory copy, empty
  durable history, cache/state/log/result roots and lock schema `tastegeo_wfs_lock_a12`. Shared
  GeoServer, PostGIS and data directories were not changed.
- Replaced exactly one attempt-local ETS dependency entry with the approved digest-bound WFS 2.0
  ETS 1.43 AIO artifact. The entry bytes equal the approved artifact and the original dependency,
  patch manifest, artifact and patched dependency ZIP digests are recorded in
  `wfs20-harness-runtime-binding.json`.
- Authenticated forwarding plus lock/history/PostGIS preflight ran exactly once and passed. The
  official WFS 2.0 suite then ran exactly once: 183 total / 136 pass / 22 fail / 0 inherited
  failure / 25 skip. The FAIL result was preserved and not rerun.
- Temporal filter now reports 10 pass / 0 fail / 10 skip, proving the whole-second RFC3339 `Z`
  harness defect is closed. Remaining failures are spatial filter 10, transactional WFS 2,
  locking WFS 6 and feature versions 4. Spatial assertions became applicable under the current
  advertised capability and are not converted to skips.
- Source, binary and patched runner dependency remained bound after execution. Sanitized evidence
  contains zero configured secret or credentialed-URI occurrences. Structured evidence is at
  `.runtime/wfs20-cite-attempt-12/candidate/evidence/official-attempt12-observation.json`; the
  fixture and running attempt-local PostGIS are retained for diagnosis.
- Attempt 12 is `release_eligible=false`; applicability/component evidence was not updated.
  GitHub workflows, signing and revision 4 were not executed.

## 2026-08-30 — attempt 12 remaining 22-failure source remediation (attempt 13 not executed)

- Correlated all 22 preserved failures to three shared implementation boundaries: WFS 2.0
  EPSG:4326 BBOX axis/scalar validation, owner-bound empty Transaction lock cleanup and immutable
  version RID lookup through the standard GetFeatureById stored query.
- WFS 2.0 spatial filters now canonicalize a BBOX ValueReference against the published schema,
  reject scalar operands as `InvalidParameterValue`, and decode authority-axis envelopes into the
  internal x/y order before datastore lowering.
- A zero-operation Transaction is accepted only with one safe lock identifier and `ALL` release.
  Authorization derives the complete resource scope from that owner-bound token, then bounded
  lease cleanup executes without opening a datastore mutation transaction. Invalid, expired and
  foreign tokens remain fail closed.
- Standard GetFeatureById requests for immutable Update/Replace version identifiers now resolve
  against durable feature history before physical datastore fallback. HTTP regressions prove the
  version snapshot is returned and the official-shaped empty Transaction releases its lock.
- Verification passed: `git diff --check`, `cargo fmt --all -- --check`, workspace/all-target/
  all-feature Clippy with warnings denied, workspace all-feature tests and workspace doc tests. The
  WFS crate passed 92 tests; the server suite passed 166 tests with five explicit external-fixture
  ignores.
- Attempt 13 source snapshot, optimized candidate, zero-state fixture and official suite were not
  created or executed. Attempt 12 evidence remains preserved and failed; its 22 official failures
  are not marked passed until a separately approved exactly-once attempt 13 succeeds. No
  applicability/component evidence, GitHub workflow, signing or revision 4 action was performed.

## 2026-08-30 — isolated attempt 13 stopped at fixture readiness (no retry)

- Zero-state admission confirmed that the attempt-13 root, output, Compose resources, container and
  volume were absent. A bounded 187-file source snapshot was created and the locked offline
  optimized native candidate was built exactly once. Source, Cargo.lock and binary identities were
  recorded and remained unchanged.
- A fresh `tastegeo-wfs20-attempt13` Compose project and PostGIS volume were requested exactly once
  with a separate 64-file data directory, empty history and independent cache/state/log/result
  roots. Shared GeoServer, PostGIS and data directories were not used.
- The new PostGIS container exited during initialization because the attempt-local initializer
  requested a nonexistent `template_postgis` database template. The verified clean-volume contract
  creates the CITE database normally and installs the PostGIS extension in a second bootstrap step.
- The failed container, volume, initializer and logs are preserved. The attempt was not restarted,
  the non-zero volume was not reused, and no automatic retry occurred.
- Cardinality is candidate build 1, fixture Compose startup 1, authenticated preflight 0 and
  official WFS suite 0. Therefore attempt 13 produced no conformance cardinality and attempt 12
  remains the latest official failed observation.
- Sanitized structured evidence is stored under
  `.runtime/wfs20-cite-attempt-13/candidate/evidence`. No applicability/component evidence, GitHub
  workflow, signing or revision 4 action was performed. A new zero-state official execution
  requires a separately approved next attempt after correcting the initializer contract.

## 2026-08-30 — isolated WFS 2.0 attempt 14 (failed; preserved; no retry)

- Added a tracked, bounded PostGIS initializer template that creates the CITE database before
  reconnecting to install the PostGIS extension. Static validation passed for ordering, one-time
  secret materialization, UTF-8/LF encoding, authenticated-preflight parser compatibility and
  rejection of the unavailable `template_postgis` path.
- Zero-state admission confirmed no attempt-14 root, output, container or volume. A bounded
  187-file source snapshot was created and the locked offline optimized native candidate was built
  exactly once. Source, Cargo.lock and binary identities remained bound after the build and suite.
- Created fresh `tastegeo-wfs20-attempt14` PostGIS resources, a separate 64-file data-directory
  copy, durable history, cache/state/log/result roots and lock schema `tastegeo_wfs_lock_a14`.
  Fixture readiness passed. Shared GeoServer, PostGIS and data directories were not changed.
- Authenticated forwarding preflight ran exactly once and passed; the attempt-local lock migration
  was applied and lock/history/PostGIS binding passed. The official digest-bound WFS 2.0 suite then
  ran exactly once and was not retried.
- Official result: 183 total / 141 pass / 17 fail / 0 inherited failure / 25 skip. Failed groups are
  spatial filter 8, transactional WFS 4, locking WFS 3 and feature versions 2. The result remains
  FAIL and no applicability threshold was relaxed.
- The attempt-14 container, volume, fixture, sanitized log, EARL report and summary are preserved.
  Structured evidence is at
  `.runtime/wfs20-cite-attempt-14/candidate/evidence/official-attempt14-observation.json` and the
  decision is recorded in ADR 0520.
- Attempt 14 is `release_eligible=false`. No applicability/component evidence, GitHub workflow,
  signing or revision 4 action was performed. The next official run requires remediation of the
  17 remaining failures and a new explicit exactly-once approval.

## 2026-08-30 — attempt 14 remaining 17-failure source remediation (attempt 15 not executed)

- Correlated the 17 preserved failures to multi-geometry BBOX lowering/validation, materialized
  GML replacement properties, mutable-root/history lookup separation and lock-token exception
  semantics. The remediation contract is recorded in ADR 0521.
- A BBOX without `ValueReference` now evaluates every declared spatial property with OR semantics;
  BBOX, spatial and distance validation accepts any declared Geometry/Geography attribute instead
  of only the preferred geometry.
- WFS-T Insert/Replace preserves materialized `gml:description` and `gml:name`. Explicit
  `fes:ResourceId` filters remain the durable-history surface, while a fixed `GetFeatureById`
  stored query for a mutable root RID uses the live datastore. This prevents retained history from
  making a deleted feature appear available without breaking exact historical ResourceId reads;
  immutable `-vN` and explicit version navigation remain durable.
- In-memory and PostGIS lock backends now return `MissingParameter("LOCKID")` when an active lease
  protects a mutation target and the transaction omits its lock identifier; the OWS mapping emits
  the official `MissingParameterValue` contract.
- Focused filter (24), datastore-api (16), WFS (93) and WFS HTTP lifecycle tests pass. Full
  validation passes: `git diff --check`, `cargo fmt --all -- --check`, workspace/all-target/
  all-feature Clippy with warnings denied, workspace all-feature tests and all workspace doc tests.
  The server library passed 166 tests with five explicit external-fixture ignores.
- Attempt 15 source snapshot, optimized candidate, fixture, preflight and official suite were not
  created or executed. Attempt 14 remains the latest official failed result. Applicability and
  component evidence, GitHub workflows, signing and revision 4 were not changed or run.

## 2026-08-30 — isolated WFS 2.0 attempt 15 (failed; preserved; no retry)

- Zero-state admission confirmed that the attempt root, official output, Compose container and
  volume were absent. A bounded 187-file native source snapshot was created and the locked offline
  optimized candidate was built exactly once. Source, Cargo.lock and binary identities remained
  bound after the suite.
- A fresh `tastegeo-wfs20-attempt15` PostGIS volume, separate 64-file data directory, empty durable
  history and independent cache/state/log/result roots were created. Fixture readiness,
  authenticated forwarding, zero-state lock migration and lock/history/PostGIS binding passed.
- The digest-bound ETS 1.43 WFS 2.0 suite ran exactly once. Official result: 183 total / 144 pass /
  14 fail / 0 inherited failure / 25 skip. Failed groups are spatial filter 8, transactional WFS
  2, locking WFS 2 and feature versions 2.
- Attempt 14 to 15 closed three assertions: transactional WFS improved from 9/4 to 11/2 and
  locking WFS from 7/3 to 8/2. Spatial BBOX and feature-version boundary groups did not improve.
- The remaining symptoms are empty secondary-geometry BBOX results, replaced features missing the
  supplied `gml:identifier`, HTTP 400 for two GetFeatureWithLock shapes and null-child failures for
  predecessor/successor boundary cases. No failure was reclassified or hidden.
- Candidate, container, volume, fixture, sanitized log, EARL report and summary are preserved.
  Structured evidence is at
  `.runtime/wfs20-cite-attempt-15/candidate/evidence/official-attempt15-observation.json`; ADR 0522
  records the decision. Configured-value scanning found zero occurrences in sanitized evidence.
- Attempt 15 is `release_eligible=false` and was not retried. Applicability/component evidence,
  GitHub workflows, signing and revision 4 were not changed or executed. A later official run
  requires source remediation and a new explicit exactly-once approval.

## 2026-08-30 — attempt 15 remaining 14-failure remediation (attempt 16 not executed)

- Mapped the preserved 14 failures to spatial-filter literal axis inversion (8), separated GML
  versus application identifiers during Replace (2), unprojected internal datastore columns in
  GetFeatureWithLock snapshots (2), and an ETS DOM request-construction defect before HTTP (2).
  ADR 0523 records the bounded decisions.
- FES/GML BBOX literals now retain their declared coordinate order. Replace persists the
  application identifier through the datastore while retaining `gml:identifier` only in the
  immutable version snapshot. GetFeatureWithLock now applies the public schema projection before
  validating and leasing the aggregate snapshot.
- Added a separate combined ETS 1.43 v2 patch, policy and static verifier for the two pre-request
  versioning failures. It replaces nullable DOM `adoptNode` use with deep `importNode`, guards the
  missing-sibling case, preserves the approved RFC3339 correction, changes only four allowlisted
  upstream files and binds five regression tests. The original v1 patch and attempt 12–15 evidence
  remain unchanged.
- Full validation passes: `git diff --check`, formatting, workspace/all-target/all-feature Clippy
  with warnings denied, workspace all-feature tests and workspace doc tests. Focused WFS parser,
  BBOX and identifier tests pass. The attempt-local PostGIS lock backend and exact CITE
  GetFeatureWithLock ALL/SOME regression also pass with the complete candidate environment bound.
- The v2 harness patch static verifier passes with `build_executed=false` and
  `attempt_16_executed=false`. No attempt-16 candidate, harness artifact, fixture, container,
  volume or official suite was created or run. The 14 official failures therefore remain open
  until a separately approved exactly-once attempt 16 succeeds.
- Applicability/component evidence, GitHub workflows, signing and revision 4 were not changed or
  executed.

## 2026-08-30 — WFS 2.0 attempt 16 stopped at runner admission (preserved; no retry)

- Extended the digest-bound ETS builder to accept the fixed v1 and v2 policy identities while
  preserving path confinement, source revision, allowlist and create-new output controls. The v2
  build ran exactly once; both upstream regression classes passed and all five required tests were
  present. Its artifact and manifest digests were recorded.
- Snapshotted 187 native files and built the locked offline optimized candidate exactly once.
  Source, Cargo.lock, v2 harness artifact and native binary bindings passed. A fresh attempt-16
  PostGIS container and volume started exactly once with isolated data, history, cache, state,
  logs and results.
- Authenticated forwarding, zero-state lock migration and lock/history/PostGIS binding preflight
  passed. A separate runner-source copy replaced exactly one WFS dependency entry with the v2
  artifact and bound the resulting archive digest.
- The official runner process was invoked exactly once but rejected a repository-relative
  `CandidateDataDirectory`; its contract requires a fully qualified path. This happened before
  candidate/TEAM Engine startup, official output creation or any official WFS assertion.
- Final cardinality is ETS artifact build 1, native candidate build 1, fixture startup 1,
  authenticated preflight 1, official runner process 1 and official WFS 2.0 suite 0. Candidate and
  harness bytes remained unchanged.
- Attempt 16 was not retried. Its container, volume, fixture, invocation marker and logs are
  preserved. Structured evidence is under
  `.runtime/wfs20-cite-attempt-16/candidate/evidence/official-attempt16-admission-failure.json`;
  ADR 0524 records the failure.
- The previous 14 official failures remain open. Applicability/component evidence, GitHub
  workflows, signing and revision 4 were not changed or executed. A corrected new zero-state
  attempt requires separate approval.

## 2026-08-30 — WFS 2.0 attempt 17 passed with absolute runner inputs

- Added a fail-closed WFS 2.0 official invocation wrapper that materializes all ten filesystem
  inputs as absolute paths, confines them to the attempt/runtime roots, rejects relative or linked
  inputs, and uses create-new invocation evidence. Its static regression self-test passed without
  starting the runner.
- Reused the existing digest-bound ETS 1.43 v2 artifact without rebuilding it. An attempt-local
  runner source copied and replaced exactly one dependency entry; artifact and patched archive
  digests were bound and remained unchanged.
- Snapshotted 187 native files and built the locked offline optimized candidate exactly once.
  Source, Cargo.lock, execution tools and binary remained bound after execution.
- Started the fresh `tastegeo-wfs20-attempt17` fixture exactly once. PostGIS readiness,
  authenticated forwarding, lock migration and lock/history/PostGIS binding preflight passed.
- Ran the official WFS 2.0 suite exactly once: 183 total / 158 pass / 0 fail / 0 inherited failure /
  25 applicability skips. EARL independently has the same 183/158/0/25 cardinality; the skip set is
  basic 23, joins 1 and locking 1.
- Configured-value scanning found zero occurrences in sanitized official evidence. The fixture,
  container, volume, reports and logs are preserved. Structured evidence is at
  `.runtime/wfs20-cite-attempt-17/candidate/evidence/official-attempt17-observation.json`; ADR 0525
  records the result.
- Applicability/component evidence was not updated. No automatic rerun, GitHub workflow, signing
  or revision 4 action was performed.

## 2026-08-30 — WFS 2.0 full-applicability fixture implementation (attempt 18 not executed)

- Decomposed attempt 17's 25 skips into 24 fixture-closable assertions and one ETS version-gated
  assertion. The fixed release profile remains WFS 2.0.0; the remaining LockFeature assertion is
  hard-gated by ETS 1.43 to WFS 2.0.2, so the maximum valid fixed-profile result is 182 pass / zero
  fail / one skip rather than a mislabeled 183/183.
- WFS capabilities now advertise a transform-supported alternate CRS plus LineString, Curve and
  Polygon operands. PostGIS discovery publishes precise Point, Curve, Surface and multi-geometry
  schema hints for DescribeFeatureType and spatial-join selection.
- Nullable null feature properties now serialize as explicit `xsi:nil="true"`. Added deterministic
  attempt-local date/dateTime columns and nil rows for AggregateGeoFeature and EntitéGénérique.
- Added a confined, link-rejecting and one-shot data_dir preparer, required read-only initializer
  mount, execution-tool binding and machine-readable 24+1 accounting contract. Existing shared
  GeoServer, PostGIS and data_dir are untouched.
- PowerShell parser/self-test, `git diff --check`, formatting, workspace/all-target/all-feature
  Clippy with warnings denied, workspace all-feature tests and doc tests pass. ADR 0526 records the
  protocol boundary. Applicability/component evidence was not updated, and attempt 18, GitHub
  workflows, signing and revision 4 were not executed.

## 2026-08-30 — opt-in WFS 2.0.2 contract and execution profile (attempt 18 not executed)

- Added a disabled-by-default `GEOSERVER_RS_WFS_202=true` profile. It negotiates unversioned
  GetCapabilities to 2.0.2, advertises both 2.0.2 and 2.0.0, preserves client-ordered
  AcceptVersions and explicit 2.0.0, and rejects explicit 2.0.2 at the server boundary when the
  profile is disabled.
- Generalized WFS 2.0 parsing, GML 3.2 serialization, joins, property streaming, schema output and
  versioned transaction responses to retain either negotiated 2.0.0 or 2.0.2 without changing the
  WFS 2.0.0 default.
- Added the 2.0.2 LockFeature `lockId` plus query error contract: HTTP 400 and
  `OperationParsingFailed`; the 2.0.0 compatibility path remains `InvalidParameterValue` at
  `LOCKID`.
- Added a candidate/WFS-suite-confined runner switch that injects the profile only into the
  isolated native process and records it in the execution manifest. A machine-readable execution
  profile and fail-closed static verifier bind the 183/183 target while forbidding evidence updates
  before observation.
- Source review identified an ETS 1.43 LockFeature response-node mismatch on the newly selected
  assertion. No harness patch was made. A corrected upstream artifact or separately approved,
  digest-bound minimum patch is required before attempt 18.
- Focused WFS tests (98 passed), profile/runner self-test, formatting, workspace all-target/all-
  feature Clippy with warnings denied, workspace all-feature tests, standalone workspace doc tests
  and `git diff --check` pass. Official suites, attempt 18, GitHub workflows, signing and revision 4
  were not run.

## 2026-08-30 — ETS 1.43 LockFeature response-node patch (attempt 18 not executed)

- Bound the minimum correction to ETS 1.43 revision
  `843c9f358d32cd5ef92c0dd5bbb6ff6c08f6092a`, its Git tree, original archive SHA-256 and
  normalized source-tree SHA-256. The previously approved RFC3339/DOM v2 patch is retained as a
  separately digest-bound base.
- The new patch changes exactly one Java source line in
  `LockFeatureTests#lockFeatureWithLockIdAndQuery`: the successful response lookup now selects
  `LockFeatureResponse` rather than `FeatureCollection`. Request construction, HTTP status and
  `OperationParsingFailed` assertions remain unchanged.
- The pinned Maven 3.9.11/Java 21 offline artifact build executed exactly once. All 29 selected
  tests passed with zero failure/error/skip. The AIO artifact is 47,894,288 bytes with SHA-256
  `54d567ad59574dc4ef4031664e733d00a494f0076c34365b9e870ba0c4ac2b67`.
- Independent static verification confirms the original bindings, one-line diff, base and new
  patch digests, manifest, artifact bytes/digest and required class entries. The WFS 2.0.2 profile
  verifier and `git diff --check` also pass.
- Patch evidence remains `release_eligible=false`; applicability/component evidence was not
  updated. Attempt 18, official suites, GitHub workflows, signing and revision 4 were not run.

## 2026-08-30 — WFS 2.0.2 official attempt 18 failed and preserved

- Built the source-bound optimized candidate exactly once and started the fresh attempt-local
  PostGIS fixture exactly once. Authenticated forwarding, WFS 2.0.2 readiness, lock migration and
  lock/history/PostGIS binding passed.
- Injected the digest-bound ETS 1.43 v3 artifact exactly once. Artifact entry, patched dependency
  archive, source snapshot and candidate binary remained bound and unchanged.
- Ran the official WFS 2.0 suite exactly once: 183 total / 164 passed / 18 failed / one skipped.
  EARL independently reports the same cardinality. The failed groups are simple 2, basic 4,
  spatial join 1, transactional 8, locking 1 and feature versions 2.
- The primary observed defect is detached application-feature XML that contains `xsi:nil` without
  a feature-local `xmlns:xsi` declaration, causing sampler parse failures and cascading HTTP 400 or
  mutation-count failures. The remaining LockFeature test skipped because the runner input URL was
  still fixed to `VERSION=2.0.0`, despite candidate-side WFS 2.0.2 readiness.
- No retry was performed. Attempt 18 fixture, container, volume, official results and logs are
  preserved. Applicability/component evidence, GitHub workflows, signing and revision 4 were not
  changed or executed. ADR 0529 and the structured observation record the failure.

## 2026-08-30 — attempt 18 root-cause remediation (attempt 19 not executed)

- Nullable application features now carry a feature-local XML Schema Instance namespace whenever
  they emit an explicit nillable null property. The regression first reproduced the detached
  feature failure, then passed with the local `xmlns:xsi` binding.
- The opt-in WFS 2.0.2 official runner now derives one effective target protocol version and
  materializes `VERSION=2.0.2` in the runner input URL. It rejects suite, target or pinned base
  contract drift and records the effective version in the sanitized execution manifest.
- The WFS 2.0.2 machine-readable profile now binds the 2.0.0 base contract to the 2.0.2 target URL
  with a fail-closed policy. Runner self-test also proves normal 2.0.0 preservation, 2.0.2
  selection and drift rejection.
- Focused Rust regression, runner contract/self/static checks, PowerShell parsing, formatting,
  `git diff --check`, workspace all-target/all-feature Clippy with warnings denied, workspace
  all-feature tests and standalone doc tests pass. ADR 0530 records the decision.
- Attempt 19 candidate, fixture and official suite were not built, created or executed. GitHub
  workflows, signing and revision 4 were not run; the next official run remains a separate
  exactly-once approval boundary.

## 2026-08-30 — WFS 2.0.2 official attempt 19 failed and preserved

- Confirmed zero-state admission, verified the existing digest-bound ETS 1.43 v3 artifact without
  rebuilding it, fixed a 187-file native source snapshot and built the source-bound optimized
  candidate exactly once.
- Started the fresh attempt-local PostGIS fixture exactly once. Authenticated forwarding, WFS
  2.0.2 readiness, zero-state lock migration and lock/history/PostGIS binding all passed. The
  official execution manifest confirms target protocol version 2.0.2.
- Ran the official WFS 2.0 suite exactly once: 183 total / 149 passed / 24 failed / 10 skipped.
  EARL independently reports the same cardinality. Failure groups are query management 5, locking
  5, basic filters 7, versioning 1, basic requests 2, spatial join 1 and simple stored queries 3.
  All ten skips are temporal assertions rejected because the selected date fixture lacks timezone
  support in ETS.
- Attempt 18's detached-feature `xsi` namespace parsing defect did not recur. The remaining results
  expose separate WFS 2.0.2 exception, stored-query, locking, nil-filter, join and versioning
  semantics.
- Source, Cargo.lock, binary, execution-tool, v3 artifact-entry, patched dependency, EARL and CTL
  bindings passed after execution. Structured evidence is at
  `.runtime/wfs20-cite-attempt-19/candidate/evidence/official-attempt19-observation.json`; ADR 0531
  records the failure.
- No retry was performed. The fixture, container, volume, logs and official results remain
  preserved. Applicability/component evidence, GitHub workflows, signing and revision 4 were not
  changed or executed.

## 2026-08-30 — attempt 19 failure remediation (attempt 20 not executed)

- Corrected the WFS 2.0.2 OWS 1.1 exception boundary, including raw request classification and
  AcceptVersions handling. This addresses the shared namespace mismatch across locking, invalid
  filters, resource errors and unsupported parameters.
- Corrected WFS 2.0.2 Create/DropStoredQuery admission and managed-query version retention. Fixed
  stored-query descriptions now emit the canonical OGC HTTP identifier while deprecated URN input
  remains accepted.
- Added FES PropertyIsNil support, QName-aware duplicate self-join validation and whitespace-safe
  fixed stored-query LockFeature parsing, with focused regressions for the attempt 19 request
  shapes.
- Bound PostgreSQL date fixture values to UTC and emit `YYYY-MM-DDZ` in GML while preserving
  explicit offsets and timestamptz behavior. The fixture contract now records this timezone
  policy.
- Focused regressions, fixture/profile static checks, formatting, workspace all-target/all-feature
  Clippy with warnings denied, workspace all-feature tests, standalone doc tests and
  `git diff --check` pass.
- ADR 0532 records the remediation and evidence boundary. Attempt 20 candidate, zero-state
  fixture and official suite were not created or executed; applicability/component evidence,
  GitHub workflows, signing and revision 4 remain unchanged.

## 2026-08-30 — WFS 2.0.2 attempt 20 authenticated admission failure

- Confirmed zero-state admission and the existing digest-bound ETS 1.43 v3 artifact without
  rebuilding it. Fixed a 187-file native source snapshot and built the source-bound optimized
  candidate exactly once; source and binary binding passed.
- Started the fresh attempt-local PostGIS fixture exactly once. The new Compose project, volume
  and database readiness passed, and shared PostGIS and the shared data directory were not used.
- Invoked authenticated preflight exactly once. The candidate exited before readiness, so the
  admission gate failed and the official WFS 2.0 suite was not started. No official cardinality is
  claimed for attempt 20.
- The current preflight failure path did not persist candidate child stdout/stderr, so the exact
  startup error cannot be established from preserved evidence. Before a future official attempt,
  the diagnostic boundary must persist redacted child output and exit code fail-closed.
- The attempt directory, candidate, PostGIS container, volume, zero-state history, marker and logs
  remain preserved. Structured evidence is at
  `.runtime/wfs20-cite-attempt-20/candidate/evidence/official-attempt20-admission-failure.json`;
  ADR 0533 records the boundary.
- No automatic retry, harness injection, official suite, GitHub workflow, signing or revision 4
  action occurred.

## 2026-08-30 — authenticated preflight diagnostic boundary remediation

- Added a fail-closed candidate process diagnostic boundary for authenticated CITE preflight.
  Candidate stdout and stderr are collected only after process termination, redacted in memory and
  persisted with create-new semantics beside exit metadata.
- Exact supplied secrets and database URI userinfo, Authorization, Bearer and password-shaped
  fallback patterns are removed before persistence. The metadata records only termination reason,
  exit code, byte counts and content digests.
- Failure and success termination metadata, secret-pattern redaction, overwrite rejection and
  capture-before-dispose integration regressions pass. Relevant PowerShell parsing, WFS 2.0.2
  absolute-path runner self-test and `git diff --check` pass.
- ADR 0534 records the decision. Attempt 20 was not retried, and attempt 21 candidate, fixture,
  harness injection and official suite were not created or executed. GitHub workflows, signing and
  revision 4 remain unchanged.

## 2026-08-30 — WFS 2.0.2 official attempt 21 failed and preserved

- Confirmed zero-state admission and verified the existing digest-bound ETS 1.43 v3 artifact without
  rebuilding it. Fixed a 187-file native source snapshot and built the source-bound optimized
  candidate exactly once; source/binary and diagnostic execution-tool binding passed.
- Started the fresh attempt-local PostGIS fixture exactly once. Authenticated forwarding, WFS 2.0.2
  readiness, zero-state lock migration and lock/history/PostGIS binding passed. The new diagnostic
  boundary recorded redacted successful-preflight output without retaining fixture credentials.
- Injected the ETS v3 artifact once and ran the official WFS 2.0 suite exactly once: 183 total / 172
  passed / 11 failed / zero skipped. EARL independently records the same cardinality.
- Ten failures are temporal filter HTTP 400 responses: two each for After instant, After instant with
  offset, After period, Before period and During period. The remaining HTTP 400 is
  `SpatialJoinTests#joinWithIntersects`. Attempt 20's readiness failure did not recur.
- Source, Cargo.lock, binary, execution-tool, v3 artifact, patched dependency, execution-manifest,
  EARL, CTL and sanitized-log bindings pass. Structured evidence is at
  `.runtime/wfs20-cite-attempt-21/candidate/evidence/official-attempt21-observation.json`; ADR 0535
  records the failure.
- No retry or acceptance-policy relaxation occurred. Candidate, fixture, container, volume, logs and
  official output remain preserved. GitHub workflows, signing and revision 4 were not executed.

## 2026-08-30 — attempt 21 temporal and spatial-join remediation (attempt 22 not executed)

- Added a schema-aware temporal literal boundary. Validated GML date-time operands targeting a
  datastore date use the UTC calendar date, date operands targeting date-time use UTC midnight,
  and ordinary string/CQL comparisons retain their existing strict type rules.
- Canonicalized implicit WFS join identities after namespace validation. Namespace-equivalent
  QName prefixes now resolve to one published feature type before duplicate alias allocation, and
  the CITE `surfaceProperty`/`curveProperty` self-join uses `_join0` and `_join1` safely.
- Added filter evaluation/lowering regressions for UTC and offset instants and periods, a WFS
  request regression using three namespace-equivalent prefixes, and a PostGIS SQL regression for
  two aliases of one `PrimitiveGeoFeature` relation.
- Formatting, workspace all-target/all-feature Clippy with warnings denied, workspace all-feature
  tests, standalone workspace doc tests, `git diff --check`, WFS applicability/profile static
  checks, ETS patch checks, PostGIS initializer check and preflight diagnostic redaction checks
  pass. The profile check's attempt 18 FAIL is the expected preserved historical observation.
- ADR 0536 records the semantics and evidence boundary. Attempt 22 path, output and Docker resource
  count remain zero; no candidate, fixture or official suite was created or run. GitHub workflows,
  signing and revision 4 were not executed.

## 2026-08-30 — WFS 2.0.2 attempt 22 authenticated admission failure

- Reverified zero-state admission and the existing digest-bound ETS 1.43 v3 artifact without
  rebuilding it. Fixed a 187-file bounded native source snapshot and built the source-bound
  optimized candidate exactly once; source/binary binding and source immutability passed.
- Prepared a fresh attempt-local data directory, empty durable history, cache/state directories and
  runner source, then started the new Compose project and PostGIS volume exactly once. Internal
  PostgreSQL readiness passed; shared PostGIS and the shared data directory were not used.
- Invoked authenticated preflight exactly once. The candidate exited before readiness with the
  redacted stable error `feature-lock backend bootstrap failed`, so the official WFS 2.0 suite was
  not started and no attempt 22 cardinality is claimed.
- Read-only diagnosis found the requested PostGIS host binding in Docker `HostConfig`, but the
  running container exposed no corresponding runtime port binding and the loopback TCP probe
  failed. The attempt-local lock schema and tables existed inside PostgreSQL, localizing the failure
  to Docker host-port publication rather than the remediated temporal or spatial-join behavior.
- Candidate, fixture, container, volume, runner harness and redacted logs remain preserved. The
  structured failure evidence is at
  `.runtime/wfs20-cite-attempt-22/candidate/evidence/official-attempt22-admission-failure.json`;
  ADR 0537 records the fail-closed boundary.
- No automatic retry, official suite, GitHub workflow, signing action or revision 4 test occurred.

## 2026-08-30 — WFS 2.0 attempt host-port publication remediation

- Confirmed the attempt 22 failure boundary: Compose retained a requested PostGIS binding in
  container configuration while the running container had no runtime binding. Internal database
  objects were healthy, but the host TCP endpoint was unreachable.
- Added a tracked, fail-closed attempt-local PostGIS launcher. It reserves bindable ports from
  `20000-39999`, publishes all three CITE services only on `127.0.0.1`, rejects existing attempt
  resources and records fresh-project/fresh-volume metadata without exposing credentials.
- Fixture admission now requires all three independent signals: an exact Docker runtime port
  binding, a successful host TCP connection and internal PostgreSQL readiness. Compose success
  alone can no longer advance to authenticated preflight.
- Launcher parsing, mutation-free self-test, missing-binding rejection, explicit-loopback Compose
  contract, existing full-applicability self-test and `git diff --check` pass. A separate
  volume-free Docker/PostGIS probe also passed runtime publication and host TCP checks and was
  removed automatically.
- ADR 0538 records the boundary. Attempt 23 path remains absent; no candidate, fixture, official
  suite, GitHub workflow, signing action or revision 4 test was created or executed.

## 2026-08-30 — WFS 2.0.2 attempt 23 runner admission failure

- Verified zero-state admission and reused the digest-bound ETS 1.43 v3 artifact without rebuilding
  it. Fixed a 187-file bounded source snapshot and built the source-bound optimized candidate
  exactly once; source/binary binding and source immutability passed.
- Started the new attempt-local fixture exactly once. Explicit loopback Docker runtime publication,
  host TCP, internal PostgreSQL readiness, fresh project/volume and non-shared data bindings all
  passed.
- Authenticated preflight ran exactly once and passed forwarding, WFS 2.0.2 readiness, zero-state
  lock migration and durable lock/history/PostGIS binding.
- Invoked the official runner exactly once. It rejected the launcher's runtime metadata schema
  version 2 before TEAM Engine startup because the runner still admitted only version 1. The
  official output directory was not created, ETS execution count is zero and no official attempt
  23 cardinality is claimed.
- Updated the runner contract to accept version 2 only when loopback host identity, Docker runtime
  publication, host TCP and database readiness are all proven. Runner self-test, publication
  contract regression and `git diff --check` pass.
- Candidate, fixture, container, volume, runner harness and redacted logs remain preserved.
  Structured evidence is at
  `.runtime/wfs20-cite-attempt-23/candidate/evidence/official-attempt23-runner-admission-failure.json`;
  ADR 0539 records the boundary.
- No automatic retry, GitHub workflow, signing action or revision 4 test occurred.

## 2026-08-31 — WFS 2.0.2 official attempt 24 failed and preserved

- Confirmed a clean attempt 24 boundary, verified the digest-bound ETS 1.43 v3 artifact without
  rebuilding it and passed the corrected runner metadata-v2 self-test. Fixed a 187-file bounded
  Rust source snapshot and built the optimized candidate exactly once; source/binary binding and
  source immutability passed.
- Started the fresh attempt-local fixture exactly once. Docker runtime publication, host TCP,
  PostgreSQL readiness, authenticated forwarding, WFS 2.0.2 readiness, lock migration and durable
  lock/history/PostGIS binding all passed.
- Ran the official WFS 2.0 suite exactly once: 183 total / 181 passed / 2 failed / 0 skipped. EARL
  records the same cardinality, so no result is inherited or inferred.
- `GetFeatureWithLockTests#lockSomeFeatures` returned HTTP 400 for the
  `AggregateGeoFeature.f010` ResourceId lock query. `SpatialJoinTests#joinWithIntersects` returned
  HTTP 400 for the duplicate `PrimitiveGeoFeature` surface/curve spatial join. Both are required
  executed tests; applicability and acceptance policy remain unchanged.
- Source, Cargo.lock, binary, execution-tool, harness, execution-manifest, EARL, CTL and sanitized
  log bindings pass. Structured evidence is at
  `.runtime/wfs20-cite-attempt-24/candidate/evidence/official-attempt24-observation.json`; ADR 0540
  records the failed observation.
- No automatic retry occurred. Candidate, fixture, container, volume, logs and official output
  remain preserved. GitHub workflows, signing and revision 4 were not executed.

## 2026-08-31 — attempt 24 two-HTTP-400 remediation (attempt 25 not executed)

- Read-only diagnosis of the preserved attempt 24 fixture confirmed that the ETS sampler's
  `AggregateGeoFeature.f010` identity had been retired and was absent from the current relation.
  The server incorrectly converted a bounded zero-match `GetFeatureWithLock` selection into HTTP
  400 instead of returning a valid empty locked collection.
- Implemented owner-bound zero-feature lock tokens in the in-memory and PostGIS backends. Empty
  lock responses now contain `numberMatched="0"`, `numberReturned="0"` and a releasable expiring
  token without weakening owner, duration, uniqueness or capacity validation.
- Reproduced the official `PrimitiveGeoFeature` spatial self-join against the preserved PostGIS
  fixture. The HTTP 400 was caused by exact equality between the native schema and the catalog's
  intentionally projected public schema. Join preflight now binds canonical identity, CRS,
  geometry identity and every public attribute name/type while permitting native-only attributes
  and declared nullability projection.
- Focused Rust regressions, the PostGIS temporary-table lock lifecycle, and the exact official
  spatial self-join integration pass. `cargo fmt --all --check`, all-target/all-feature workspace
  Clippy with warnings denied, and workspace all-feature tests including doc tests pass.
- WFS 2.0.2 runner/profile static verification and the Attempt 25 mutation-free launcher self-test
  pass; the launcher reported `runner_executed=false`. ADR 0541 records the decision and evidence.
- Attempt 25 candidate, fixture and official suite were not created or executed. Attempt 24
  resources and evidence remain preserved. GitHub workflows, signing and revision 4 were not
  executed.

## 2026-08-31 — WFS 2.0.2 attempt 25 stopped before candidate build

- Confirmed the zero-state Attempt 25 boundary: no attempt directory, running process, Docker
  container or volume existed before preparation.
- Created the attempt-local directory and bounded 187-file native source snapshot. Pristine WFS
  data preparation then failed because the orchestration command passed a wildcard to PowerShell
  `Copy-Item -LiteralPath`, which intentionally does not expand wildcards.
- The failure occurred before the optimized-build marker. Candidate build, fixture startup,
  authenticated preflight and official WFS suite invocation counts are all 0.
- Preserved the partial Attempt 25 directory without repair or automatic retry. It contains no
  copied data, candidate binary, harness injection state, Compose marker, container, volume or
  official result. ADR 0542 records this evidence boundary.
- GitHub workflows, signing and revision 4 were not executed. A corrected fresh attempt requires a
  new explicit exactly-once authorization.

## 2026-08-31 — WFS 2.0 zero-state data copy regression closed

- Added a fail-closed WFS data-directory initializer that enumerates concrete source children and
  copies each concrete path with `Copy-Item -LiteralPath`; it does not combine wildcards with
  literal-path semantics.
- The destination must be empty, non-linked and confined to the repository runtime root. Linked
  source entries are rejected and source/destination file cardinality plus canonical SHA-256 tree
  binding must match.
- Added a live isolated self-test covering a nested tree, a literal bracketed filename, digest
  equality and repeated-copy rejection. ADR 0543 records the corrected boundary.
- Attempt 25 remains preserved. Attempt 26 candidate, fixture, preflight and official suite were not
  created or executed. GitHub workflows, signing and revision 4 were not executed.

## 2026-08-31 — WFS 2.0.2 official attempt 26 failed and preserved

- Confirmed a clean Attempt 26 boundary and passed the corrected pristine data-copy regression.
  Created the bounded 187-file source snapshot, injected the already-built digest-bound ETS 1.43 v3
  artifact and built the locked offline optimized candidate exactly once.
- Started the fresh fixture exactly once. Docker runtime binding, host TCP, PostgreSQL readiness,
  authenticated forwarding, WFS 2.0.2 readiness, lock migration and durable history/PostGIS binding
  all passed.
- Ran the official WFS 2.0 suite exactly once: 183 total / 182 passed / 1 failed / 0 skipped. The
  execution manifest, EARL and CTL cardinalities agree.
- The sole failure is
  `VersioningTests#updatedVersionHasSupersededPredecessor`. Its update targeted
  `PrimitiveGeoFeature.f003`; the response reported zero updated records but exposed version 1,
  while durable history held only a retired version 1 record and therefore no `previousRid`.
- Source and binary remained unchanged. Structured evidence is at
  `.runtime/wfs20-cite-attempt-26/candidate/evidence/official-attempt26-observation.json`; ADR 0544
  records the failed observation.
- No automatic retry occurred. Candidate, fixture, container, volume and sanitized logs remain
  preserved. GitHub workflows, signing and revision 4 were not executed.

## 2026-08-31 — retired feature update/version lifecycle remediated

- Reproduced the sole Attempt 26 failure with an HTTP regression: deleting a feature followed by an
  explicit root-`ResourceId` update previously returned `totalUpdated=0`, version 1 and no
  `previousRid`.
- Explicit updates now reactivate a matching retired snapshot inside the datastore transaction,
  require exactly one restored identity, transition the retired predecessor to `Superseded` and
  append the updated feature as the next `Valid` version with `previousRid`.
- The recovery boundary is fail closed: only a single explicit `ResourceId` may use retired
  history, and ordinary live updates must mutate exactly the pre-versioning snapshot cardinality.
- Added HTTP lifecycle and durable reopen regressions. The focused server regression, all 103 WFS
  tests, formatting and diff checks pass. Workspace all-feature tests, documentation tests and
  warnings-denied Clippy also pass for the implementation.
- ADR 0545 records the lifecycle and persistence contract. Attempt 27 candidate, fixture and
  official suite were not created, built or executed. Attempt 26 evidence remains preserved;
  GitHub workflows, signing and revision 4 were not executed.

## 2026-08-31 — WFS 2.0.2 official attempt 27 failed and preserved

- Confirmed a zero-state Attempt 27 boundary, fixed a bounded 187-file source snapshot, copied the
  pristine WFS data directory with canonical tree verification, applied the full-applicability
  profile and injected the already-built digest-bound ETS 1.43 v3 artifact.
- Built the locked offline optimized candidate exactly once. Started one fresh PostGIS fixture;
  Docker runtime binding, host TCP, PostgreSQL readiness, authenticated forwarding, WFS 2.0.2
  readiness, lock migration and durable lock/history/PostGIS binding all passed.
- Ran the official WFS 2.0 suite exactly once: 183 total / 180 passed / 3 failed / 0 skipped. EARL,
  CTL and the execution manifest agree, and no failure was inherited.
- The failures were `VersioningTests#deletedFeatureIsRetired` (`totalDeleted=0` for an already
  retired `PrimitiveGeoFeature.f015`), `VersioningTests#replacementVersionHasNoSuccessor` (HTTP
  400 replacing that retired root), and `LockFeatureTests#lockFeatureAndAttemptDelete` (empty
  stored-query lock result after `AggregateGeoFeature.f005` ended Retired).
- Source, binary and harness bindings pass after execution. Structured evidence is at
  `.runtime/wfs20-cite-attempt-27/candidate/evidence/official-attempt27-observation.json`; ADR 0546
  records the failed observation.
- No automatic retry occurred. Attempt directory, candidate, container, volume, fixture and
  sanitized logs remain preserved. GitHub workflows, signing and revision 4 were not executed.

## 2026-08-31 — retired fixture reuse lifecycle remediated

- Traced all three Attempt 27 failures to one cleanup boundary: the official ETS restores deleted
  fixtures of multiple published types in a single `wfs:Insert`, while the parser previously
  rejected mixed feature types and left later Delete, Replace and stored-query Lock fixtures
  retired.
- Mixed-type Insert now canonicalizes and groups features by published type while retaining one
  atomic datastore transaction. Expanded groups count against the bounded operation limit.
- Insert version results are now bound to the exact type and IDs returned for each group, preventing
  cross-type version-result contamination.
- Explicit single-root Replace can reactivate a durable Retired snapshot transactionally and emits
  the predecessor relationship. Stored-query Lock remains live-datastore-only and succeeds only
  after the cleanup Insert restores the fixture.
- Added parser, type/ID version isolation and complete HTTP Delete → Replace → Delete → cleanup
  Insert → stored-query Lock lifecycle regressions. All 105 WFS tests pass, and workspace
  formatting, warnings-denied all-feature Clippy, all-feature tests and documentation tests pass.
- ADR 0547 records the contract. Attempt 28 candidate, fixture and official suite were not created,
  built or executed. Attempt 27 evidence remains preserved; GitHub workflows, signing and revision
  4 were not executed.

## 2026-08-31 — WFS 2.0.2 Attempt 28 stopped at optimized-build admission

- Confirmed a zero-state Attempt 28 boundary with no directory, process, Docker container or
  volume. Fixed a bounded 187-file source snapshot, copied the pristine 64-file WFS data directory,
  applied the full-applicability profile and injected the digest-bound ETS 1.43 v3 artifact once.
- Invoked the locked offline optimized build exactly once. The Windows execution host exhausted
  virtual memory while Rust mapped compiler inputs (`os error 1455`), so no candidate binary was
  produced. This is classified as a fixture/execution-environment admission failure; it is not an
  observed TasteGeo product defect.
- Preserved the source snapshot, harness state and build diagnostics. The source binding is
  unchanged. Invocation counts are build 1, fixture 0, authenticated preflight 0 and official WFS
  suite 0; no container or volume was created.
- ADR 0548 and the structured admission-failure evidence record the boundary. Attempt 27 remains
  the latest completed official WFS observation. No automatic retry occurred, and GitHub
  workflows, signing and revision 4 were not executed.

## 2026-08-31 — core functional audit and yanked dependency remediation

- Reclassified feature readiness independently from release evidence. The canonical inventory
  still retains release HOLD states but now records local functional verification separately for
  WMS, WFS, WMTS, WCS, REST, datastore and vector/raster stores.
- The feature inventory gate passes 17 feature groups, 28 workspace crates and all 17 differential
  compatibility references. All ten automated OGC cases pass; the four external CITE rows remain
  release evidence rather than local product failures.
- The security audit reproduced one real supply-chain defect: `SUPPLY-001` rejected yanked
  transitive `chacha20` 0.10.1 through the PostGIS dependency closure. Updated only the lock-file
  patch release to non-yanked 0.10.2 without weakening `cargo-deny` policy or adding an exception.
- `cargo deny check` passes after the correction. The complete security matrix passes 91 automated
  cases; `FUZZ-002`, `DIST-001` and `FFI-001` remain hosted/external release observations.
- Workspace formatting, all-target/all-feature Clippy with warnings denied, all-feature tests,
  documentation tests and diff checks pass. The audit found no remaining known blocker/high local
  product defect, while WFS Attempt 28 official execution and environment-owned integration
  fixtures remain explicitly unverified rather than reported complete.

## 2026-08-31 — WFS 2.0.2 Attempt 29 stopped at fixture admission

- Confirmed a zero-state Attempt 29 boundary, copied the pristine WFS data directory, applied the
  full-applicability profile and injected the existing digest-bound ETS 1.43 v3 harness once.
- Fixed a bounded 187-file source snapshot and invoked the locked offline optimized build exactly
  once with `CARGO_BUILD_JOBS=1`. The build passed, produced a source-bound candidate and left the
  snapshot unchanged.
- Invoked the fresh fixture launcher exactly once. Its fail-closed directory validation stopped
  before Docker resource creation because the manually prepared runtime omitted the required
  attempt-local `official-wfs20/history` directory. A root-level history file existed, but it does
  not satisfy the launcher's separate history-directory contract.
- Preserved the candidate and evidence. Invocation counts are build 1, fixture start 1,
  authenticated preflight 0 and official WFS suite 0; Docker container and volume counts are 0.
- ADR 0549 records this orchestration preparation failure. No automatic retry, GitHub workflow,
  signing, deployment or revision 4 execution occurred.

## 2026-08-31 — WFS 2.0 attempt runtime initialization made fail closed

- Added a single zero-state runtime initializer that rejects an existing attempt and creates the
  candidate, fixture and official runtime boundaries together.
- The initializer creates all six required runtime directories and places the empty durable
  history only at `official-wfs20/history/feature-history.json`. It records a preparation state
  bound to the attempt number and reports that no fixture has started.
- The PostGIS launcher now validates the preparation state, exact required directory set and empty
  history before allocating ports, generating attempt credentials or creating Docker resources.
- New initializer, host-port publication and pristine data-copy regressions all pass. They create
  no durable attempt or Docker resources. ADR 0550 records the contract.
- Attempt 30 candidate, fixture, authenticated preflight and official suite were not created or
  executed. GitHub workflows, signing, deployment and revision 4 were not executed.

## 2026-08-31 — WFS 2.0.2 Attempt 30 stopped at final database readiness

- Initialized a complete zero-state runtime, copied the pristine data directory, applied the full
  applicability profile and injected ETS 1.43 v3 once.
- Built the optimized candidate exactly once with `CARGO_BUILD_JOBS=1`; source/binary binding
  passed and the bounded source remained unchanged.
- Started one fresh PostGIS fixture. Published-port and host-TCP checks passed, but the launcher
  admitted the image entrypoint's temporary initialization server as ready.
- The one authenticated preflight reached PostgreSQL during the entrypoint's expected controlled
  shutdown and failed before candidate readiness. The container completed its final startup and is
  healthy afterward, confirming a fixture final-readiness race rather than a product failure.
- Preserved the candidate, fixture, container, volume and sanitized logs. Invocation counts are
  build 1, fixture 1, authenticated preflight 1 and official suite 0. ADR 0551 records the failure.
- No automatic retry, GitHub workflow, signing, deployment or revision 4 execution occurred.

## 2026-08-31 — PostGIS final-generation readiness made fail closed

- The attempt launcher now distinguishes the image entrypoint's temporary initialization server
  from the final PostgreSQL generation. It requires the exact initialization-complete marker and
  three consecutive successful readiness plus query probes against `cite_wfs20`.
- Runtime metadata schema 3 binds initialization completion, final database readiness and the
  consecutive probe count. The official runner rejects schema 3 metadata when any field is absent,
  false or below three probes.
- Added positive initialization-marker and negative temporary-readiness tests, plus a runner
  regression that rejects two-probe metadata. Host-port, runner, runtime-initializer and diff
  checks pass.
- Attempt 30 was not retried. Attempt 31 was not created or executed. GitHub workflows, signing,
  deployment and revision 4 were not executed.

## 2026-08-31 — WFS 2.0.2 Attempt 31 passed 183/183

- Confirmed a zero-state Attempt 31 boundary and used the fail-closed runtime initializer. Copied
  pristine data, applied full applicability and injected the digest-bound ETS 1.43 v3 harness once.
- Built the bounded 187-file optimized candidate exactly once with `CARGO_BUILD_JOBS=1`; source and
  binary binding passed and remained unchanged.
- Started one fresh PostGIS fixture. Loopback publication, host TCP, entrypoint initialization
  completion and three consecutive final-generation readiness probes passed.
- One authenticated preflight passed forwarding, WFS 2.0.2 readiness, lock migration and durable
  lock/history/PostGIS binding.
- Ran the official WFS 2.0 suite exactly once: 183 total / 183 passed / 0 failed / 0 skipped. The
  execution manifest, EARL and CTL evidence agree, and candidate/source/harness binding passes.
- ADR 0552 records the accepted local functional result. The observation remains
  `release_eligible=false`; no GitHub workflow, signing, deployment or revision 4 execution occurred.
- ADR 0549 records the dependency correction. GitHub workflows, signing, deployment and revision 4
  were not executed.

## 2026-08-31 — WMTS exception media parity closed

- Reproduced DIFF-014 against the live reference GeoServer: status and exception body semantics
  matched, but TasteGeo returned `application/xml` instead of the reference `text/xml`.
- Added an HTTP regression for an out-of-range tile matrix and changed both early parse and
  operation-level WMTS exception responses to the GeoServer/GWC-compatible media type.
- The regression failed before the implementation change and both focused server tests pass after
  it. A current-source local candidate now passes DIFF-014 with exact status, media and body
  semantics (`CAPTURE_COUNT=1`).
- `cargo fmt --check`, workspace/all-target/all-feature Clippy with warnings denied, workspace
  all-feature tests and workspace doc tests pass after the correction.
- ADR 0553 records the compatibility contract. No official WMTS CITE suite, GitHub workflow,
  signing, deployment or revision 4 was executed.

## 2026-08-31 — External core fixture integration audit

- Confirmed that `GEOSERVER_DATA_DIR`, PostGIS and reference bindings are present without exposing
  their values. `GEOPACKAGE_FIXTURE` was not explicitly configured, but exactly one GeoPackage was
  admitted from the configured data_dir without exposing its path.
- Existing data-dir catalog import, read-only analysis, isolated migration and rollback all pass.
- All six ignored PostGIS integration tests pass, covering discovery, streaming, Unicode
  functions, generated-id rollback, transactional rollback, deadlock classification and statement
  cancellation.
- Named-relation PostGIS assembly, composite data-dir capabilities and legacy WFS geometry pass.
- The general data_dir lacks the CITE-only `sf:AggregateGeoFeature` publication, so its WMTS test
  was correctly classified as a fixture admission mismatch. The same test passes against the
  preserved Attempt 31 isolated data_dir and PostGIS binding.
- The admitted GeoPackage passes container header, integrity, core tables, required SRS, contents,
  extension metadata, attribute/tile/CRS/RTree/schema checks and a bounded read-only feature query.
- ADR 0554 records this classification. No new blocker/high product defect was found; GitHub
  workflows, signing, deployment and revision 4 were not executed.

## 2026-08-31 — Core-required functional profile completed

- The existing GeoPackage discovered under the configured data_dir passes the full read-only
  external integration, closing the final fixture observation gap without exposing its path.
- The first aggregate differential invocation stopped at DIFF-001 due to a transient orchestration
  failure. DIFF-001 then passed standalone with all 13 requests exact. Without repeating it,
  DIFF-002 through DIFF-017 passed in sequence: 17/17 cases, 76/76 requests, pending 0.
- The automated security matrix passes 91/91. `FUZZ-002`, `DIST-001` and `FFI-001` remain explicit
  hosted/external release gates rather than product failures.
- Combined with Attempt 31 WFS 183/183, full workspace Rust verification, core OGC tests and live
  storage/data-dir integrations, the core-required functional profile now has zero known
  blocker/high product defects and zero unresolved functional observations.
- ADR 0555 and `docs/core-functional-verification.json` record the completion boundary. Full REST
  GeoServer vocabulary and community/extension modules remain outside the first core profile.
- This is not release acceptance: signing, GitHub release workflows, deployment, production
  runtime/distributed/rollout evidence, independent FFI audit and revision 4 remain deferred and
  were not executed.
- `FINAL_FUNCTIONAL_COMPLETION_REPORT.md` consolidates the final functional verdict, verification
  results, product-defect corrections, fixture/environment classifications and deferred release
  gates. It explicitly records that the current worktree is not yet a frozen release revision.

## 2026-08-31 — WMTS 1.0 Attempt 32 stopped at Docker network admission

- Confirmed a fresh Attempt 32 boundary with no directory, matching container, volume or official
  output. Stopped five preserved old TasteGeo PostGIS containers without deleting their volumes or
  evidence to reduce build memory pressure; unrelated containers and user applications were not
  changed.
- Fixed one bounded 187-file source snapshot matching the current verified build inputs, prepared
  eight pinned OGC/TEAM Engine source repositories and built the locked offline optimized candidate
  exactly once with `CARGO_BUILD_JOBS=1`. Source/binary/harness binding passes.
- Invoked the new zero-state fixture start exactly once. Docker created one volume but rejected its
  network because all predefined address pools were already subnetted. No container was created,
  readiness and authenticated preflight were not reached, and the official WMTS suite was not run.
- Preserved the candidate, volume, fixture inputs and sanitized logs. Build count is 1,
  fixture-start count 1, authenticated-preflight count 0 and official-suite count 0. No automatic
  retry occurred.
- ADR 0556 records this execution-environment failure. The latest official WMTS observation remains
  Attempt 9 at 62 total / 58 pass / 0 fail / 4 skip; a fresh Attempt 33 requires Docker network-pool
  remediation and separate exactly-once approval.
- GitHub workflows, signing, deployment and revision 4 were not executed.

## 2026-08-31 — WMTS 1.0 Attempt 33 stopped when the Docker engine disappeared

- Removed only the 29 verified dangling local bridge networks after separate approval. Attempt 32
  evidence and its volume remained preserved, and Attempt 33 did not exist before admission.
- Fixed a new 187-file current-source snapshot, copied the validated 65-file WMTS fixture, prepared
  eight pinned OGC/TEAM Engine repositories and built the locked offline optimized candidate
  exactly once with `CARGO_BUILD_JOBS=1`. Source/binary/harness binding passes.
- Invoked the Attempt 33 zero-state fixture exactly once. Docker Desktop's Linux-engine named pipe
  disappeared during Compose startup, so the fixture never reached readiness. Authenticated
  preflight and the official WMTS suite were not invoked.
- Docker was restarted by the operator. Read-only inspection then confirmed zero Attempt 33
  containers, volumes and networks. The bounded source, candidate, runner manifest, fixture inputs
  and non-secret logs remain preserved; no automatic retry occurred.
- ADR 0557 records this execution-environment failure. The latest completed official WMTS result
  remains Attempt 9 at 62 total / 58 pass / 0 fail / 4 skip. A new zero-state attempt requires a
  separate exactly-once approval.
- GitHub workflows, signing, deployment and revision 4 were not executed.

## 2026-08-31 — WMTS 1.0 Attempt 34 stopped at authenticated-preflight input binding

- Docker Desktop passed six consecutive stability probes, and Attempt 34 began with no runtime,
  container, volume, network or independent process.
- Fixed a new 187-file source snapshot and 65-file WMTS fixture, prepared eight pinned runner
  repositories and built the locked offline optimized candidate exactly once with
  `CARGO_BUILD_JOBS=1`. Source/binary/harness binding passes.
- Started the zero-state PostGIS fixture exactly once. Runtime port publication, host TCP and
  final-generation readiness passed with one isolated container, volume and network.
- Invoked authenticated preflight exactly once. It failed before candidate startup because the
  generated runtime metadata omitted the non-secret database name required by the caller. The
  official WMTS suite was not invoked and no automatic retry occurred.
- Runtime metadata now publishes `database_name = cite_wfs20`, and its static regression passes.
  Attempt 34 and all isolated resources remain preserved and must not be reused.
- ADR 0558 records this orchestration failure. The latest completed official WMTS result remains
  Attempt 9 at 62 total / 58 pass / 0 fail / 4 skip. A new zero-state attempt requires separate
  exactly-once approval.
- GitHub workflows, signing, deployment and revision 4 were not executed.

## 2026-08-31 — WMTS 1.0 Attempt 35 stopped at runner archive admission

- The corrected database metadata contract and six consecutive Docker probes passed. Attempt 35
  began with no runtime, container, volume, network or independent process.
- Fixed a new 187-file Rust snapshot, 65-file WMTS fixture, eight pinned runner repositories and
  four local harness files. The locked offline optimized candidate was built exactly once with
  `CARGO_BUILD_JOBS=1`; source/binary/harness binding passes.
- Started the isolated PostGIS fixture exactly once. Runtime publication, host TCP and
  final-generation readiness passed. Authenticated preflight ran exactly once and passed forwarding,
  lock migration, history/PostGIS binding and WMTS sample dimension readiness.
- Invoked the official console runner exactly once. Archive admission failed before TEAM Engine
  started because the newly pinned source checkout did not contain the five built runner ZIPs.
  Therefore TEAM Engine suite count and official result count are both zero; no retry occurred.
- Added a source-identity- and SHA-256-bound five-artifact policy, fail-closed materializer and
  static regression. Attempt 35's container, volume, network and evidence remain preserved.
- ADR 0559 records the harness admission failure. Attempt 9 remains the latest completed official
  result at 62 total / 58 pass / 0 fail / 4 skip. A new zero-state attempt requires separate
  exactly-once approval and must materialize the verified archives before runner invocation.
- GitHub workflows, signing, deployment and revision 4 were not executed.

## 2026-08-31 — PostGIS cancellation recovery isolated from subsequent reads

- Reproduced the preserved Attempt 27 live PostGIS failure boundary: a cancelled feature stream
  could be followed by a successful equality query and then a stable `Backend` failure on bbox.
  The same bbox SQL succeeded independently, excluding the planner and spatial predicate.
- Root cause is PostgreSQL's backend-scoped, inherently racy `CancelRequest`. A late request can
  target a later query when ordinary reads reuse one backend; draining the cancelled stream alone
  does not make shared-backend reuse safe.
- Ordinary PostGIS reads and joins now use policy-bound per-request connections, while cancelled or
  feature-limited feature/join streams drain to terminal state before exposing their stable error.
  Pending-query cancellation and early stream drop use the same termination boundary.
- Strengthened the live regression to require four consecutive cancel/recovery cycles followed by
  equality, bbox and spatial queries. All six `store-postgis` integration tests, the `lock-postgis`
  integration test, and three server PostGIS/WFS integration tests pass against the preserved
  Attempt 27 fixture.
- Workspace formatting, all-target/all-feature Clippy with warnings denied, all-feature tests,
  documentation tests and diff checks pass. The feature inventory gate passes 17 groups and 28
  crates, all ten automated OGC cases pass, and all 91 automated security cases pass.
- WFS 2.0-specific data-dir import passes against Attempt 27. The general composite bootstrap test
  was first rejected by that WFS-only fixture because it does not contain the required demo raster
  layers, then passed against the configured authoritative read-only GeoServer data directory. This
  is classified as fixture applicability, not a TasteGeo defect.
- ADR 0550 records the contract. Attempt 28 was not retried; no new candidate, fixture or official
  suite was created. GitHub workflows, signing, deployment and revision 4 were not executed.

## 2026-08-31 — Attempt 29 read-only pre-admission snapshot

- Confirmed that Attempt 29 remains zero-state: no attempt directory, process, Docker container or
  volume exists. The earlier process count was the inspection command matching its own search text;
  an exclusion check found no independent Attempt 29 process.
- The host currently reports approximately 10.8 GiB available physical memory, a 44.5 GiB allocated
  pagefile and approximately 15 GiB of commit headroom. This is materially different from Attempt
  28's `os error 1455` failure boundary but is not proof that a concurrent optimized build will fit.
- Attempt 28 compiled several optimized crates concurrently when virtual-memory allocation failed.
  A future approved build must set `CARGO_BUILD_JOBS=1` before invocation and record that setting in
  its non-secret build evidence; the official run remains forbidden without a new exactly-once
  approval.
- No candidate, fixture, suite, GitHub workflow, signing, deployment or revision 4 action was
  started by this read-only admission check.

## 2026-08-31 — WMTS 1.0 Attempt 36 official failure preserved and remediated locally

- Verified the pinned WMTS 1.0 and TEAM Engine source identities, then invoked the fail-closed
  materializer exactly once. All five archives passed count, SHA-256 and manifest validation.
- Built the locked offline optimized candidate exactly once with `CARGO_BUILD_JOBS=1`, started one
  zero-state fixture, and passed runtime binding, PostgreSQL readiness and authenticated preflight.
  Source, dependency lock, binary, harness and archive-manifest digests are bound in attempt-local
  evidence.
- Invoked the official TEAM Engine suite exactly once. It reported 62 total / 53 pass / 1 direct
  fail / 4 inherited fail / 4 skip. No automatic retry occurred. Attempt 36's container, volume,
  network, logs and results remain preserved.
- The direct failure is unsupported `AcceptFormats` returning `text/xml` rather than required
  `application/xml`. The four skips resolve to update sequence `0`, a single-dimension fixture and
  missing limits applicability on the dimensioned feature layer.
- Locally remediated all four boundaries: contextual exception media, initial update sequence `1`,
  two-dimension TIME/ELEVATION fixture, dimensioned-feature Web Mercator limits and fail-closed
  preflight assertions. Targeted Rust tests and PowerShell syntax validation pass.
- ADR 0560 and the attempt-local structured result record the evidence. Official 62/62 remains HOLD
  until a separately approved zero-state Attempt 37. GitHub workflows, signing, deployment and
  revision 4 were not executed.

## 2026-09-01 — WMTS Attempt 37 preflight path failure preserved and normalized

- Built the bounded optimized candidate exactly once and started one zero-state Attempt 37 fixture.
  Source, dependency lock, binary, harness, five materialized runner archives and the 65-file
  attempt-local data directory were digest-bound and remained unchanged.
- Authenticated preflight was invoked exactly once but rejected the attempt parent directory before
  candidate startup because the complete runtime is nested at `official-wfs20`. The official TEAM
  Engine suite was not invoked, no automatic retry occurred, and the container, volume, network and
  18 evidence files remain preserved. Secret-pattern inspection reported zero hits.
- Added a fail-closed runtime resolver that normalizes either the prepared attempt root or the direct
  runtime path to the same complete runtime. Incomplete, linked and ambiguous layouts are rejected.
- Runtime normalization/rejection regressions, preflight diagnostic tests, runtime initializer
  self-test, runner archive policy, WMTS image/matrix/REST self-tests and PowerShell parsing pass.
  Server WMTS tests report 7 passed, 0 failed and 1 environment-dependent ignored test.
- ADR 0561 records the contract. The latest completed official result remains 62 total / 58 pass /
  0 fail / 4 applicability skip until a new zero-state attempt is separately approved. GitHub
  workflows, signing, deployment and revision 4 were not executed.

## 2026-09-01 — WMTS Attempt 38 dimension fixture admission failure preserved

- Created a new zero-state Attempt 38, materialized the five pinned runner archives, fixed a
  187-file Rust snapshot and 65-file data directory, built one optimized candidate with
  `CARGO_BUILD_JOBS=1`, and started one isolated fixture. Source, lock, binary, harness, runner and
  data digests were recorded.
- The corrected runtime resolver accepted the attempt root and selected `official-wfs20`, proving
  that Attempt 37's path failure is resolved. Candidate readiness then failed closed at OWS
  bootstrap because the copied WMTS dimension JSON omitted `schema_version` and used an unsupported
  nested object instead of the catalog's layer-to-dimension-array contract.
- Authenticated preflight ran once, the official TEAM Engine suite ran zero times, and no automatic
  retry occurred. Attempt 38's container, volume, network and evidence remain preserved; secret
  pattern inspection reported zero hits.
- Added a prepared-attempt-only materializer that derives the fixture from the validated repository
  example, binds it to `sf:PrimitiveGeoFeature`, requires TIME and ELEVATION with values/defaults,
  and writes create-new invocation and digest evidence. Its self-test and parser validation pass.
- ADR 0562 records the contract. Attempt 9 remains the latest completed official result at 62 total
  / 58 pass / 0 fail / 4 applicability skip. GitHub workflows, signing, deployment and revision 4
  were not executed.

## 2026-09-01 — WMTS CITE fixture supply chain made atomic

- Root cause is the separation of data-dir copy, optional WMTS metadata materialization, catalog
  import and optimized build. This allowed malformed or one-dimension metadata to survive until
  candidate startup and caused repeated late attempt failures.
- The data initializer now has an attempt-bound WMTS profile that invokes the validated TIME and
  ELEVATION materializer. A new Rust admission binary imports the completed data directory with the
  production catalog importer and requires the published `sf:PrimitiveGeoFeature` binding before
  writing a pass marker.
- The optimized build guard now rejects an attempt without both data admission and source binding.
  The official console runner rejects WMTS execution without data-admission, build and authenticated-
  preflight markers. All cargo execution is locked, offline and current-working-directory independent.
- A corrected local 65-file data-dir copy passes catalog import, published-layer binding and exact
  two-dimension admission. The preserved malformed Attempt 38 file is rejected by the same binary,
  proving that the former failure is caught before optimized compilation.
- Integration/static tests, console self-test, formatting, catalog Clippy with warnings denied and
  catalog tests pass (19 passed, 0 failed, 3 environment-dependent ignored). ADR 0563 records the
  contract. No official suite, GitHub workflow, signing, deployment or revision 4 was executed.

## 2026-09-01 — WMTS Attempt 39 atomic prebuild admission passed

- Confirmed zero Attempt 39 filesystem and Docker state, then initialized one attempt-local runtime.
- The atomic preparation pipeline copied the 65-file data directory, materialized the validated
  TIME/ELEVATION profile and passed the current Rust catalog importer for the published
  `sf:PrimitiveGeoFeature` layer on its first invocation.
- Workspace formatting, all-target/all-feature Clippy with warnings denied, workspace tests and
  documentation tests pass. No optimized candidate build, Docker fixture start or official suite
  execution occurred.
- Prepared eight pinned runner repositories, materialized and verified five archives exactly once,
  and fixed a bounded 188-file source snapshot. Source, lock, admitted data, materialization,
  runner-source, runner-artifact and ten-file harness digests are recorded in prebuild evidence.
- Attempt 39 is paused at the explicit exactly-once boundary. GitHub workflows, signing, deployment
  and revision 4 were not executed.

## 2026-09-01 — WMTS Attempt 39 official zero-skip qualification passed

- Used the verified prebuild binding and guarded build path to compile the optimized candidate
  exactly once with one cargo job. Started one isolated fixture and passed authenticated forwarding,
  PostGIS/lock/history binding, two-dimension readiness and `TileMatrixSetLimits` readiness.
- Invoked the pinned official WMTS 1.0 TEAM Engine suite exactly once. It reports 62 total / 62 pass
  / 0 fail / 0 inherited failure / 0 not tested / 0 skip. EARL reports 60 total / 60 pass / 0 fail /
  0 skip. No automatic retry occurred.
- Source, admitted 65-file data directory, optimized binary, ten-file harness, runner source manifest
  and five-artifact manifest remained unchanged. Persisted evidence has zero secret-pattern hits.
- ADR 0564 accepts this result as superseding the former 58-pass/4-skip official observation for the
  current source-bound candidate. GitHub workflows, signing, deployment and revision 4 were not
  executed.

## 2026-09-05 — Composite project root integrated into `tastegeo-server`

- Preserved the current Git/Rust root and imported the missing project instructions, scope,
  value-free environment template, license support, reference contracts, fixtures and root-level
  qualification utilities from the former composite workspace without overwriting newer files.
- Retained the former large plan, status and readiness documents under
  `docs/project-history/geoserver-rust-root/`; current root documents remain authoritative.
- Copied the reference GeoServer checkout and the two qualification evidence trees into ignored
  local-only paths. Read-only `robocopy /MIR /L` comparisons returned zero differences for all three
  trees. The original composite workspace remains untouched.
- Rebound only the local `RUST_PROJECT` and workspace-relative `GEOSERVER_SOURCE` paths to the new
  root. Required environment names and all three configured filesystem paths are present and
  accessible; no environment value, credential or connection string was emitted.
- Rebased imported PowerShell tools from the old `rust/` child topology to the repository root.
  Project-root integration, capture policy, environment-role policy, environment-import policy and
  13 contract checks pass; all imported PowerShell files parse successfully and `git diff --check`
  passes.
- Exact sensitive environment values occur in zero newly imported tracked files. Generic literal
  scans found only documented/test-fixture patterns and binary false positives; no secret value was
  disclosed. Release readiness is unchanged, and no GitHub workflow, signing, deployment or
  revision 4 operation was executed.

## 2026-09-08 — Revision 4 Linux preview endurance completed and independently recaptured

- Revalidated source revision `bcc16f250544236ac8d7a84e46e843674f7e8fad` against `origin/main`.
  The remote run records the same clean source identity and one unchanged optimized Candidate.
- Read-only inspection confirmed that Ubuntu x86_64 preview Attempt 2 is complete and no runner,
  Candidate listener or duplicate endurance process remains. The reference service was not changed.
- The one zero-state Revision 4 execution completed exactly 86,400/86,400 seconds with 306,396
  paired requests. WMS, WFS, WMTS and WCS each completed 76,599 pairs; reference and Candidate
  each served 306,396 requests with zero errors.
- Candidate process starts equal one, readiness remained true, and the host-memory requirement was
  preserved. Free memory was 13,736 MiB at start, 11,317 MiB at its minimum and 11,327 MiB at
  completion.
- Source, Candidate binary, bounded ImageN qualification, boot identity and final
  checkpoint/summary bindings pass. The remote fail-closed verifier reports PASS.
- Downloaded 19 allowlisted evidence files, including the exact Candidate bytes and bounded
  qualification binding, into a new ignored transfer directory. Its manifest, per-file SHA-256,
  ZIP sidecar and archive-stream reverification all pass. Configured secret-value and credentialed
  URI scans report zero matches, and bundle files are read-only.
- `docs/evidence/revision4-linux-preview-bcc16f2-attempt2.json`, ADR 0565, release readiness, the
  functional report and manual runbook now record the result. The earlier 17,880-second Windows
  checkpoint remains failed historical evidence and was not resumed or relabeled.
- JSON parsing, transfer-manifest SHA-256 verification, archive-stream reverification,
  `git diff --check` and the updated release-readiness rebaseline gate all pass. No Rust build or
  test was repeated because this work changed only documentation, structured evidence and its
  readiness-policy assertion.
- The functional/endurance gate is PASS for the Linux preview profile, but the observation remains
  `release_evidence=false`. No signing, GitHub workflow, production deployment, distributed test,
  external FFI audit, rollout promotion or additional Revision 4 execution was performed.

## 2026-09-08 — Manual Ubuntu hosted fuzz campaign passed without GitHub Actions

- Confirmed that the functional release revision
  `bcc16f250544236ac8d7a84e46e843674f7e8fad` and current HEAD differ only in documentation and
  evidence files; workspace and fuzz build inputs are unchanged.
- Prepared a new isolated Ubuntu x86_64 attempt, verified zero prior attempt/process state, installed
  the missing native compiler utilities, and pinned `nightly-2026-08-01` with `cargo-fuzz 0.13.2`.
- SHA-256 verified the source archive and runner before extraction, required the committed
  `fuzz/Cargo.lock`, prefetched the locked dependency graph once, and ran each of the three fuzz
  targets once with a 120-second duration and 2,048 MiB RSS bound.
- `geometry_parsers`, `geotiff_open`, and `service_parsers` all exited zero with positive coverage
  and execution counts. The campaign produced three summaries and zero crash artifacts; the fuzz
  lock and source archive remained unchanged.
- Downloaded the bounded evidence archive and independently verified its archive digest, all 11
  internal file digests, three-summary cardinality, exits, coverage and execution counts. Configured
  sensitive-value and credentialed-URI scans reported zero matches.
- `docs/evidence/hosted-fuzz-linux-preview-bcc16f2-attempt1.json` and ADR 0566 record the result.
  The state is `pass_unsigned` and `release_evidence=false`; the independent signature remains for
  the final signing stage. GitHub Actions, other workflows, deployment, signing and Revision 4 were
  not executed.

## 2026-09-08 — GitHub Actions disabled

- Removed all four files from `.github/workflows`: the CI/release workflow and the three independent
  signer workflows. Repository pushes, pull requests, schedules and manual dispatches therefore
  have no GitHub Actions execution path.
- Added `.github/README.md` and `tools/test-github-actions-disabled.ps1`; the guard requires the
  workflow YAML count to remain zero.
- Rebased active fuzz, container, binary provenance, hosted build trace, component writer and
  distributed evidence policy tests onto local or independently hosted execution. Removed the three
  obsolete tests whose only subject was a deleted signer workflow.
- Historical workflow evidence and ADRs remain unchanged as audit records. GitHub-dependent signer
  utilities are dormant and are not accepted as the future final signing path.
- Disabled the repository-level GitHub Actions permission through the GitHub API and verified the
  resulting `enabled=false` state before publication. No workflow, signing, deployment or Revision 4
  operation was executed. Application source and runtime behavior are unchanged.

## 2026-09-08 — Main-only branch consolidation and release binding

- Integrated every outstanding local and remote branch tip into `main` history at consolidation
  revision `c4a04da72347fed4a23107f5f5b2396888cdac27` without importing obsolete branch trees. Its tree
  digest exactly matches requested main revision `3660a139f07672b653c36688deca9742b1c330b0`.
- Deleted all other local and remote branch refs. Subsequent work uses `main`; preserved historical
  worktree files were not deleted.
- Verified that no application build input changed from functional source revision
  `bcc16f250544236ac8d7a84e46e843674f7e8fad` to requested main revision `3660a13`, so no application
  rebuild was required.
- Revalidated the preserved WFS Attempt 31 result at 183/183, WMTS Attempt 39 at 62/62, and Revision 4
  Attempt 2 at 86,400 seconds with zero errors by exact evidence digest. The machine-readable bridge
  is `docs/release-main-binding.json`; all three results retain their existing functional scope and
  `release_evidence=false` status.

## 2026-09-08 — Unsigned manual Windows/Linux release assembly passed

- Implemented fail-closed Windows and Linux native package writers/verifiers plus a combined unsigned
  assembly writer and independent re-extraction verifier. ADR 0569 and the native deployment runbook
  define the reuse and release-ineligibility boundaries.
- Built one clean, locked, all-feature optimized Windows x86_64 package from source revision
  `1fbb702832e5e458fd3aa8744ab0703ca2a4cec4`. The verifier passed 12 payload files and 385 Cargo
  packages. PE import inspection found no external `libunwind.dll` requirement for this build and
  bound an empty runtime dependency set.
- Reused the verified Revision 4 Linux x86_64 ELF from source revision
  `bcc16f250544236ac8d7a84e46e843674f7e8fad` without recompilation. Git verified no Cargo,
  crate, asset or packaging input change; its 11-file package verifier passed.
- Assembled Windows ZIP, Linux TAR, exact source TAR, two CycloneDX 1.6 SBOMs, license and third-party
  notices, unsigned provenance, platform manifests and `SHA256SUMS.txt` at assembly revision
  `56dc178fcb709f1677d602107431c6f3f256a2de`.
- Verified all 13 manifest payloads and 14 checksum records, re-extracted both native archives into a
  previously absent independent directory, and reran both platform verifiers successfully.
  Configured sensitive values were found in zero of 58 scanned text metadata/package files.
- The structured record is `docs/evidence/unsigned-native-release-56dc178-attempt1.json`. This is
  `pass_unsigned` and `release_evidence=false`; signing, production qualification, distributed
  runtime, independent FFI audit and final acceptance remain pending.

## 2026-09-09 — Public Windows/Linux package runtime qualification

- Downloaded public TasteGeo 0.1.0 Windows and Linux packages through the release URLs exposed by
  `https://tastegeo.com/download/`. Both byte counts and published archive SHA-256 values matched.
- The Windows Authenticode signature is valid. The extracted public executable passed readiness,
  WMS capabilities, isolated-CWD execution, process termination and configured-value non-disclosure.
  The same binary passed migration, backup, independent restore and rollback readiness with 542
  byte-bound items, RPO 0, 2,161 ms restore and 1,715 ms rollback.
- The Linux package verifier passed before transfer. On the Ubuntu x86_64 qualification host its
  binary had no unresolved linkage, passed initial readiness and WMS, exited zero on SIGTERM in 5 ms,
  restarted with readiness, recovered a durable REST workspace, preserved the exact state digest,
  passed a second WMS read and exited zero on the second SIGTERM in 5 ms. Residual process/listener
  counts are both zero and configured sensitive-value hits are zero.
- The first Linux fixture was intentionally fail-closed by a conflicting anonymous-plus-bearer test
  input. It was preserved and not retried. A corrected new zero-state Attempt 2 disabled anonymous
  reads and forwarded the generated reader identity; Attempt 2 passed.
- `docs/evidence/public-native-runtime-v0.1.0-20260909.json` binds both archive and binary digests to
  the runtime results. The diagnostic remains `release_evidence=false`.
- An administrator-elevated NSSM rehearsal then installed the same public executable as an isolated
  `LocalService` Windows Service. Attempt 1 was preserved after SCM denied access to the NSSM binary
  under the user profile. Attempt 2 reused the same NSSM bytes from a service-readable isolated path
  and passed initial readiness, one owned-process failure, replacement-process observation, readiness
  recovery in 7,651 ms, service stop in 266 ms, service removal, and zero residual process/listener.
  `docs/evidence/public-windows-service-v0.1.0-20260909.json` binds the public archive, executable,
  NSSM, configuration, runner, failure log, PASS summary and cleanup results. The configured NSSM
  console-stop path completed inside its 15-second bound, but the application exit code was not
  independently observed; the evidence therefore remains `release_evidence=false`.

## 2026-09-08 — Shared release-toolkit registration

- Added repository-local npm entry points for the shared GXSOFT Rust toolchain, cache and release
  orchestration tools. The external shared-tool path is explicit and contains no credential or
  environment value.
- Added `release.pipeline.json` and `release.readiness.json`. The readiness adapter validates the
  current version source and existing Windows/Linux package evidence in plan mode.
- The adapter deliberately blocks draft, publish, resume and force modes before mutation while
  final signing, production qualification and an approved manual publication path remain pending.
  It does not promote the retained unsigned assembly or Linux preview evidence.
- `npm run release:product:check` passes and reports `Publish ready: False` with all retained
  partial/HOLD boundaries. `npm run rust:toolchain:check` passed for the pinned Rust 1.88.0 MSVC
  toolchain, and `npm run clean:rust-cache -- --WhatIf` passed without deleting the existing cache.
- JSON parsing, schema-backed plan validation and PowerShell parsing passed. No Rust build, test,
  signing, GitHub operation, deployment, production qualification or Revision 4 execution was
  performed because this change affects only release-tool registration and readiness metadata.

## 2026-09-08 — Shared release-tool duplication audit

- Compared the repository's internal Rust and release scripts with the shared GXSOFT toolkit.
  No functionally equivalent internal cache cleaner, toolchain checker or release orchestrator was
  found, so no TasteGeo script was deleted.
- Retained `tools/initialize-rust-toolchain.ps1` because it mutates the caller's Rust environment and
  is sourced directly by `tools/test-phase0.ps1` and `tools/test-rust-workspace.ps1`; the shared
  toolchain command only verifies the selected toolchain.
- Retained native package, signature, evidence and deployment scripts because they are product
  adapters and policy gates rather than shared orchestration duplicates. No Rust build, test,
  signing, publication, deployment, production qualification or Revision 4 execution was performed.

## 2026-09-08 — Component-aware shared release model

- Migrated `release.pipeline.json` to the shared component-aware schema. The active `server`
  component is included in the current product release; the future `admin-web` service is explicitly
  planned and deferred.
- The shared orchestrator now validates and displays the same component lifecycle and release-policy
  contract used by TASTEMAIL and the executable-package products. The deferred administrator web
  service is not represented as implemented and does not promote current partial release evidence.
- This change only affects release orchestration metadata and documentation. No Rust build, test,
  signing, publication, deployment, production qualification or Revision 4 execution was performed.

## 2026-09-08 — Deployment package component registration

- Added the active `application` executable-package component to the shared release pipeline. The
  product model now distinguishes the deployment package, active server service and deferred future
  administrator web service.
- This declaration does not promote the existing unsigned assembly to a signed public release.
  Signing, production qualification and publication HOLD boundaries remain unchanged.
- No Rust build, test, signing, publication, deployment, production qualification or Revision 4
  execution was performed because only release metadata and status documentation changed.

## 2026-09-08 — Project-local shared release commands

- Replaced the repository-local legacy toolkit-prefixed npm aliases with the common
  `release:product:check`, `draft`, `publish`, `resume` and `force` command family. Every command
  invokes the shared GXSOFT release tool and the repository's component-aware pipeline config.
- `npm run release:product:check` passed from the TasteGeo repository root and preserved all current
  PARTIAL/BLOCKED readiness results. No product-local release implementation was duplicated.
- No Rust build, test, signing, publication, deployment, production qualification or Revision 4
  execution was performed because this was an orchestration-command migration and read-only plan.

## 2026-09-08 — GitHub Actions OIDC removal from the active release path

- Removed the three unreferenced GitHub Actions OIDC/Cosign keyless signer scripts and replaced the
  active component signature verifier with an OpenSSH Ed25519 verifier. The replacement binds the
  exact evidence bytes, detached signature, signer principal, namespace, public-key fingerprint,
  verifier binary, verification policy and public-key digest.
- Replaced the active release environment contract with SSH public-key paths and signer principals.
  The hosted-build component writer no longer reads GitHub workflow identity variables or invokes
  Cosign OIDC verification; it verifies an SSH detached signature from an operator-controlled runner.
- Added reusable shared `New-SshDetachedSignature.ps1` and its real key-generation/sign/verify
  self-test under the GXSOFT cross-platform release toolkit. The signer refuses fingerprint drift and
  existing signature output instead of overwriting it.
- PowerShell parsing passed for every changed active script. The shared SSH signer self-test,
  component verifier self-test, environment template/preflight policy, hosted-build component policy,
  full detached-signature component integration test, GitHub Actions-disabled policy and
  `npm run release:product:check` all passed.
- No Rust application build, signing of product artifacts, GitHub publication, deployment,
  production qualification or Revision 4 execution was performed. Final signed artifacts and the
  independent/native operational evidence remain pending and were not promoted.

## 2026-09-08 — TASTEGEO-local shared build-tool location

- Established the TasteGeo-family shared tool root at
  `D:\works\projects\GXSOFT\TASTEGEO\sources\v1.0\tools` with the current generic Rust and
  cross-platform release tools. The TASTEDEV tool copy was preserved for its own product family.
- Rewired `package.json`, `release.pipeline.json`, `release.readiness.json`, and the SSH component
  integration test to use only the sibling `../tools` location. The TasteGeo tool catalog registers
  only `tastegeo`; TASTEDEV product adoption status was not copied into the independent tool root.
- This is a tool-location and orchestration-path change only. It does not rebuild the Rust
  application, sign an artifact, publish a release, deploy a service, or rerun Revision 4.

## 2026-09-08 — TASTEMAIL-equivalent local signed release pipeline

- Replaced the readiness-only TasteGeo release adapter with the same local release stages used by
  TASTEMAIL: Windows x64 build and Azure Authenticode signing, Linux x86_64 build and local SSH
  Ed25519 detached signing, signed Git tag, source Release, public deployment Release, and local
  website promotion.
- Bound the repository roles to `whitecalvin/tastegeo-server`,
  `whitecalvin/tastegeo-deploys`, and `whitecalvin/tastegeo-web`. The source and website
  repositories exist; the deployment repository is currently absent and is reported before any
  expensive build or signing begins.
- Added schema-backed Windows preparation through the shared Azure signer, an SSH-key-only Linux
  build/package/sign adapter for the same operator key used by TASTEMAIL, release metadata/SBOM/
  checksum contracts, and a local `tastegeo-web` promotion adapter for its existing R2 manifest and
  Jenkins push path.
- Configured this repository's Git tag signing format and public signing-key path to use SSH. No
  private key bytes, credentials, or environment values were written to tracked files or output.
- Public publication remains fail-closed while production qualification is BLOCKED. Draft artifact
  preparation may be used only after the required deployment repository exists; it does not promote
  the retained unsigned native assembly or the Linux preview result.
- PowerShell parsing, JSON/schema validation, the component-aware release plan and `git diff
  --check` pass. No Rust build/test, Azure signing, Linux SSH build, artifact signature, Git tag,
  GitHub Release, R2 upload, website push, Jenkins deployment, production qualification, or
  Revision 4 execution occurred in this tooling-only increment.

## 2026-09-08 — TASTEMAIL-equivalent TasteGeo Web local-push promotion

- Replaced the incomplete TasteGeo R2 staging adapter with the same local-push release-information
  sequence used by TASTEMAIL: verify the published source and deployment Releases, bind the exact
  public package assets and SHA-256 values into a bounded payload, run the website promoter, permit
  only one product manifest change, verify it, commit it, and push `tastegeo-web/main` for the
  existing webhook/Jenkins path.
- Added the single website catalog `data/releases/tastegeo.json`, the fail-closed
  `whitecalvin/tastegeo-deploys` release payload validator, public GitHub Release verifier, and
  direct-download allowlist. The download page consumes this product catalog; the legacy staged/R2
  files remain preserved but are not part of the active local-push promotion.
- Extended the shared release schema with an explicit `local-push` website contract. The generic
  publisher no longer emits a redundant `repository_dispatch` for this delivery mode; the product
  adapter owns the local website push. Standalone `website:publish` and
  `website:publish:check` commands provide the same safe recovery boundary as TASTEMAIL.
- Release-contract tests pass 3/3, ESLint passes, TypeScript passes, the remaining Vitest suite
  passes 166/166, and the Next.js production build passes with 208 generated pages. PowerShell
  parsing, JSON schema validation, and the read-only website promotion plan pass.
- No Rust build/test, Windows or Linux product build, signing, Git tag, GitHub Release, website
  manifest publication, Git push, R2 upload, Jenkins deployment, production qualification, or
  Revision 4 execution occurred. `whitecalvin/tastegeo-deploys` now exists as a public empty
  repository; actual publication remains blocked by the existing production-qualification HOLD
  gates and the absence of current signed release artifacts.

## 2026-09-09 — Versioned Windows Server and WebAdmin service contract

- Confirmed that `tastegeo-admin` is the product WebAdmin, while `tastegeo-web` remains the
  marketing and download site. The Admin build now emits Vinext standalone output and starts from
  `dist/standalone/server.js` on Node.js 22.13 or newer.
- Added fail-closed Windows product installation and removal tools for versioned
  `tastegeo_server_<version>` and `tastegeo_admin_<version>` services. Admin depends on Server;
  both default to LocalService, automatic start, bounded console stop and restart-on-failure.
- Environment files are validated without emitting their contents. Admin credentials stay in its
  protected environment file; Server environment entries are written to the NSSM service registry
  boundary without being logged. Server data, state and cache ACLs remain an explicit operator
  prerequisite.
- Admin lint, typecheck, 14 unit tests and standalone production build passed. The new unauthenticated
  health boundary distinguishes Admin liveness from Server-backed readiness without returning
  credentials or upstream error details. Runtime smoke returned live HTTP 200 and fail-closed ready
  HTTP 503 while the test upstream was intentionally unavailable.
  Both service scripts passed PowerShell parser and static contract checks. A value-free local
  fixture also passed the full non-Apply product installer preflight with the generated standalone
  Admin runtime, the existing Windows server binary, Node.js and NSSM.
- Actual simultaneous Server+Admin Windows service qualification has not been run, so the
  `admin-web` release component remains planned/deferred and no release readiness state is promoted.
# 2026-09-10 — Six-format deployment package pipeline

- Added Windows x64 ZIP, MSI and NSIS installer generation from the same Authenticode-signed
  `tastegeo-server.exe`. MSI and NSIS outputs are registered for Azure Authenticode signing.
- Added Linux x86_64 tar.gz, DEB and AppImage generation from the same remote release binary. DEB,
  AppImage and tar.gz receive separate SSH Ed25519 detached signatures.
- Registered all six deployment packages, Linux detached signatures, SBOMs and aggregate checksums
  as release inputs. The release plan selects `v0.1.2` because `v0.1.1` is already public.
- Packaging-only verification passed for Windows MSI/NSIS and for Linux DEB/AppImage using the
  retained `v0.1.1` binaries. Final `v0.1.2` build, installer signatures, install/uninstall runtime
  qualification and publication have not been run.
# 2026-09-10 — Deployment package service and daemon lifecycle

- Windows ZIP, MSI and NSIS payloads now include the pinned package-local NSSM executable plus
  `register-service.ps1` and `unregister-service.ps1`. Registration creates a default ProgramData
  configuration when absent; removal unregisters the owned service while preserving runtime data.
- Linux tar.gz, DEB and AppImage payloads now include `tastegeo.service`, `install-daemon.sh` and
  `remove-daemon.sh`. Registration installs the binary/unit, creates a dedicated account and bounded
  state directories, enables the unit without starting it, and preserves configuration/data on removal.
- Package-content verification passed for all three Windows formats and for DEB/AppImage. Actual
  elevated Windows Service and systemd registration/removal remain unrun and are not claimed.
# 2026-09-10 — Exact release-tag confirmation before mutation

- Added the TASTEDEV-equivalent exact tag confirmation to the TasteGeo product adapter.
- A normal draft/publish/force attempt now requires the operator to type the computed tag exactly
  before any version file, commit, build, signing or publication mutation begins.
- `release:product:check` remains non-interactive, `release:product:resume` preserves the existing
  attempt without asking again, and explicit `-Yes` remains the automation bypass.
- PowerShell parsing, confirmation-before-version-mutation ordering, diff whitespace and the live
  `v0.1.2` release plan passed. No release was built or published by this verification.

# 2026-09-10 — Windows installer signing order repair

- Corrected the Windows release order to build the executable first, sign it, package ZIP/MSI/NSIS
  from that signed executable, and then sign the MSI and NSIS installer artifacts.
- Added an idempotent project signing adapter that creates installers only when the first missing
  installer reaches its signing gate; it does not rebuild the Rust executable.
- Windows release metadata now verifies and records the executable, MSI and NSIS signatures and
  includes all three Windows package formats in checksums and release downloads.
- The initial unsigned preparation satisfies the shared checkpoint contract; after the executable
  is signed, MSI and NSIS are rebuilt one at a time without recompiling Rust, preserving safe resume
  recovery for each installer signing gate.
- Fixed single-format PowerShell JSON serialization so `wix` or `nsis` remains a one-element JSON
  array, and added a round-trip type/count assertion before invoking `cargo-packager`.
- A same-version publish retry now reuses a verified signed Windows executable checkpoint when the
  only changes are the allowlisted release-orchestration repair files. The adapter validates every
  checkpoint hash and the Authenticode publisher/timestamp before rebinding it to the repair commit.
# 2026-09-12 — Shared resumable release-orchestration contract

- Synchronized the TASTEDEV and TASTEGEO shared PowerShell, shell and JSON Schema execution files
  byte-for-byte and added a versioned SHA-256 manifest plus a pre-execution drift gate.
- Replaced the TasteGeo-specific website promotion path with the shared product-neutral gate.
  Publication records `published-local-push-ready`; `website:publish` resumes only the website gate
  and advances the same checkpoint to `published-and-promoted` after a verified main push.
- The shared website gate requires a clean checkout, fast-forward-only synchronization, exactly one
  configured manifest change and exact-path staging; it never uses `git add --all`.
- Windows finalization now checkpoints package construction, MSI signing, NSIS signing and metadata
  generation independently. Each completed output is hash-bound, installer signatures are rechecked,
  and an interrupted installer signing attempt restores its verified unsigned input. A resume after
  an NSIS signing failure therefore reuses the signed executable, package stage and signed MSI and
  continues at NSIS signing without recompiling or recreating a Release.
- Removed the remaining Azure account and certificate constants from the shared auxiliary Rust
  Windows package builder. Those values now come from each product's JSON configuration.
- Static parsing, schema, ordering, integrity and read-only Plan checks pass. The existing v0.1.2
  Release, tags, artifacts and web state were not modified or republished. No build, signature,
  Release publication, website commit or push was executed.
- GitHub publication remains PARTIAL until a future authorized candidate completes the new contract
  end to end. Production qualification and final acceptance remain HOLD independently.

# 2026-09-13 — v0.1.3 release-input whitespace preflight repair

- Preserved the in-progress `v0.1.3` version and tags after publication stopped before commit, build,
  signing or publication. No replacement version or tag was created.
- Removed one mixed `CR`-only blank line from each of 23 renamed crate manifests. The defect was in
  the staged release inputs and was not produced by the version increment itself.
- Added a pre-confirmation whitespace gate covering unstaged, staged and untracked release inputs so
  the same class of error is reported before exact-tag confirmation or version mutation.
- PowerShell parsing, the package/release orchestration contract, mixed-line-ending scan,
  `git diff --cached --check` and the no-mutation product Plan pass. The Plan retains candidate
  `v0.1.3`; no build, signing, commit, push, tag or GitHub Release operation was executed by this fix.

# 2026-09-13 — TasteGeo crate directory naming

- Renamed all 28 direct workspace directories from `crates/<logical-name>` to
  `crates/tastegeo-<logical-name>` and updated Cargo path dependencies, fuzz manifests,
  release metadata and active tooling references.
- Renamed Cargo packages and workspace dependency keys to `tastegeo-<logical-name>`,
  Rust crate imports to `tastegeo_<logical_name>`, and the default server binary to
  `tastegeo-server`; this is an intentional crate API rename.
- Recorded the naming rule in `PROJECT_GOALS.md` and ADR 0073. New direct children of
  `crates/` must use the `tastegeo-` prefix.
- The initial physical-directory-only verification was superseded when the naming rule
  was expanded to Cargo package names and Rust imports. Final workspace verification is
  recorded against the complete rename after its gates pass.
- The canonical feature-inventory gate passed for 17 features, 28 logical crates and
  17 compatibility cases. Eight affected PowerShell files and three release JSON files
  passed parser validation; the scaffold and inventory gate now enforce the physical
  and package prefix in crate ownership names.
- Final verification passed with 28/28 `tastegeo-*` workspace packages and the
  `target/release/tastegeo-server.exe` binary. `cargo metadata --locked --offline`,
  `cargo fmt --all -- --check`, all-target/all-feature Clippy with warnings denied,
  the all-feature Debug workspace and doc tests, and the all-feature Release workspace
  build passed with one build job.
- The feature-inventory, WFS 2.0 full-applicability and WFS 2.0.2 execution-profile
  contracts passed. All 211 PowerShell tool files parsed successfully, and the affected
  release and inventory JSON documents parsed successfully.
- Final naming scan found zero active legacy directory, Cargo selector, binary or Rust
  import references. Every package name matches its prefixed directory, `Cargo.lock` was
  regenerated for the renamed package graph, and `git diff --check` passed.
- No external qualification, publication, signing or deployment gate is promoted by this change.

# 2026-09-19 — Shared release-tool integrity restored

- Diagnosed the active TasteGeo shared release-tool root as a mixed state: its version 1.0.29
  manifest was combined with local edits that removed the serialized website-promotion mutex and
  disabled fail-closed integrity rejection.
- Replaced only the four files that differ from the independently verified shared-tool set and the
  corresponding manifest with the canonical TasteGeo-family shared-tool version 1.0.31 copies.
  The updated contract adds visible Linux remote build/package/download progress while restoring
  website-promotion serialization and fail-closed integrity enforcement.
- `Test-ReleaseToolIntegrity.ps1` passes for all 34 manifest members and
  `Test-ReleaseOrchestrationContract.ps1` passes. All five copied files are byte-identical to the
  canonical shared-tool copies.
- This is a release-orchestration-only repair. No Rust source input, application binary, package,
  signature, publication, deployment, production qualification, OGC qualification, fuzz campaign
  or Revision 4 evidence was rebuilt or rerun.

# 2026-09-19 — Local v0.1.3 release evidence rebaseline

- Reused the existing `v0.1.3` outputs without rebuilding or republishing them. The aggregate
  release manifest verifies all 12 listed files, and the package entry documents match the current
  release files.
- Windows Authenticode validation passes for `tastegeo-server.exe`, the MSI and the NSIS setup
  executable; all three signatures have the expected GXSOFT publisher and a timestamp. Linux SSH
  Ed25519 verification passes independently for the tar.gz, DEB and AppImage using the configured
  principal, namespace, public key and fingerprint.
- The local release checkpoint is `published-and-promoted` and is bound to release revision
  `0fed47ab71a924cd43fa3e6509f0f9bcfd810401`. GitHub source, distribution and website state was not
  reverified because the operator explicitly chose to continue local work without GitHub CLI
  authentication.
- Updated the implementation plan, release-readiness report and structured readiness adapter to
  distinguish completed local package signing from the still-pending independent component
  attestations, production qualification and final acceptance. No functional or endurance gate was
  rerun.

# 2026-09-19 — Exact-candidate native release evidence audit

- Added a fail-closed local audit for the active `native-windows-v1` profile. It binds the existing
  `v0.1.3` Windows binary, release entry, Windows/Linux SBOMs, Cargo lockfile, release configuration
  and aggregate checksum manifest to their current SHA-256 values without rebuilding packages.
- The audit records `NATIVE-BUILD` as the only locally complete exact-candidate gate. The other eight
  final native gates remain HOLD: WFS/WMTS and Revision 4 are bound to functional revision
  `bcc16f2`, differential evidence is bound to `4b1ce96`, the preserved Windows service evidence is
  for `v0.1.0`, staging rollout/recovery is non-release evidence, and independent FFI/component
  attestations are absent.
- This prevents the signed `v0.1.3` packages from being combined with evidence from another source
  or binary identity. The audit itself is `release_evidence=false`; it does not create or imply final
  acceptance.

# 2026-09-19 — v0.1.3 local Windows runtime diagnostic

- Ran the existing bounded Windows native diagnostic exactly once against the signed `v0.1.3`
  `tastegeo-server.exe`. A random loopback port, isolated cache/state paths and an unrelated working
  directory were used; the configured data directory was read without exposing its path or private
  environment values.
- Readiness and WMS Capabilities passed, the executable digest matched the release entry, and no
  configured sensitive value appeared in captured process output. The diagnostic ended with the
  runner's documented forced-stop path and left no claimed graceful-shutdown result.
- The result is intentionally `release_evidence=false`. `WINDOWS-NATIVE-RUNTIME` remains HOLD until
  the exact package passes administrator-authorized Windows Service graceful stop, failure recovery,
  restart and state-integrity qualification.

# 2026-09-19 — FFI inventory crate-identity repair

- The local unsafe/FFI inventory gate failed at its custom-build package identity comparison. The
  complete Cargo metadata difference was one stale entry: the pre-rename `server 0.1.0` identity
  remained in two inventories while the active workspace package is `tastegeo-server 0.1.3`.
- Updated only that package identity in `unsafe-ffi-inventory.json` and
  `custom-build-source-inventory.json`. The corresponding `build.rs` SHA-256 is unchanged, so native
  source bytes and the previously inventoried build surface were not regenerated or relaxed.
- Resumed from the failed inventory gate after the identity change. The gate passes with 0 workspace
  unsafe occurrences, 55 custom-build packages, 7 linked native packages and 2,053 native source
  files. This is local audit preparation, not the independent `FFI-001` review or signature.

# 2026-09-19 — v0.1.3 Windows Service qualification preflight

- Created a detached clean worktree at exact release revision `0fed47a`, extracted the existing
  `v0.1.3` ZIP, verified its package and binary digests, and copied 553 data files into an isolated
  attempt-local data directory. Shared data, cache and state were not used for service mutation.
- The fixed LocalService qualification dry-run passes with the package-local NSSM and a numeric
  loopback configuration. The Apply invocation stopped before service registration because the
  current process does not hold an administrator token.
- Verified after the stop that no qualification service, candidate process or evidence output
  exists. A syntax-validated administrator launcher is preserved in the isolated attempt directory;
  `WINDOWS-NATIVE-RUNTIME` remains HOLD until that single Apply completes and its output is verified.

# 2026-09-19 — v0.1.3 Windows Service qualification Attempt 1

- The administrator launcher completed exactly once against the signed `v0.1.3` binary. LocalService
  initial readiness passed, a forced child-process failure was observed, NSSM started a distinct
  replacement process, and readiness recovered in 7,728 ms.
- Service stop completed in 262 ms, service removal passed, and the post-run inventory contains zero
  qualification services and zero candidate processes. The original summary digest is preserved in
  the checked-in redacted evidence record.
- The runner summary deliberately leaves ACL write denial and application exit code unobserved.
  Service recovery passes, while those two controls require separately bound observations. The
  result remains `release_evidence=false` and `WINDOWS-NATIVE-RUNTIME` remains HOLD.
- Post-run Windows Application log inspection binds the forced failure to NSSM event 1023 with its
  nonzero exit and Restart policy, and binds the later service stop to a distinct event 1023 with
  candidate exit code 0. Graceful application exit is therefore observed without rerunning the
  service. Only read-only-data ACL enforcement remains open for this local runtime gate.

# 2026-09-19 — v0.1.3 read-only Windows Service qualification Attempt 2

- Preserved Attempt 2 after its first and only administrator execution stopped at the ACL probe
  classification gate. The server qualification never started, neither server evidence nor combined
  evidence was created, and both temporary services are absent.
- The protected ACL grants LocalService only `ReadAndExecute, Synchronize` on data and grants
  `Modify, Synchronize` on cache and state. The attempted data probe file is absent, while NSSM event
  1023 reports exit code 0 for the batch probe. This disproves the runner assumption that a failed
  `cmd.exe` output redirection reliably survives as `%errorlevel%`; it does not prove a data write.
- Recorded the immutable failure observation in
  `docs/evidence/windows-service-v0.1.3-attempt2-failure.json`. Attempt 2 must not be rerun. The next
  admissible attempt uses an explicit PowerShell probe with a dedicated denial exit code before the
  unchanged service qualification may proceed. `WINDOWS-NATIVE-RUNTIME` remains HOLD.

# 2026-09-19 — v0.1.3 read-only Windows Service qualification Attempt 3 preflight

- Created a new zero-state Attempt 3 from the unchanged signed package and the 553-file Attempt 1
  data snapshot. Cache and state are empty, the detached source worktree remains clean at `0fed47a`,
  and the binary, NSSM and configuration digests match the preserved binding.
- Replaced the ambiguous batch redirection probe with a Windows PowerShell probe whose contract is
  explicit: write success exits 0, access denial exits 73 and an unrelated failure exits 74. The
  launcher accepts only exit 73 together with an absent target file. Static policy checks confirm
  that the old `%errorlevel%` and `cmd.exe` probe paths are absent.
- Launcher parsing, source and artifact binding, zero-state checks and the existing service runner's
  non-mutating dry-run all pass. No service, candidate process or evidence output was created. The
  administrator Apply remains unrun and is the only next step for this attempt.

# 2026-09-19 — v0.1.3 read-only Windows Service qualification Attempt 3

- The administrator launcher completed its first and only Apply. The explicit LocalService ACL probe
  exited with the required denial code 73 and created no target file, while cache and state retained
  their intended writable ACLs.
- The unchanged signed `v0.1.3` binary passed initial readiness, forced child failure, distinct
  replacement and readiness recovery in 7,694 ms. Final service stop completed in 266 ms, NSSM
  recorded application exit code 0, removal passed, and the post-run inventory contains zero service
  and candidate-process residuals.
- Bound the original summaries and NSSM event records in
  `docs/evidence/windows-service-v0.1.3-attempt3.json` and its event companion. The local
  `WINDOWS-NATIVE-RUNTIME` gate is now PASS. All records remain `release_evidence=false`; independent
  attestation and the other exact-candidate gates remain HOLD.

# 2026-09-19 — exact-v0.1.3 local rollout and recovery qualification

- Reused the unchanged signed `v0.1.3` binary. Only the previously absent release-mode rollout
  decision helper was built; the application was not rebuilt.
- A new local shadow/canary attempt advanced four safe request classes through shadow and canary,
  injected four candidate errors, selected rollback, restored the stable target and verified equal
  post-rollback reads. Both owned processes stopped and no exact candidate process remained.
- A new migration attempt copied 542 bounded source items into isolated migration, backup, restore
  and rollback trees. All tree digests match, source data remained unchanged, restore readiness
  passed in 3,262 ms, rollback readiness passed in 3,861 ms and observed RPO is zero.
- Bound both results to the exact release binary in tracked redacted evidence. `NATIVE-ROLLOUT` and
  `MIGRATION-BACKUP-RESTORE` now pass locally, while production controller/storage observations and
  independent attestations remain open. The reference GeoServer service is currently stopped, so
  exact-candidate differential execution is correctly blocked before its matrix starts.

# 2026-09-19 — exact-v0.1.3 external gate preflight

- Differential environment structure passes with all eight required names and PostGIS connectivity
  passes. Reference connectivity fails because the registered local GeoServer service is stopped;
  the current non-administrator process cannot start it. No matrix case was executed.
- Docker CLI is installed, but Docker Desktop did not retain a process and the engine API never
  became ready. No OGC fixture, image, candidate or official suite was started.
- The Ubuntu runner SSH check timed out before remote inventory or duplicate-process inspection. No
  new Revision 4 execution was started. Independent FFI auditor identity and independent component
  attestation are also unavailable in the current environment.
- Preserved the value-free result in
  `docs/evidence/exact-v0.1.3-external-preflight-20260919.json`. These are external readiness HOLDs,
  not application failures, and they do not invalidate the four completed exact-candidate local
  gates.

# 2026-09-20 — exact-v0.1.3 differential matrix Attempt 1

- After the operator started the reference GeoServer, the eight-setting environment preflight,
  reference connectivity and PostGIS connectivity all passed.
- Started the matrix once from the clean detached `0fed47a` worktree with the signed `v0.1.3`
  candidate digest required. `DIFF-001` failed before the wrapper emitted its PASS/count markers;
  the remaining 16 cases were not executed and the full matrix was not retried.
- The current matrix wrapper discards child output on failure, so it did not preserve which of the 13
  WFS success requests differed in status, media type or semantic body. A proposed one-case
  diagnostic rerun was rejected at the approval boundary and was not executed.
- Recorded the failure in `docs/evidence/differential-v0.1.3-attempt1-failure.json`. The next action
  requires explicit approval for one `DIFF-001` diagnostic execution; after diagnosis, fix the root
  cause before any new full-matrix attempt.

# 2026-09-20 — exact-v0.1.3 DIFF-001 request diagnostic 1

- Executed the separately approved `DIFF-001` diagnostic exactly once. The full 17-case matrix was
  not rerun and no later differential case was started.
- The diagnostic stopped before all 13 request comparisons because the runner built the renamed
  `tastegeo-compat-tests` package but attempted to launch the stale pre-rename
  `target/debug/compat-tests.exe` path. No candidate HTTP behavior was compared, so this is a runner
  tooling failure and not evidence of a TasteGeo response defect or parity.
- Centralized Windows/Linux comparator path resolution on the renamed binary and applied the same
  contract to semantic, image, GeoTIFF, authenticated-role and stored-capture comparison paths.
  Recorded the value-free observation in
  `docs/evidence/differential-v0.1.3-diff001-diagnostic1.json`. PowerShell parsing, the comparator
  path policy, host-format policy, runtime resolver, 21-source closure and `git diff --check` pass.
  A new DIFF-001 execution still requires separate approval; the differential release gate remains
  HOLD.

# 2026-09-20 — exact-v0.1.3 DIFF-001 request diagnostic 2

- Executed only the newly approved DIFF-001 runner exactly once with the corrected comparator
  resolver and the unchanged signed v0.1.3 candidate. The full matrix and its remaining 16 cases
  were not executed.
- All 13 WFS success contracts passed exact HTTP status, base media type and semantic body
  comparison: DescribeFeatureType 2.0/1.1/1.0, GeoJSON 2.0, GML 2.0 filtered/projected paths, GML
  1.1/1.0 and hits 2.0/1.1/1.0. The runner emitted `CAPTURE_COUNT=13` and its aggregate PASS marker.
- Bound the candidate, runner, common resolver and comparator digests in
  `docs/evidence/differential-v0.1.3-diff001-diagnostic2.json`; no configured value or connection
  string is stored. The owned candidate stopped with zero residual processes. Because the runner
  repair remains an uncommitted tooling change and the other 16 matrix cases were not run, this is
  diagnostic evidence (`release_evidence=false`) and the overall differential gate remains HOLD.

# 2026-09-20 — exact-v0.1.3 differential matrix Attempt 2

- Committed the runner repair and accumulated redacted qualification records on `main` as
  qualification revision `9688757`. The worktree was clean, no application build input differed
  from candidate source revision `0fed47a`, and the exact candidate digest binding preflight passed.
- Executed the newly approved 17-case/76-request matrix exactly once with release-evidence source
  cleanliness enforcement. DIFF-001 through DIFF-008 passed, covering 8 cases and 44 contracted
  requests. DIFF-009 then failed its required pass/count marker contract; DIFF-010 through DIFF-017
  were not executed and the matrix was not retried.
- The matrix wrapper again retained no child output on failure, so the two GetFeatureWithLock
  stored-query request outcomes cannot be classified from this attempt. The case cleanup completed
  with zero residual candidate processes. Recorded the failure in
  `docs/evidence/differential-v0.1.3-matrix-attempt2-failure.json`. A single isolated DIFF-009
  diagnostic requires separate approval; the overall differential release gate remains HOLD.

# 2026-09-20 — exact-v0.1.3 DIFF-009 diagnostic 1

- Executed only the approved DIFF-009 runner exactly once; the full matrix was not rerun. The runner
  stopped while creating its attempt-local PostGIS lock schema with `PSQL_COMMAND_FAILED`, before
  starting the candidate or issuing either of the two GetFeatureWithLock requests.
- A value-free connectivity classification showed the configured database name resolves but TCP is
  denied inside the managed sandbox. The identical read-only `SELECT 1` probe passes outside the
  sandbox with the same environment binding, proving this attempt failed at the execution boundary,
  not because of database credentials, fixture SQL or TasteGeo behavior.
- Recorded the observation in
  `docs/evidence/differential-v0.1.3-diff009-diagnostic1.json`. There are zero residual candidate
  processes and no automatic rerun. A new DIFF-009 execution must be separately approved and must
  run outside the managed sandbox; the differential gate remains HOLD.

# 2026-09-20 — exact-v0.1.3 DIFF-009 diagnostic 2

- Executed only the newly approved DIFF-009 runner outside the managed sandbox exactly once from
  clean qualification revision `8162b09`; the full matrix was not rerun.
- Both GetFeatureWithLock stored-query cases passed. The reference and candidate each produced the
  required InvalidParameterValue/STOREDQUERY_ID decision without a lock identifier, and both base
  media type and semantic OGC exception body matched for KVP GET and XML POST.
- Post-run read-only verification found zero residual candidate processes and zero attempt-local lock
  schemas. Recorded the source/candidate binding and 2/2 result in
  `docs/evidence/differential-v0.1.3-diff009-diagnostic2.json` with no endpoint, credential or
  connection string. This case-level run used release-evidence enforcement and passes; the overall
  differential gate remains HOLD until execution resumes at DIFF-010 and completes DIFF-010 through
  DIFF-017 without rerunning already valid cases.

# 2026-09-20 — exact-v0.1.3 differential resume DIFF-010 through DIFF-017

- Reused the valid DIFF-001 through DIFF-009 results and executed only DIFF-010 through DIFF-017
  outside the managed sandbox. All eight resumed cases and all 30 contracted requests passed;
  no completed case or full matrix was rerun.
- Resource boundaries passed 7/7, WMS legends 2/2, slow-client recovery 4/4, WMTS matrix boundary
  1/1, authenticated reader/admin roles 10/10, backend disconnect cancellation and recovery 4/4,
  and WMTS REST images 2/2. Reference and candidate both observed backend lock wait, disconnect
  cancellation and successful follow-up recovery.
- Git object verification proves the three clean execution checkpoints use one identical tools tree,
  matrix blob, Cargo.lock blob and comparator crate tree. The unchanged exact candidate therefore
  aggregates to 17/17 cases and 76/76 requests without splicing changed inputs. Post-run candidate
  and attempt-schema counts are zero.
- Recorded the resume and aggregate results in
  `docs/evidence/differential-v0.1.3-resume-010-017-pass.json` and
  `docs/evidence/differential-v0.1.3-matrix-aggregate-pass.json`. The exact-candidate differential
  gate is now PASS locally; independent differential component attestation remains HOLD.

# 2026-09-20 — exact-v0.1.3 OGC evidence-binding admission

- Read all seven required project-control documents in the mandated order. The worktree started
  clean on `main` at qualification revision `6c02ee1`, five commits ahead of the untouched remote.
- The project environment file is readable. All six core settings and eight previously configured
  authentication/signing names are present, and the source, Rust and data-directory paths are
  readable; the Rust path is writable. The active SSH attestation contract is not configured under
  the four new SSH variable names, which is a later signing-stage HOLD rather than a local OGC
  admission failure. No value, endpoint, credential or connection string was persisted.
- Rehashed the preserved seven-suite manifest, WFS Attempt 31 result/binding, WMTS Attempt 39
  result/binding, exact v0.1.3 binary, Cargo.lock and pinned suite policy. Every file matches its
  recorded digest.
- Evidence rebinding is rejected fail closed. The prior candidate binary digests are distinct from
  each other and from the signed v0.1.3 digest. WFS/WMTS also use a different dependency-lock digest,
  and all three prior source identities differ from the release revision.
- Added `docs/evidence/exact-v0.1.3-ogc-binding-assessment.json`, ADR 0570 and a bounded verifier.
  The verifier reports three preserved prior evidence sets, seven required suites, zero rebindable
  sets and `RERUN_REQUIRED`; `git diff --check` passes.
- Hardened the ordered seven-suite runner before any official execution. Candidate application source
  and qualification-tooling revisions are now mandatory independent inputs; WFS 2.0.2 and WMTS use
  the full-applicability authenticated-forwarding contract; all attempt-local paths are mandatory;
  the fixed results are 183/183 and 62/62 with zero skips. Every child manifest must now match the
  exact candidate binary digest and expose bounded SHA-256 identities for TEAM Engine, common libs,
  CTL and dependency archives. The aggregate success/failure records preserve both source revisions.
- The candidate-set self-test, console execution policy, WFS 2.0.2 execution profile, WFS full-
  applicability contract, exact binding verifier, native-release local audit, readiness rebaseline,
  PowerShell parsing and `git diff --check` pass. The authenticated candidate preflight was not run:
  it correctly requires the not-yet-authorized attempt-local candidate and PostGIS fixture inputs.
- Revalidated the reusable pinned runner preparation without rebuilding it: all eight source
  repositories match the current suite policy, all seven CTL/dependency archive pairs and the three
  TEAM Engine archives exist, and the source manifest digest is unchanged. The exact signed binary
  remains present as a regular file with the expected digest. Docker Engine readiness passes outside
  the managed sandbox, and no exact-v0.1.3 OGC attempt directory, container or volume exists.
- Received authorization for one exact-v0.1.3 zero-state seven-suite execution. Added a bounded
  `prebuilt-release` admission path and a one-shot orchestrator: it rejects an existing marker,
  attempt, output, container or volume; copies and rehashes the signed binary without rebuilding;
  creates the combined WMTS/WFS applicability fixture; applies WFS lock migration once; runs distinct
  WFS 2.0.2 and WMTS authenticated preflights; and only then invokes the ordered seven-suite runner.
  No retry or cleanup path exists. Static prebuilt/orchestrator, candidate-set and console policy
  tests pass. The attempt itself has not yet been created at this checkpoint.
- `npm run release:product:check` was not retried after its read-only planning stage could not resolve
  the GitHub source repository. Remote GitHub access is prohibited for this goal and the failure did
  not mutate release state or invalidate the local OGC contract checks.
- No preflight, fixture, candidate build or official suite was started at this checkpoint. The
  exact-candidate OGC gate remains HOLD until the authorized one-shot execution completes.

# 2026-09-20 — exact-v0.1.3 OGC Attempt 40 preparation failure

- Invoked the authorized one-shot wrapper exactly once from clean qualification revision `de8298c`.
  Runtime initialization passed, then WMTS data preparation stopped before PostGIS startup.
- The preserved combined source contained 227 files. Dimension materialization correctly created the
  two-dimension manifest as the sole new file, yielding 228 files, but the initializer incorrectly
  required the file cardinality to remain 227. The candidate binary, PostGIS fixture, authenticated
  preflight and every official suite remained unstarted.
- Preserved the invocation marker, Attempt 40 tree and bounded stdout/stderr/dimension evidence.
  Docker confirms zero Attempt 40 containers and zero volumes; no cleanup or automatic retry ran.
- Corrected the contract to require exactly the named WMTS manifest as one additional file and to
  rehash the remaining destination tree against the pristine copy. The focused initializer,
  candidate-set, console, prebuilt execution and failure-evidence checks pass.
- Attempt 40 is non-resumable. Exact OGC remains HOLD, and a new zero-state Attempt 41 requires a new
  exactly-once authorization.

# 2026-09-20 — exact-v0.1.3 OGC Attempt 41 catalog-admission failure

- Started zero-state Attempt 41 exactly once from clean qualification revision
  `68ff6c82bacdd606cff5f2cbe709ada70d2e57f8`; Attempt 40 was not reused or rerun.
- Runtime initialization and the bounded 227-to-228-file WMTS dimension materialization passed.
  Production catalog admission then failed because the combined source did not contain the CITE
  `sf` PostGIS datastore or `sf:PrimitiveGeoFeature` publication referenced by the dimension profile.
- The failure occurred before PostGIS container/volume creation, authenticated preflight and all
  seven official suites. Official suite invocation count is zero and no automatic retry occurred.
- Added a tracked, secret-free nine-file `sf` publication profile and a fail-closed materializer that
  binds its source and copied bytes. A separate combined-fixture diagnostic passes the real Rust
  catalog importer, published-layer check and exact two-dimension contract; sensitive-pattern matches
  are zero.
- Attempt 41, its invocation marker and bounded logs remain preserved. Exact OGC remains HOLD; the
  next official boundary is a separately authorized zero-state Attempt 42.

# 2026-09-20 — exact-v0.1.3 OGC Attempt 42 environment-path failure

- Started zero-state Attempt 42 exactly once from clean qualification revision
  `c037e071a844db5463a22d3928c8f59b8510742e`; Attempts 40 and 41 were not reused or rerun.
- Runtime initialization, WMTS catalog admission, full WFS applicability preparation, harness policy
  and byte-identical prebuilt candidate admission all passed without rebuilding the application.
- The PostGIS launcher stopped before Docker Compose because it looked for `.env` in the repository
  parent. The active repository-root `.env` exists while the parent file does not.
- Docker confirms zero Attempt 42 containers and zero volumes. Authenticated preflight and all seven
  official suites remained unstarted; no automatic retry occurred.
- Corrected the resolver to the repository root and added a regression that rejects the former parent
  expression. Attempt 42 remains preserved and non-resumable; Attempt 43 requires separate approval.

# 2026-09-20 — exact-v0.1.3 OGC Attempt 43 candidate rejection

- Started Attempt 43 exactly once from clean qualification revision
  `ff6df21ed554bb79bafcbbf389b5fa7475a771c1`. Zero-state fixture startup, runtime binding, database
  readiness, authenticated forwarding, WFS 2.0.2 readiness and lock/history/PostGIS binding passed.
- The pinned official WMS 1.1 suite executed exactly once and itself passed 63/63 with zero failures
  and zero skips. The candidate-set gate rejected it because the fixed combined profile requires
  88/88.
- The difference is capability inventory, not a harness error: the exact-v0.1.3 candidate advertised
  7 layers, 8 styles and 7 SRS iterations instead of the fixed 19/20/8. Missing `cdf/cgf` layers
  account for 24 tests and the missing SRS iteration accounts for the final test.
- The remaining six suites did not run, no retry occurred and no candidate process remains. One
  attempt-local PostGIS container and volume remain running/preserved with the fixture and sanitized
  evidence; secret-pattern matches are zero.
- Exact-v0.1.3 is rejected for the complete OGC profile. Do not create Attempt 44 for the same binary.
  The next gate requires a new source-bound candidate with the full fixed-profile inventory.

# 2026-09-20 — Attempt 43 combined PostGIS inventory root-cause correction

- Confirmed that the immutable combined data directory already contains the `cdf` and `cgf`
  workspaces, datastores and feature publications. The exact-v0.1.3 Rust source also already imports
  this catalog structure.
- Identified the actual removal boundary: the attempt-local PostGIS initialization loaded only the
  WFS 2.0 `sf` dataset. Because imported PostGIS stores intentionally share the secret-referenced
  `POSTGIS_URL`, schema discovery removed all `cdf/cgf` resources whose relations were unavailable.
- Added a fail-closed materializer for the pinned official WFS 1.0 SQL. It verifies the original
  digest, exact fourteen-table inventory and single database connection directive, creates an
  LF-normalized attempt-local copy targeting the combined database, and records source/materialized
  digests without an absolute source path or credential.
- Added the read-only Compose mount and final database inventory verification. Static self-tests and
  the actual pinned-source materialization pass without starting Docker or an official suite.
- ADR 0575 supersedes the earlier binary-inventory diagnosis in ADR 0574. No Rust compilation input
  changed, so the exact-v0.1.3 binary must be digest-reverified and reused rather than rebuilt. A new
  zero-state execution remains a separate approval boundary.

# 2026-09-20 — exact-v0.1.3 OGC Attempt 44 authenticated-preflight failure

- Started zero-state Attempt 44 exactly once from clean qualification revision
  `89dabdeffa27fa2071368f2d22ad15f7e1f2cf5c`; Attempt 43 was not reused or rerun.
- Runtime preparation, combined catalog admission, harness policy, byte-identical prebuilt candidate
  admission, fixture startup, host TCP/database readiness and the exact fourteen-table WFS 1.0
  PostGIS inventory all passed.
- The first WFS 2.0 authenticated preflight stopped on the invalid-feature insert contract before any
  official suite ran. The attempt-local PostGIS container, volume, fixture and sanitized diagnostics
  remain preserved; the candidate process was terminated and no automatic retry occurred.
- Root cause is an application contract error: transaction resource resolution used the generic WFS
  exception mapper during authorization, turning an invalid transaction type name into
  `InvalidParameterValue` instead of the required transaction `InvalidValue` response.
- The resolver now uses the transaction exception contract, including invalid transaction
  `TYPENAMES`; an exact stale-query XML POST regression passes. Future preflight failures also record
  status, response size/digest and validated exception code without persisting response content.
- This Rust change invalidates the prior candidate binary. Attempt 44 remains non-resumable; a new
  source-bound candidate and Attempt 45 require separate exactly-once authorization.

# 2026-09-20 — exact-v0.1.3 OGC Attempt 45 orchestration admission failure

- Built the clean `4817fc7c42eb9b9571cc5cfb392827d76a0c0b2d` source-bound optimized candidate
  exactly once with a dedicated target and `CARGO_BUILD_JOBS=1`. Its SHA-256 is
  `4a0719a25062d4bb31b350d95567394ae6edb6d66d37b2869cb1da216c0cbe88` and the
  source tree, lockfile and build count are preserved in the immutable local build binding.
- Created the zero-state Attempt 45 runtime exactly once. It stopped during WMTS catalog import
  admission, before Docker fixture startup, authenticated preflight and every official suite.
  Official suite invocation count is zero; no container or volume was created and no retry occurred.
- Root cause is confined to the one-shot orchestration environment: the absent pre-build
  `CARGO_TARGET_DIR` was restored as an empty process value, which Cargo rejected in the catalog
  admission subprocess. The application candidate itself completed successfully and remains valid.
- Attempt 45 and its logs are preserved and non-resumable. The next attempt must remove an originally
  absent Cargo environment variable instead of assigning an empty value, verify the preserved build
  binding and reuse this exact candidate without rebuilding it. A new zero-state official execution
  remains a separate exactly-once approval boundary.

# 2026-09-20 — exact-v0.1.3 OGC Attempt 46 source-bound admission failure

- Reused the verified `4817fc7` candidate without rebuilding it and created zero-state Attempt 46
  exactly once from clean qualification revision `8d9a460a73073ffbd266c48f40c7e60c170475bf`.
- Catalog admission and harness preparation passed. Candidate admission then stopped before Docker
  fixture startup, authenticated preflight and all official suites; suite invocation count is zero,
  no container or volume was created and no retry occurred.
- The candidate digest remained unchanged. Cargo had materialized the Windows executable as a hard
  link to its build graph output, while the admission helper rejected every `LinkType` before making
  its already-required attempt-local byte copy.
- Candidate admission now permits a Windows hard-link source only when a matching source-bound build
  binding is supplied. Reparse points and every other link type remain rejected, and the attempt-local
  destination must still be a detached regular file with identical size and SHA-256.
- Attempt 46 is preserved and non-resumable. The same candidate remains valid and must not be rebuilt;
  a corrected zero-state Attempt 47 official execution requires separate exactly-once approval.

# 2026-09-20 — exact-v0.1.3 OGC Attempt 47 authenticated-preflight failure

- Reused the verified `4817fc7` candidate without rebuilding it and created zero-state Attempt 47
  exactly once from clean qualification revision `df02721d1f6ba916b31d1785dfaca8fea0531102`.
- Catalog and harness preparation, source-bound candidate admission, fixture startup, runtime/host
  connectivity, database readiness and the exact WFS 1.0 inventory all passed. The WFS 2.0
  invalid-feature authenticated preflight returned HTTP 400 `OperationNotSupported` instead of
  `InvalidValue`; no official suite was invoked and no automatic retry occurred.
- Root cause was the production composite runtime: `CatalogOwsHandler` delegated execution but not
  authorization resource resolution. The WFS transaction resolver and its corrected error contract
  were therefore bypassed before execution.
- The composite now delegates authorization resolution to its service child. A bootstrapped composite
  HTTP regression covers the exact stale-query XML transaction request and passes together with the
  full Debug workspace tests, doc tests and all-feature/all-target Clippy with warnings denied.
- Attempt 47's PostGIS container, volume, fixture and sanitized diagnostics remain preserved. The
  Rust fix invalidates the previous candidate, so Attempt 48 requires a new source-bound optimized
  build and separate exactly-once authorization.

# 2026-09-20 — exact-v0.1.3 OGC Attempt 48 cardinality-contract rejection

- Built clean source revision `327251f1eb55836c492f00be48b71b03c4c3547a` exactly once as an
  optimized, offline, locked candidate with `CARGO_BUILD_JOBS=1`. The candidate SHA-256 is
  `bda28492a86ebbd4e8b8a1f8823125199aa49b542cf58def3ddc335bb7029ec7`; its source tree, lockfile,
  binary size and single-build count remain bound in the preserved runtime evidence.
- Started zero-state Attempt 48 exactly once. Catalog preparation, source-bound candidate admission,
  attempt-local PostGIS, the fourteen-table WFS 1.0 inventory, authenticated WFS 2.0.2 readiness,
  lock/history/PostGIS binding and WMTS preflight all passed.
- The pinned official WMS 1.1 suite executed exactly once and itself passed 92/92 with zero failures
  and zero skips. The candidate-set wrapper rejected it against the stale fixed value 88, stopped,
  and did not invoke the remaining six suites. No automatic retry occurred.
- The mismatch is a qualification-contract defect, not an application failure. The former 19-layer
  fixture produced 88 tests. The current full-applicability fixture intentionally adds
  `sf:AggregateGeoFeature` and `sf:PrimitiveGeoFeature`, producing 21 advertised layers, 22 style
  occurrences and eight SRS iterations: `41 + 22 + 21 + 8 = 92`.
- Added a machine-readable inventory/cardinality policy. The corresponding WMS 1.3 fixed total is
  `131 + (2 * 22) + 6 + (2 * 21) + 8 = 231`. The runner continues to require exact totals and zero
  skips; no range or lower-bound acceptance was introduced.
- Removed the duplicated WMS totals from the runner. It now reads the single policy, snapshots it,
  verifies it remains immutable throughout execution and includes its digest in the final manifest.
  Authenticated preflight now parses live WMS 1.1 and 1.3 capabilities and requires the exact 21
  layer names, 22 layer/style pairs, six unique style names and eight CRS/SRS values before any
  official suite can start. A synthetic regression accepts the complete profile and rejects one
  missing layer.
- Attempt 48's container, volume, fixture and sanitized official result remain preserved and its
  sensitive-pattern count is zero. At this checkpoint Rust compilation inputs had not changed; the
  subsequent final-preflight section records the later application defect and supersedes candidate
  reuse without altering this historical result.

# 2026-09-20 — final seven-suite preflight and shared PostGIS transaction closure

- Replaced the numbered-attempt debugging loop with a fail-closed final admission boundary. The next
  official OGC action is one complete seven-suite confirmation only; any failure returns to offline
  diagnosis and does not create an automatic successor attempt.
- Added namespace-safe static/live inventory checks for WMS 1.1/1.3, WFS 1.0/1.1/2.0.2, WMTS 1.0
  and WCS 1.0. The final profile also verifies authenticated forwarding, anonymous denial, PostGIS
  feature hits, WFS transaction/lock/stored-query advertisement, WMTS dimensions/limits and durable
  lock/history binding before TEAM Engine can start.
- The first complete live admission stopped outside official execution because WFS 2.0.2 omitted
  `Transaction`. Root cause was application assembly, not TEAM Engine: catalog stores using the same
  PostGIS secret reference and native schema had distinct backend pointers, so the combined router
  could not prove one atomic transaction boundary.
- The server now groups only identical PostGIS secret-reference/schema stores over one shared backend
  and preserves fail-closed behavior for different databases, schemas, files and external stores.
  A focused unit regression and the explicitly selected integration test against the isolated
  PostGIS fixture both pass, including shared-pointer equality and a real transaction begin/rollback.
- A later preflight failure identified a qualification-only WCS identifier mismatch: WCS publishes
  the established `workspace__coverage` identifiers, while the new checker expected catalog QNames.
  The checker and its failure-first regression now use the existing WCS wire contract.
- Final current-source live preflight passes all seven capability observations, authenticated
  forwarding, WFS 2.0.2 readiness and lock/history/PostGIS binding. The diagnostic binary and
  zero-state history remained immutable and the recorded official-suite invocation count is zero.
- `cargo fmt --all -- --check`, workspace all-target/all-feature Clippy with warnings denied, full
  workspace all-feature Debug tests and doc tests, the directly related Release-mode regression and
  the full workspace all-feature Release build pass. PowerShell capability/cardinality/orchestrator
  contract tests pass.
- This Rust change invalidates the preserved Attempt 48 candidate. No official suite, GitHub action,
  signing, deployment or Revision 4 execution ran. The next boundary is a clean local revision and
  one new source-bound candidate; the official seven-suite confirmation still requires separate
  authorization.
- Added a non-numbered single-use optimized-candidate builder. It requires an exact clean commit,
  uses a dedicated target with locked/offline resolution and one Cargo job, verifies the source tree
  before and after the build, records one invocation and cannot invoke an official suite.
- Committed the application/tooling closure as candidate source revision `1cd66c4f75b6f424f881b473c1700d6baa3bd2a4`.
  Its optimized candidate was built exactly once with SHA-256
  `6c498188b5077aaf683052f351289aae0e1f5989f608860ffa90d9e1a123db9c`.
- The Windows Cargo output-name and hard-link handling defects occurred after successful compilation.
  The original build was reused without recompilation, the incorrect intermediate binding was
  preserved, and qualification-only repairs were committed through
  `2d062a4874e4bad2dfd45758d43e098cb7c950b3`.
- Final live preflight against that exact detached binary passes once: seven capability observations,
  authenticated forwarding, WFS 2.0.2 readiness and lock/history/PostGIS binding all pass. Binary
  and zero-state history are immutable, residual candidate process count and secret-value match
  count are zero, and official-suite invocation count remains zero.
- The source/build/preflight relationship is recorded in
  `.runtime/ogc-final-seven-candidate/evidence/final-live-preflight-binding.json`. The official
  seven-suite confirmation was not started and still requires separate authorization.

# 2026-09-20 — final OGC Attempt 49 WFS 1.0 failure and offline closure

- Started the authorized zero-state Attempt 49 exactly once using qualification revision
  `d182e8722f10479d404229106200f0f913e151cb`, candidate source revision
  `1cd66c4f75b6f424f881b473c1700d6baa3bd2a4` and the previously verified candidate SHA-256
  `6c498188b5077aaf683052f351289aae0e1f5989f608860ffa90d9e1a123db9c`.
- Candidate admission, attempt-local PostGIS, authenticated preflight, WFS 2.0.2 readiness and
  lock/history/PostGIS binding passed. WMS 1.1 passed 92/92 and WMS 1.3 passed 231/231, both with
  zero failures and zero skips.
- WFS 1.0 produced 290 total, 273 passed, 14 direct failures, three inherited failures and zero
  skips. The ordered candidate set stopped there; WFS 1.1, WFS 2.0, WMTS 1.0 and WCS 1.0 were not
  invoked. No automatic retry occurred. Attempt 49's filesystem fixture and sanitized evidence
  remain preserved and the attempt is non-resumable. A final Docker inventory found no matching
  Attempt 49 container or volume, so those runtime resources are not claimed as preserved.
- Six direct failures came from default `DescribeFeatureType`: the all-namespace wrapper imported
  SF Curve/Surface properties as GML 3-only `CurvePropertyType`/`SurfacePropertyType` while WFS 1.0
  imports GML 2.1.2. Legacy schema generation now maps those hints to
  `LineStringPropertyType`/`PolygonPropertyType`.
- Eight direct failures came from CDF comparison/null fixtures. Their optional properties have
  `minOccurs=0` but are not nillable, so WFS 1.0 must omit null properties rather than emit
  `xsi:nil`. Explicit nillable output remains unchanged for WFS 2.0.
- Two focused Debug regressions, the existing WFS 1.0 schema test, the existing WFS 2.0 nillable-null
  test, full workspace all-feature Debug and doc tests, all-target/all-feature Clippy with warnings
  denied, five directly related Release tests and a full workspace all-feature Release build pass.
- The source correction invalidates the Attempt 49 binary. No new source-bound official candidate
  was built and no official suite, GitHub operation, signing, deployment or Revision 4 execution was
  repeated. A later official confirmation requires a clean committed revision, a new candidate and
  separate exactly-once approval.

# 2026-09-20 — Attempts 50/51 root-cause closure and bounded continuation

- Attempt 50 built candidate source `b7ee4f716657e377f19c4648353cde2d631a0173` once. Candidate
  SHA-256 `53d40dfd7745f71e4e92313e6437a2a6ee09036d64b1a82c65a2f52c4d2396e8`
  passed WMS 1.1 92/92, WMS 1.3 231/231, WFS 1.0 290/290 and WFS 1.1 99/99.
- The following WFS 2.0 observation was invalidated because the orchestrator supplied the combined
  service catalog to the fixed 183-test WFS 2.0 profile, expanding it to 926 tests. This was a
  suite-input ownership defect, not 38 independent product regressions.
- Attempt 51 proved the focused/combined runtime split through database readiness without rebuilding
  the candidate. It stopped before every official suite because focused WFS preflight still inherited
  a WMS assertion. Qualification revisions `91d283021d794f29d81548ef43e633cc8607111f`
  and `61d12fb29577407863f0aae4061ba864f5225d74` now enforce explicit `wfs20`,
  `wmts10` and `final7` service ownership plus immutable completed-prefix reuse.
- The candidate-set runner now admits Attempt 50's immutable four-suite PASS prefix only after exact
  checkpoint, source, binary, cardinality, authentication and artifact-digest validation. A new
  aggregate will execute only WFS 2.0, WMTS 1.0 and WCS 1.0 and records the reused checkpoint digest.
- PowerShell parsing, candidate-set policy self-test, reusable-prefix evidence test, profile-scope
  test, JSON parsing and diff checks pass. No candidate build, official suite, GitHub operation,
  signing, deployment or Revision 4 execution occurred.

# 2026-09-20 — Attempt 52 WFS lock-expiry failure and offline remediation

- Started the approved suffix confirmation once. Attempt 50's WMS 1.1, WMS 1.3, WFS 1.0 and
  WFS 1.1 PASS directories were revalidated and reused without rebuilding the candidate or repeating
  those suites. Zero-state fixture admission, database readiness, authenticated forwarding,
  WFS 2.0.2 readiness and lock/history/PostGIS binding passed.
- WFS 2.0 ran exactly once and produced 183 total / 182 passed / 1 failed / 0 skipped. The ordered
  suffix stopped immediately; WMTS 1.0 and WCS 1.0 were not invoked and no automatic retry occurred.
  The non-resumable checkpoint, fixture, container, volume and sanitized evidence remain preserved.
- The sole failure expected HTTP 403 after refreshing an expired valid-shaped lock token, but
  authorization resource discovery returned HTTP 400 `InvalidParameterValue`. The parser had
  correctly extracted `LOCKID`; `WfsOwsHandler::lock_token_resource_names` masked the backend's
  missing/expired/foreign token result before the WFS executor could emit `LockHasExpired`.
- ADR 0583 now fixes the public contract: malformed lock input remains HTTP 400, while a syntactically
  valid unavailable owner-bound token fails closed as HTTP 403 `LockHasExpired` without disclosing
  whether it was missing, expired, foreign or unpublished. A failure-first regression reproduced the
  exact 400 response; the corrected regression passes in Debug and Release profiles.
- `cargo fmt --all -- --check`, workspace all-target/all-feature Clippy with warnings denied, the
  full workspace all-feature Debug and doc tests, the focused Release regression and the full
  workspace all-feature Release build pass for the corrected source.
- This Rust source change invalidates the Attempt 50/52 candidate for future official execution.
  Attempt 52 remains failed evidence and is not promoted. No candidate build, official retry,
  GitHub operation, signing, deployment or Revision 4 execution followed the remediation.

# 2026-09-20 — post-Attempt 52 exact-candidate rebinding decision

- Rehashed the preserved candidate binary and build binding and compared their source, source-tree,
  server-source and dependency-lock identities with the remediated clean revision. The candidate and
  binding remain byte-identical to their recorded values and `Cargo.lock` is unchanged.
- The application source is not byte-identical: the WFS authorization correction changes the
  `tastegeo-server` source blob and observable lock-expiry behavior. Therefore Attempt 50's four PASS
  suites cannot be imported into an aggregate for a newly built candidate without violating the
  exact source/binary policy.
- ADR 0584 records the fail-closed decision. The four PASS results remain valid historical evidence
  for their original candidate, while a corrected exact candidate requires a new guarded build and,
  after separate execution approval, one complete seven-suite confirmation.
- The environment contract contains every required variable and all three configured filesystem
  paths exist with the required read/write access. The shared reference server and PostGIS endpoint
  were unreachable during this read-only check; no value or endpoint was printed. This does not
  authorize or start a candidate build or official suite.

# 2026-09-21 — revision-scoped guarded candidate admission

- The build preflight found that the guarded builder's fixed output directory still contains the
  preserved Attempt 50/52 candidate. Its zero-state check would correctly reject a new build, while
  deleting or overwriting that directory would destroy historical evidence.
- Added a failure-first orchestration regression and changed the builder to derive a distinct output
  directory from the complete expected source commit. The relative output identity is included in
  self-test output and the eventual source-bound binding.
- The builder contract and self-test pass with zero-state true, build count one, one Cargo job and
  official-suite invocation count zero. The legacy candidate, binary, binding and Attempt 52 evidence
  remain untouched.
- This is an orchestration-only change. No Rust compilation, candidate build, official suite,
  GitHub operation, signing, deployment or Revision 4 execution occurred.

# 2026-09-21 — source-bound candidate build for revision 8061110

- Revalidated clean HEAD, commit-object existence and a zero-state revision-scoped output before
  consuming the approved build exactly once. The preserved legacy candidate remained untouched.
- The guarded locked/offline Release build ran with one Cargo job and produced one detached candidate
  for source revision `80611105ed20de31a9fb45d413dab787aaaace5b`. Candidate SHA-256 is
  `98bb7c455ada8cd42bfe2a9eb69c7e28f40ca2a6e6107e8a041f39f01ef5f6f5`.
- Independent post-build rehashing confirms source commit/tree, Cargo.lock, binary, stdout/stderr and
  binding digests. Source stayed unchanged, the worktree remained clean and the binding records build
  count one and official-suite invocation count zero.
- No official OGC suite, GitHub operation, signing, deployment or Revision 4 execution ran. The OGC
  gate remains HOLD pending a separately approved zero-state live admission and complete seven-suite
  confirmation for this exact candidate.

# 2026-09-21 — final exact-candidate OGC run and WMTS binding closure

- Consumed the final-run authorization exactly once with candidate source revision
  `80611105ed20de31a9fb45d413dab787aaaace5b`, qualification revision
  `8f30fe172dc59e794498757aa47e4866e69dceb9` and candidate SHA-256
  `98bb7c455ada8cd42bfe2a9eb69c7e28f40ca2a6e6107e8a041f39f01ef5f6f5`. The application was not
  rebuilt and no automatic retry occurred.
- WMS 1.1 passed 92/92, WMS 1.3 passed 231/231, WFS 1.0 passed 290/290, WFS 1.1 passed
  99/99 and WFS 2.0 passed 183/183, all with zero failures and zero skips. The ordered run then
  stopped at WMTS before TEAM Engine execution; WCS was not invoked. The non-resumable failure
  checkpoint and all five immutable PASS directories remain preserved.
- Offline diagnosis found an orchestration-only binding defect. The attempt environment was focused
  on `official-wfs20/data_dir`, while authenticated WMTS supplied `official-combined/data_dir`.
  The console runner ignored explicit data-directory overrides only for authenticated execution, so
  its fail-closed attempt-local equality check rejected the valid suite-scoped input.
- ADR 0586 makes the explicit validated suite directory authoritative for anonymous and authenticated
  execution. A failure-first regression reproduced the disabled override, and console/candidate-set
  self-tests, WMTS admission integration and exact OGC orchestration contracts now pass.
- Reusable-prefix admission now requires an explicit validated count instead of assuming four suites.
  The exact five-suite prefix passes the candidate-set validate-only gate against the unchanged binary
  and current policy with zero builds and zero official invocations. A later separately authorized
  continuation can execute only WMTS 1.0 and WCS 1.0. The unchanged candidate must not be rebuilt and
  the first five official suites must not be repeated.
- No GitHub operation, signing, deployment or Revision 4 execution ran. The exact OGC gate remains
  HOLD until the two remaining suites pass and a seven-suite aggregate is verified.

# 2026-09-21 — Attempt 54 WMTS ImageMosaic connection-reset root cause

- Revalidated the immutable five-suite prefix and executed only WMTS 1.0 once with the unchanged
  revision `8061110` candidate. The official result is preserved as 62 total / 55 pass / 2 direct
  fail / 5 inherited fail / 0 skip. WCS did not run and Attempt 54 is non-resumable.
- The exact failing ImageMosaic tile completes offline in under five seconds and returns a decodable
  256 by 256 PNG. Its 262,488-byte body and SHA-256 match the preserved attempt cache, excluding the
  renderer and raster reader as the stalled boundary.
- The authenticated forwarder had removed the upstream `Content-Length` but set neither an explicit
  downstream length nor chunked transfer encoding. It now preserves bounded known lengths, uses
  explicit chunked transfer for unknown lengths, verifies copied byte count and enforces a separate
  response-size limit.
- The deterministic body self-test and a real loopback upstream/forwarder test pass, including exact
  status, `Content-Length` and body equality. OGC console/exact-v0.1.3 contracts, PowerShell parsing
  and Rust formatting also pass.
- No application runtime source changed, so the candidate remains valid and was not rebuilt. No
  official suite, GitHub operation, signing, deployment or Revision 4 execution followed the local
  remediation. WMTS and WCS require a new separately authorized zero-state continuation.

# 2026-09-21 — final functional completion report consolidation

- Replaced the attempt-heavy historical report with one evidence-backed functional completion
  report that separates completed product behavior from deferred release evidence.
- Preserved WFS 183/183, WMTS 62/62, differential 17/17 and 76/76, security 91/91, Revision 4,
  Windows Service, rollout and recovery results without rerunning any unchanged gate.
- Classified exact-candidate signing, independent audit and production observation as release-stage
  work. They do not reopen the completed core functional profile.

## Rust 1.99.0 compatibility and allocation optimization — 2026-10-08

- Status: DEV_VERIFIED for this local Windows Rust work unit; overall release readiness is unchanged.
- All 29 crates inherit workspace rust-version 1.99.0. Deprecated atomic updates, fixed-size chunk parsing, condition/Result checks, time units and test diagnostics are migrated; async-trait-generated duplicate must_use diagnostics have narrow documented expectations.
- LIKE matching reuses two DP rows. New Unicode/escape/wildcard boundary regression and 320,000 exact old/new comparisons PASS; standalone optimized benchmark median improves 210160us to 141430us (32.7 percent), not whole-server throughput.
- Full Debug884/Release884 PASS, zero failures, existing21 environment-dependent ignores in each mode. Workspace all-target/all-feature Clippy (zero warnings), fmt and workspace Release build PASS. Frozen161 input hashes and19 Release executable hashes verified.
- Evidence: resources/verification/dev-01/tasks/tastedev-geo/rust-1-99-optimization-20261008/{RESULT.md,checkpoint.json}. Existing Docker/toolchain/script edits preserved; Cargo.lock/version unchanged.
- Official OGC, external DB/production, other OS, installer/GUI, packaging/signing/release and commit/push not run. This uncommitted work is not READY_FOR_QA.

## 공용 패키지 저장소 등록 연결 — 2026-10-29

GEO의 별도 Linux postinst 재작성 뒤 공용 Append-PackageRepositoryHook.py를 호출하도록 연결했습니다. DEB 및 그 훅을 재사용하는 RPM에 적용하며 기존 서비스 초기화는 보존합니다. 공용 도구의 격리 스크립트 검사 대상이며 실제 패키지 생성·설치·운영 저장소 변경은 미실행입니다. 사용자용 next.md 25개 언어에 저장소 등록 변경을 추가했습니다. 공용 검증 정본: ../tools/resources/verification/package-repository-20261029/.

## macOS DMG 및 Homebrew 배포 설정 — 2026-10-29

macOS14+ arm64 서버·관리 웹 페이로드 준비와 Homebrew 게시 경로를 공용 도구에 연결했습니다. 기존 tastegeo-v 태그를 보존하며 실제 패키지 생성·설치·게시 검증은 미실행입니다. 사용자 빌드 대기 상태이며 공용 스크립트·모의 검사만 PASS입니다. 정본: ../tools/resources/verification/macos-expanded-20261029/.

## 기존 공개판 macOS 추가 전용 명령 — 2026-10-29

release:macos:check/publish/resume을 연결했습니다. 원본 공개 소스 태그와 Windows/Linux 자산을 고정한 채 macOS DMG/서명 및 Homebrew 게시만 추가합니다. mock54/게시기10·스크립트 문법/무결성 PASS이며 실제 제품 빌드·서명·설치·게시는 사용자 담당으로 미실행입니다. 정본: ../tools/resources/verification/macos-addition-20261029/.

## 2026-10-29 — 패키지 동봉 Node.js 24.22.2 고정

GEO의 Rust 서버 + Next standalone 서비스 구성, 서비스 이름·포트·설정·데이터 경로는 유지한다.
사용자용 Node 선택 화면·nvm 전환·시스템 Node 변경을 추가하지 않았다.
Linux DEB/RPM은 기존 /usr/lib/tastegeo/node/bin/node 동봉 위치를 유지하고,
준비·패키징 입력을 공식 24.22.2 배포본 SHA-256에 고정했다.
Windows의 기존 시스템 Node 의존은 패키지 node/node.exe 24.22.2 동봉·참조로 바꿨다.
macOS의 기존 frontend.nodeVersion=24.22.2 및 SHA 설정은 수정하지 않았다.
공식 ZIP/실행 파일/LICENSE 검증, 실제 Windows 런타임 24.22.2 실행, 손상 캐시 거절,
전역 PATH 보존, 서비스 변경 전 런타임 검사 계약, Bash/PowerShell 구문·공백 검사 통과.
Linux 실런타임 실행·앱 빌드·패키징·서비스 설치·설치본 검증은 실행하지 않았다.
제품 버전·태그 유지. 증거: resources/verification/packaged-node-24.22.2-20261029.
사용자용 next 노트는 기존 25개 언어 절에 병합했다.
후속 전체 제품 점검: macOS 도구가 tar.xz를 받으나 GEO 핀은 tar.gz 해시였음을 확인했다. 공식 24.22.2 SHASUMS에 맞는 tar.xz 해시 1f5ac075...로 정정했다. 버전·구조 변경 및 macOS 빌드 없음. 앞선 'macOS SHA 설정 미수정'은 이 후속 정정 이전 상태다.
> 2026-11-23 SQL View의 `VIEWPARAMS`가 검증식 통과 후 SQL 문장에 직접 치환되는 취약점을 격리 PostGIS에서 재현했다. 기본 검증식이 허용한 조건식으로 정상 1행이 2행이 되었고 다른 시험 테이블 행이 조회되었다. 현재 소스는 문자열 리터럴 안의 값만 안전하게 치환하고 리터럴 밖의 값은 숫자 스칼라로 제한한다. 관련 Rust 검사와 검증 근거는 `resources/verification/sql-injection-audit-20261117/`에 보관한다. 이전의 GeoTools `jsonArrayContains` 함수는 이 Rust 필터 파서에서 지원하지 않는다. 이번 결과는 SQL View 범위에 한정한다.

> 2026-11-23 SQL 주입 경계 후속 검증: 현재 소스로 빌드한 Server와 격리 PostGIS의 실제 HTTP/DB 21조건을 통과했다. WFS의 정상·악성 VIEWPARAMS, CQL·XML 리터럴, 익명 거부와 WMS의 정상 지도·악성 VIEWPARAMS·익명 거부를 확인했다. WMS가 CQL_FILTER/FILTER를 무시하고 무필터 지도를 반환하던 결함은 명시적 예외 XML 반환으로 수정했다. 읽기 전용 DB 역할은 다른 테이블 조회와 쓰기를 거부했다. 현재 설정 GeoServer data_dir의 featuretype.xml 20개에는 SQL View가 없었다. 기존 성공 근거와 운영 데이터는 보존했다. 이 검증은 현재 Native의 격리 환경 범위이며 GeoServer 차등 비교나 운영 배포·설치 인수가 아니다. 결과는 resources/verification/sql-injection-audit-20261117/http-postgis-results.json 및 RESULT.ko.md.

> 2026-12-03 관리 콘솔 보안 업데이트: Next.js 16.2.6 → 16.4.6(16.4.4 이하의 치명적 취약점), React 19.2.6 → 19.2.9, 간접 의존성 zod · source-map-js · sharp · postcss. `npm audit` 0건, 형식 · 린트 · 단위 시험 420개 · 화면 시험 36개 · 격리 운영 빌드 통과(Windows). Linux · macOS 빌드와 설치본은 확인하지 않았다.

> 2026-12-03 서버 · 동봉 런타임 보안 업데이트: rustls 0.23.46, rustls-webpki 0.103.17, webpki-root-certs 1.0.12, url 2.5.9, tokio 1.54.1, parquet 60.2.0, zstd 0.13.4 · 0.14.3, libz-sys 1.1.33, ctutils 0.4.8, rusqlite 0.43(SQLite 3.54 이상)로 갱신했다. 동봉 Node.js는 24.22.3이며 최소 요구 판 24.22.2는 유지했다. `cargo deny`의 취약점 · 안전성 항목은 0건이다. Windows Rust 시험 1,443개, Linux 컴파일과 저장소 · WFS · PostGIS 연결 크레이트 시험이 통과했다. macOS 빌드와 설치본은 확인하지 않았다.
> 남은 항목은 관리 중단 공지 5건(chrono, chrono-tz, chrono-tz-build, rustybuzz, ttf-parser)이며 알려진 취약점이 아니고 고친 판이 없다. 동봉 FreeType · libpng는 이전 판이지만 제품에 포함된 글꼴만 읽으므로 외부 입력 경로가 없어 유지했다. 외부 글꼴 기능을 추가하려면 먼저 갱신해야 한다.
