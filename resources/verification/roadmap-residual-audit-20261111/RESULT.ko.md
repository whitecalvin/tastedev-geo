# 기존 목표·로드맵 잔여 기록의 현재 소스 대조

기준: 현재 HEAD `4d4a46e45d78eb8487b383769b3f01bea1b924c9`(사용자 릴리스 준비0.3.0), 기능 구현 커밋 `dcba5fdc`, 고정 GeoServer 3.1.0-SNAPSHOT / 43aad8a81dec0d5376ad58f7929b3cac60a7dbbb.

이번 작업은 조사와 상태 정정만 수행했다. 제품 구현·기존 데이터 변경·서버/브라우저 실행·패키지·설치·운영 배포·버전/태그·커밋/푸시는 수행하지 않았다. 기존43개 finding의 ID와 완료 조건은 그대로다.221개 조사 항목과 생성 백로그335개는 미구현 기능 수가 아니다.

## 확정된 실제 미구현 — 기존4개 항목 안의 기능

| 기존 ID | 현재 미구현 | 확정 방법 |
|---|---|---|
| C-I18N-COVERAGE | Admin 지원 언어 번역 누락 | read-only strict checker exit1 |
| B-RASTER-METADATA-RESAMPLING-PROFILES | GeoTIFF 회전·사용자 정의 CRS·내장 팔레트 해석 | current-source control-flow inspection; no new runtime comparison claimed |
| D-RASTER-SOURCE-LIFECYCLE | 로컬 래스터 교체 시 이전 스키마·새 파일 결합 차단 | current-source control-flow inspection; not a newly executed replacement reproduction |
| C-LOCAL-VECTOR-ADMIN-WORKFLOW | 기준 서버가 내보낸 빈 레이어 역전 경계값 가져오기 | retained observed import failure plus unchanged rejecting source path |

### C-I18N-COVERAGE

현재 추출1953키에서 영어184개, 나머지23번역 카탈로그 각각187개가 없다. 원문 한국어는 별도 카탈로그 없이 사용한다.

근거: apps/admin/scripts/i18n-check.mjs, apps/admin/lib/i18n/messages/en.json, resources/verification/roadmap-residual-audit-20261111/i18n-current.json

### B-RASTER-METADATA-RESAMPLING-PROFILES

GeoTIFF 생성자는 PixelScale/Tiepoint만 요구하고 ModelTransformation 경로가 없다. CRS는 inline EPSG 키만 읽어 사용자 정의 GeoKeys를 구성하지 않는다. Palette를 단일 밴드 인덱스로 취급하고 TIFF ColorMap을 읽는 경로가 없다. 기존 PixelIsPoint/Area·창 읽기·SLD ColorMap 완료는 유지한다.

근거: crates/tastegeo-store-geotiff/src/lib.rs, crates/tastegeo-store-geotiff/src/world.rs

### D-RASTER-SOURCE-LIFECYCLE

Source::Local은 보관한 경로를 다시 열며 원본 identity 검증이 없다. coverage_types는 기존 schema를 반환하고 validate_remote는 HTTP만 검사한다. Server 파일 해시/타일 revision은 조립·reload 때 계산하므로 기존 열린 로컬 reader를 요청별로 보호하지 못한다. COG HTTP validator 보호와 기존 reload/타일 무효화는 이미 구현되어 있다.

근거: crates/tastegeo-store-geotiff/src/lib.rs, crates/tastegeo-server/src/lib.rs

### C-LOCAL-VECTOR-ADMIN-WORKFLOW

기존 GeoServer 빈 테이블 경계(0,-1)의 import 실패가 기록돼 있다. 현재도 valid_catalog_bounds는 min<=max를 요구하고 parsed_bounds가 이를 그대로 적용한다. 빈 레이어 전용 변환/정규화 경로가 없다. 정상 유효 경계의 등록·발행·편집·복구가 미구현이라는 뜻은 아니다.

근거: crates/tastegeo-catalog/src/lib.rs, resources/verification/file-primary-native29dc-20261102/fixture-corrections.json

TIFF와 로컬 래스터는 현재 제어 흐름에서 필요한 처리 경로가 없음을 확인한 정적 판정이다. 새 실제 GeoServer 차등 실행이나 새 원본 교체 장애를 재현했다고 주장하지 않는다. 빈 경계값은 보존된 실제 실패와 현재 동일 거부 경로를 대조했다. 번역 검사는 현재 소스에서 읽기 전용 strict 검사를1회 실행했다. 구현에는 착수하지 않았다.

## 완료된 것으로 바로잡은 기존 기록

- GeoPackage·Shapefile 쓰기/원래 키 결과/롤백/중단 복구: 현재 backend·Server·REST·Admin 경로와 지원 Point 실제 업무 영수증이 있다. 예전 CURRENT의 “Shapefile 쓰기 미구현”, “Server 미연결” 등은 이후 구현에 의해 대체된 설명이다. C-LOCAL-VECTOR-WRITE-PROFILES는 지원 범위 구현으로 정정했다.
- 로컬 벡터 묶음 복구: SQLite 세대/명세/트랜잭션·hot journal/WAL 보호 및 Shapefile 혼합 파일 복구/외부 변경 차단이 구현돼 있다. D-LOCAL-VECTOR-BUNDLE-RECOVERY의 “분석 필요”를 지원 범위 구현으로 정정했다.
- DBF 문자셋·시간대, 정수 폭, 열 순서·geometry 스키마, GML 이름 상속, Unicode 복합키, FIX 삭제행 오연결·남은3개 예외 차이: 후속 구현과 생산 범위 영수증을 유지하며 다시 미구현으로 세지 않는다.
- 이번에 완료한 다중 DB 복구·TIFF 창 I/O·COG HTTP 설정/인증3항목은 구현 완료를 유지한다. 명시적 SDK/cache=true 거부와 안전성 차이는 승인된 지원 경계이며 새 미구현으로 추가하지 않았다.

## 구현은 있으나 전체 비교·인수가 부족한 기록

B-WFS-LEGACY-PAYLOAD-PARITY, B-OWS-DATA-MEDIA-PROFILES, B-POSTGIS-COLLATION-PARITY, B-POSTGIS-TYPE-DISCOVERY-PROFILES, B-LOCAL-VECTOR-QUERY-PROFILES, B-LOCAL-VECTOR-TYPES-ENCODINGS, C-ADMIN-RASTER-WORKFLOW, C-REST-GLOBAL-LAYER-MUTATIONS의8개 기록은 기존 기능이 존재하며 넓은 프로필 동등성/통합 검증이 남아 있다. 이것만으로 새 미구현이라고 확정하지 않는다. partial 선언이나 후보 입력 무효화만으로 implementation-gap으로 집계하던 생성 보고의 분류를 이번 감사 정본에 맞췄다.

기존43개 기록의 대조 분류는 지원 범위 구현28, 최근 요청 범위 완료3, 프로필 검증 부족7, 검증만 대기1, 실제 미구현 포함4다. 이 수치는 조사 기록 분류이며 기능 개수·완성률이나 전체 제품 인수를 뜻하지 않는다. 기존 extension/community 조사·공식 QA·설치 인수의 증거 공백을 자동으로 기능 부재 또는 합격으로 바꾸지 않는다.

## 근거의 유효성·제한

- finding-evidence-checks.json:43개 기존 항목의 소스 경로,28개 영수증의 존재/해시 및 입력·출력 대조. 매핑 소스와 영수증 자체가 사라진 항목은 없다. 입력이 바뀐 과거 후보의 수만 개 출력은 다시 현 후보 합격으로 승격하지 않았고 재해시를 중단/생략했다.
- retained-qualifications.json: 후속 실제 업무/복구/타입 영수증10개와 연결된 원시 출력·해시 고정 실행 파일을 확인했다. 이전 두 build-gate 별칭(integration-native-build-gate.json, release-build-gate.json)은 후속 빌드 기록으로 교체돼 과거 참조 해시와 다르다. 그 두 참조는 과거 빌드의 유효한 현 영수증으로 쓰지 않는다. 대응 보존 실행 파일 해시와 실제 업무 원시 결과는 별도로 일치한다. 오래된 영수증을 수정하지 않았다.
- current-release-binding.json: dcba5fdc 뒤 사용자 릴리스 준비4d4a46e4는 Cargo/package 버전 입력4개를 바꿨다. 제품 기능 소스는 그대로지만 바이너리/전체 후보가 동일하다고 주장할 수 없다. 이번에는0.3.0 런타임·설치를 재검증하지 않았다.
- 상태 도구 변경 범위는 보고 분류뿐이다. tools/test_product_roadmap.py32개 검사 통과. 번역 검사 exit1은 확정 누락의 근거로 보존했다. 앱/전체 Rust 재빌드는 수행하지 않았다.

## 전체 기존 기록 대조표

| 기존 ID | 감사 분류 | 원래 상태 → 정정 상태 |
|---|---|---|
| A-CREDENTIAL-INTEGRITY | implemented-supported-scope | implemented-scoped-dev-verified → implemented-scoped-dev-verified |
| A-CATALOG-SECURITY-BOUNDARY | implemented-supported-scope | implemented-scoped-dev-verified → implemented-scoped-dev-verified |
| C-I18N-COVERAGE | confirmed-unimplemented | confirmed-baseline-gap → confirmed-baseline-gap |
| A-CATALOG-VISIBILITY-MODES | implemented-supported-scope | implemented-scoped-dev-verified → implemented-scoped-dev-verified |
| A-REQUEST-RESOURCE-BOUNDS | implemented-supported-scope | implemented-scoped-dev-verified → implemented-scoped-dev-verified |
| A-RESPONSE-RESOURCE-BOUNDS | implemented-supported-scope | implemented-scoped-dev-verified → implemented-scoped-dev-verified |
| A-OWS-KVP-NORMALIZATION | implemented-supported-scope | implemented-scoped-dev-verified → implemented-scoped-dev-verified |
| A-OWS-SERVICE-VALIDATION | implemented-supported-scope | implemented-scoped-dev-verified → implemented-scoped-dev-verified |
| A-OWS-VERSION-NEGOTIATION | implemented-supported-scope | implemented-scoped-dev-verified → implemented-scoped-dev-verified |
| A-OWS-EXCEPTION-CONTRACT | implemented-supported-scope | implemented-scoped-dev-verified → implemented-scoped-dev-verified |
| A-REFERENCE3-REVALIDATION | implemented-supported-scope | implemented-scoped-dev-verified → implemented-scoped-dev-verified |
| A-OWS-CONFIGURED-VERSIONS | implemented-supported-scope | implemented-scoped-dev-verified → implemented-scoped-dev-verified |
| A-OWS-EXCEPTION-PROFILES | implemented-supported-scope | implemented-scoped → implemented-scoped |
| A-OWS-WORKSPACE-SERVICES | implemented-supported-scope | implemented-scoped-dev-verified → implemented-scoped-dev-verified |
| A-WFS-GLOBAL-SERVICE-LEVELS | implemented-supported-scope | implemented-scoped → implemented-scoped |
| A-WFS-LEGACY-WRITE-PROFILES | implemented-supported-scope | implemented-scoped → implemented-scoped |
| A-WFS-ROUTED-WRITE-PROFILES | implemented-supported-scope | implemented-scoped → implemented-scoped |
| B-WFS-LEGACY-PAYLOAD-PARITY | implemented-unqualified-profiles | partial → partial |
| D-MULTI-BACKEND-EDIT-RECOVERY | completed-requested-scope | implemented-scoped-dev-verified → implemented-scoped-dev-verified |
| B-OWS-DATA-MEDIA-PROFILES | implemented-unqualified-profiles | needs-analysis → verification_pending |
| C-ADMIN-CONNECTION-DELETE | implemented-supported-scope | implemented-scoped → implemented-scoped |
| A-POSTGIS-PRIMARY-KEY-DISCOVERY | implemented-supported-scope | implemented-scoped → implemented-scoped |
| A-POSTGIS-CONNECTION-LIFECYCLE | implemented-supported-scope | implemented-scoped → implemented-scoped |
| B-POSTGIS-COMPOSITE-FIDS | implemented-supported-scope | implemented-scoped-dev-verified → implemented-scoped-dev-verified |
| B-POSTGIS-COLLATION-PARITY | verification-only | verification_pending → verification_pending |
| B-POSTGIS-TYPE-DISCOVERY-PROFILES | implemented-unqualified-profiles | partial → partial |
| A-GEOTIFF-PIXEL-ANCHOR | implemented-supported-scope | implemented-scoped → implemented-scoped |
| A-COG-SOURCE-IDENTITY | implemented-supported-scope | implemented-scoped → implemented-scoped |
| B-RASTER-METADATA-RESAMPLING-PROFILES | confirmed-unimplemented | needs-analysis → confirmed-implementation-gap |
| B-RASTER-WINDOW-IO-PROFILES | completed-requested-scope | implemented-scoped-dev-verified → implemented-scoped-dev-verified |
| E-COG-SETTINGS-AUTH-PROFILES | completed-requested-scope | implemented-scoped-dev-verified → implemented-scoped-dev-verified |
| C-ADMIN-RASTER-WORKFLOW | implemented-unqualified-profiles | needs-analysis → verification_pending |
| D-RASTER-SOURCE-LIFECYCLE | confirmed-unimplemented | needs-analysis → confirmed-implementation-gap |
| A-FILE-PRIMARY-KEY-VISIBILITY | implemented-supported-scope | implemented-scoped → implemented-scoped |
| A-LOCAL-VECTOR-SOURCE-LIFECYCLE | implemented-supported-scope | implemented-scoped → implemented-scoped |
| B-LOCAL-VECTOR-QUERY-PROFILES | implemented-unqualified-profiles | partial → partial |
| B-LOCAL-VECTOR-TYPES-ENCODINGS | implemented-unqualified-profiles | partial → partial |
| C-LOCAL-VECTOR-WRITE-PROFILES | implemented-supported-scope | partial → implemented-scoped |
| C-LOCAL-VECTOR-ADMIN-WORKFLOW | confirmed-unimplemented | needs-analysis → partial |
| D-LOCAL-VECTOR-BUNDLE-RECOVERY | implemented-supported-scope | needs-analysis → implemented-scoped |
| C-REST-GLOBAL-LAYER-MUTATIONS | implemented-unqualified-profiles | partial → partial |
| B-WFS-FID-LITERAL-MATCHING | implemented-supported-scope | implemented-scoped-dev-verified → implemented-scoped-dev-verified |
| B-POSTGIS-UNICODE-IDENTIFIERS | implemented-supported-scope | implemented-scoped-dev-verified → implemented-scoped-dev-verified |

이번 감사는 종료한다. 실제 미구현4개 그룹은 원래 항목 안에서 확정했으며 신규 ID·업무 범위·자동 구현·다음 목표를 만들지 않았다. 전체 미구현이0이라는 선언은 근거가 없으므로 하지 않는다. 상세 해시와 판정은 audit.json을 따른다.
