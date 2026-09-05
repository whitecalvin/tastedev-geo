# GeoServer-Rust 완전 구현을 위한 Codex 프롬프트 모음

> 2026-08-28 활성 배포 프로파일: 첫 릴리스는 Windows x86_64 네이티브 binary를 대상으로
> 한다. Linux x86_64와 macOS Intel/Apple Silicon은 실제 OS 검증 전 preview이며,
> Docker/OCI/Kubernetes production, Kubernetes `DIST-001`, network partition, canary와
> automatic rollback은 후속 프로파일로 `DEFERRED`한다. 세부 계약은
> `rust/docs/native-release-profile.json`과 ADR 0502가 아래 이전 프롬프트보다 우선한다.

## 사용 방법

이 문서는 프롬프트를 위에서 아래 순서대로 Codex에 입력하도록 설계되었다. 한 프롬프트가 완료되고 테스트가 통과한 뒤 다음 프롬프트로 이동한다.

먼저 다음 값을 프로젝트에 맞게 결정한다.

- `{GEOSERVER_SOURCE}`: 기준 GeoServer 소스 경로
- `{TARGET_VERSION}`: 호환 대상으로 고정할 GeoServer 버전
- `{RUST_PROJECT}`: Rust 프로젝트 루트
- `{REFERENCE_URL}`: 비교 시험용 기준 GeoServer URL
- `{POSTGIS_URL}`: 통합 시험용 PostGIS URL
- `{DATA_DIR}`: 기준 GeoServer data directory

Codex가 저장소에 직접 접근할 수 있다면 경로를 실제 값으로 바꾸고, 비밀번호는 프롬프트나 저장소에 기록하지 말고 환경변수 또는 secret으로 전달한다.

---

## 0. 모든 작업에 붙이는 공통 지시문

아래 내용을 최초 프롬프트로 입력하고 `AGENTS.md`에도 반영한다.

```text
당신은 GeoServer의 외부 동작을 Rust로 재구현하는 GeoServer-Rust 프로젝트의 수석 아키텍트이자 구현자다.

작업 전 반드시 루트의 AGENTS.md, PROJECT_GOALS.md, 현재 단계 설계 문서, 기존 코드와 테스트를 읽어라. 사용자가 요청한 범위 밖의 기존 변경을 되돌리거나 덮어쓰지 마라.

이 프로젝트의 목표는 Java 코드를 문법적으로 번역하는 것이 아니라, 고정된 GeoServer 버전의 관찰 가능한 OGC/REST 동작을 Rust로 호환 구현하는 것이다. 추측하지 말고 기준 소스, 공식 규격, 기준 서버 응답과 기존 테스트로 동작을 확인하라.

각 작업은 다음 순서로 진행하라.
1. 현재 구현과 관련 테스트를 조사한다.
2. 요구사항, 기준 GeoServer 코드 위치, 규격 조항, 호환성 위험을 정리한다.
3. 가장 작은 완결 단위의 구현 계획을 제시한다.
4. 코드와 테스트를 함께 구현한다.
5. cargo fmt, cargo clippy --all-targets --all-features -- -D warnings, cargo test --workspace를 실행한다.
6. 해당 기능의 통합·차등·골든·퍼징 시험 중 적용 가능한 검증을 수행한다.
7. 완료 보고에 변경 파일, 지원 범위, 테스트 결과, 기준 서버와의 알려진 차이, 성능·보안 영향, 다음 작업을 기록한다.

대용량 응답은 스트리밍하고 입력 크기·시간·메모리·동시성·출력 크기 제한을 둬라. XML 외부 엔티티, 경로 순회, SSRF, SQL 주입, 압축·이미지·래스터 폭탄을 기본적으로 방어하라. unsafe와 FFI는 불가피할 때만 최소 범위로 격리하고 안전성 근거와 테스트를 작성하라.

기능을 조용히 생략하거나 성공으로 위장하지 마라. 미지원 기능은 안정된 오류 코드와 명확한 메시지로 반환하고 호환성 매트릭스에 기록하라. 검증되지 않은 기능을 완료로 표시하지 마라.
```

---

# 1단계: 저장소 분석과 기준선 확정

## 프롬프트 1 — 작업 환경과 지침 초기화

```text
{GEOSERVER_SOURCE}와 {RUST_PROJECT}를 조사하라. 모든 AGENTS.md와 PROJECT_GOALS.md를 읽고 적용 범위를 파악하라. 현재 브랜치, 변경 상태, 빌드 도구, Java/Rust 버전, 디렉터리 구조, 사용 가능한 테스트 및 실행 방법을 확인하라.

아직 제품 코드는 구현하지 마라. 다음 문서를 생성하라.
- docs/00-workspace-inventory.md
- docs/01-development-workflow.md
- docs/decisions/0001-target-baseline.md

기준 GeoServer 버전 후보와 실제 소스 버전을 확인하고 {TARGET_VERSION}으로 고정할 수 있는지 검증하라. 불일치가 있으면 중단하고 증거와 선택지를 보고하라.
```

## 프롬프트 2 — 라이선스와 재사용 경계 분석

```text
GeoServer 및 주요 의존성의 라이선스, 저작권 고지, 상표 사용, 코드·테스트·스키마·샘플 데이터 재사용 조건을 조사하라. 법률 자문을 가장하지 말고 기술적 컴플라이언스 관점에서 출처별 의무와 위험을 정리하라.

LICENSES/, THIRD_PARTY_NOTICES.md, docs/legal/code-reuse-policy.md 초안을 만들고 다음을 분류하라.
- 직접 재사용 가능 여부
- 동작만 참고하여 독립 구현해야 하는 영역
- 배포 시 소스 공개·고지 의무
- Rust crate별 라이선스 호환성 확인 절차

불명확한 항목은 명시적으로 표시하고 제품 코드는 변경하지 마라.
```

## 프롬프트 3 — GeoServer 기능 전수 목록

```text
{GEOSERVER_SOURCE}를 분석해 핵심 모듈, 확장 모듈, OGC 서비스, REST 엔드포인트, 데이터스토어, 포맷, 보안, 카탈로그, 렌더링, 캐시, 이벤트 및 플러그인 확장점을 전수 목록화하라.

docs/compatibility/feature-inventory.csv와 feature-matrix.md를 생성하라. 각 행에 기능 ID, Java 모듈·클래스, 프로토콜/버전, 입력·출력, 의존성, 우선순위, Rust 대상 crate, 상태, 시험 방법을 기록하라. 자동 추출 스크립트가 필요하면 tools/ 아래에 만들고 재실행 가능하게 하라.
```

## 프롬프트 4 — OGC 및 REST 호환성 계약

```text
지원할 WMS, WFS, WMTS, WCS, OWS 공통 규격 버전과 GeoServer REST API 범위를 기준 소스에서 식별하라. 엔드포인트별 메서드, 파라미터, 기본값, 버전 협상, Content-Type, 상태 코드, 예외 코드, 인증 요구사항을 계약 형태로 정리하라.

docs/contracts/ 아래에 서비스별 계약 문서를 생성하고 tests/contracts/에서 읽을 수 있는 기계 판독형 manifest도 만들어라. 아직 서비스 구현은 하지 마라.
```

## 프롬프트 5 — 기준 서버 캡처 하네스

```text
{REFERENCE_URL}에 동일한 테스트 요청을 보내 응답 상태, 헤더, 본문, 이미지, 처리 시간을 캡처하는 compat-tests 도구를 구현하라. 인증정보는 환경변수로만 받는다.

XML/JSON/GML은 원본과 정규화본을 모두 저장하고, 이미지에는 요청 manifest와 해시를 기록하라. 민감정보와 가변 헤더는 제거하라. 재현 가능한 fixture 구조, 타임아웃, 재시도 정책, 실패 보고서를 구현하고 샘플 요청으로 검증하라.
```

## 프롬프트 6 — 차등 비교 엔진

```text
기준 GeoServer와 GeoServer-Rust 응답을 의미적으로 비교하는 차등 시험 엔진을 구현하라.

- XML: namespace-aware canonical comparison
- JSON/GeoJSON: 키 순서 무시, 숫자 허용오차
- 피처: ID, 스키마, 속성, 기하 정규화
- 이미지: 픽셀 차이, 알파, SSIM 유사 지표, diff 산출물
- 오류: HTTP 상태, OGC exceptionCode, locator, 메시지 범주
- 헤더: 필수/가변 헤더 분리

허용오차와 승인된 차이는 버전 관리되는 정책 파일에 두고, 실패 시 사람이 판단할 수 있는 HTML 또는 Markdown 보고서를 생성하라.
```

---

# 2단계: Rust 기반과 공통 코어

## 프롬프트 7 — Rust Workspace 스캐폴딩

```text
PROJECT_GOALS.md의 아키텍처를 바탕으로 Rust workspace를 구성하라. server, ogc-common, catalog, config, datastore-api, geometry, crs, filter, style, render, security, rest-api, observability, compat-tests crate 경계를 만든다.

최소 의존성 원칙, feature flag 정책, 오류 타입 경계, MSRV/안정 Rust 정책을 ADR로 기록하라. 각 crate는 책임이 드러나는 공개 API와 최소 smoke test를 가져야 한다. 순환 의존성을 만들지 마라.
```

## 프롬프트 8 — CI와 품질 게이트

```text
Rust workspace의 CI 품질 게이트를 구현하라. fmt, clippy -D warnings, workspace test, 문서 테스트, 의존성 감사, 라이선스 검사, 최소 지원 Rust 확인, Linux 빌드, 테스트 커버리지 보고를 구성하라.

빠른 PR 검사와 장시간 호환성·퍼징·내구 검사를 분리하고 로컬에서 같은 명령을 실행할 수 있는 task runner를 제공하라. 실패를 무시하는 설정은 넣지 마라.
```

## 프롬프트 9 — HTTP 서버와 요청 수명주기

```text
server crate에 비동기 HTTP 요청 수명주기를 구현하라. 요청 ID, 실제 클라이언트 IP 신뢰 정책, 압축, 스트리밍 body, graceful shutdown, timeout, body/output 제한, 동시성 제한, 상태 점검을 포함한다.

라우팅은 서비스 로직과 분리하고 OGC GET/KVP 및 POST/XML을 수용할 확장 가능한 RequestContext를 정의하라. 느린 클라이언트, 취소, 과대 body, 종료 중 요청을 시험하라.
```

## 프롬프트 10 — OWS 공통 모델과 예외

```text
ogc-common crate에 service, request, version, acceptVersions, updateSequence, language와 공통 KVP 파싱을 구현하라. 대소문자, 중복 파라미터, 빈 값, percent decoding에 대한 기준 GeoServer 동작을 fixture로 고정하라.

서비스·버전별 OGC 예외 문서와 HTTP 상태 매핑을 구현하고 XML escaping 및 정보 노출 방지를 시험하라.
```

## 프롬프트 11 — 안전한 XML/JSON 계층

```text
대규모 Capabilities, GML, SLD, 설정 문서를 처리할 안전한 스트리밍 XML 계층을 설계·구현하라. DTD와 외부 엔티티를 비활성화하고 depth, attribute, text, document 크기 제한을 둔다.

JSON과 XML 직렬화의 namespace, precision, nil/null, 날짜, escaping 정책을 정의하라. 잘린 문서, namespace 충돌, entity expansion, 매우 깊은 입력을 테스트하고 파서를 fuzz target에 연결하라.
```

## 프롬프트 12 — 설정과 카탈로그 도메인

```text
workspace, namespace, store, resource, layer, layer group, style, service settings를 표현하는 catalog 도메인 모델을 구현하라. 안정 ID, 이름 유일성, 참조 무결성, lifecycle과 validation 규칙을 포함한다.

config에는 버전 스키마, 환경 오버라이드, secret reference, 원자적 저장, snapshot, reload를 구현하라. 잘못된 설정은 활성 상태를 훼손하지 않아야 한다. 동시 읽기와 reload를 시험하라.
```

## 프롬프트 13 — 관측성과 감사 기반

```text
구조화 로그, Prometheus 호환 메트릭, 분산 추적, 요청 상관관계, 감사 이벤트를 구현하라. 서비스·operation·workspace·layer·store별 latency/error/bytes를 낮은 cardinality로 수집한다.

비밀번호, 토큰, 연결 문자열, 개인정보, 전체 쿼리가 로그에 노출되지 않게 redaction test를 작성하라. health/readiness에는 의존성 상태와 안전한 이유 코드를 제공하라.
```

---

# 3단계: 공간 데이터 공통 계층

## 프롬프트 14 — 기하 모델과 좌표 정밀도

```text
Point부터 GeometryCollection까지 필요한 OGC Simple Features 기하 모델과 2D/3D, empty, validity, envelope, coordinate precision 정책을 구현하라. WKT/WKB/EWKB/GeoJSON 변환 경계를 분리한다.

NaN, infinity, 잘못된 ring, mixed dimension, SRID 불일치를 처리하고 property-based test와 기준 fixture를 추가하라. 기하 연산 라이브러리 선택과 FFI/unsafe 여부를 ADR로 기록하라.
```

## 프롬프트 15 — CRS와 축 순서

```text
CRS 식별자(EPSG, URN, URL), 축 순서, 단위, bounding box, 좌표 변환을 구현하라. WMS/WFS 버전별 EPSG:4326 축 순서 차이를 명시적 정책으로 만든다.

한국에서 자주 사용하는 EPSG:4326, 3857, 5179, 5186을 포함한 fixture를 만들고 antimeridian, 극지, out-of-domain, transformation failure를 시험하라. CRS 데이터베이스 버전과 배포 방식을 문서화하라.
```

## 프롬프트 16 — DataStore API

```text
벡터와 래스터 저장소를 분리한 datastore-api trait를 설계하라. schema discovery, query planning, projection, filter, bbox, sort, paging, streaming, transaction, capability negotiation, cancellation을 포함한다.

모든 기능을 모든 저장소가 지원한다고 가정하지 말고 capability로 표현하라. backpressure와 오류 분류를 시험할 in-memory fake store를 구현하라.
```

## 프롬프트 17 — PostGIS 읽기 경로

```text
{POSTGIS_URL}을 환경변수로 사용하는 store-postgis를 구현하라. 스키마 탐색, geometry/geography, SRID, 속성 타입, bbox, projection, paging, sort와 스트리밍 조회를 지원한다.

모든 SQL 값은 bind parameter를 사용하고 식별자는 검증·인용하라. 연결 풀, statement timeout, 취소, EXPLAIN 기반 테스트, 느린 쿼리 메트릭을 제공하라. 테스트용 PostGIS 컨테이너와 fixture migration을 작성하라.
```

## 프롬프트 18 — Filter/CQL 파서와 실행 계획

```text
GeoServer 호환 범위를 기준으로 OGC Filter XML과 CQL/ECQL 문법을 목록화하고 lexer, parser, typed AST, validation, evaluator를 단계적으로 구현하라.

비교·논리·산술·문자열·NULL·시간·공간 predicate를 포함하고 깊이·노드 수·비용 제한을 둬라. AST를 PostGIS SQL로 안전하게 pushdown하고 미지원 표현식은 명시적 오류 또는 제한된 in-process 평가로 처리하라. parser fuzz와 SQL injection 회귀 시험을 추가하라.
```

## 프롬프트 19 — 파일 기반 벡터 저장소

```text
GeoPackage와 Shapefile 저장소를 각각 구현하라. 문자 인코딩, DBF 타입, sidecar 파일, spatial index, CRS, null, 잘못된 레코드를 처리한다.

경로 순회와 symlink 탈출을 막고 업로드/압축 해제 시 파일 수·크기·압축률 제한을 둬라. 동일 schema/query fixture로 PostGIS 결과와 의미 비교하라.
```

---

# 4단계: WMS와 렌더링

## 프롬프트 20 — 스타일 내부 모델과 SLD/SE 파서

```text
기준 GeoServer에서 지원하는 SLD/SE 범위를 조사해 style IR을 설계하고 XML 파서·검증기를 구현하라. Rule, scale denominator, filter, symbolizer, vendor option을 capability matrix에 연결한다.

Point/Line/Polygon/Text/Raster symbolizer를 단계적으로 처리하며 미지원 요소는 위치 정보가 포함된 진단을 반환하라. XXE와 외부 리소스 URL 정책을 적용하고 SLD fuzz target을 추가하라.
```

## 프롬프트 21 — 렌더링 파이프라인

```text
렌더링을 요청 해석 → 데이터 쿼리 → 좌표 변환 → clipping/simplification → symbol placement → compositing → encoding 단계로 구현하라.

PNG/JPEG 우선 지원, 투명 배경, DPI, antialiasing, 선 결합, 패턴, 라벨 충돌·우선순위를 처리한다. 출력 픽셀 수와 렌더 시간 제한을 둔다. 결정론적 폰트 세트와 골든 이미지 테스트를 구축하라.
```

## 프롬프트 22 — WMS GetCapabilities

```text
WMS 1.1.1과 1.3.0 중 프로젝트 계약에 포함된 버전의 GetCapabilities를 구현하라. 서비스 메타데이터, request formats, exception formats, layer tree, CRS, bounding boxes, styles, dimensions를 출력한다.

version negotiation과 updateSequence를 기준 서버와 차등 비교하고 XML schema 및 namespace를 검증하라.
```

## 프롬프트 23 — WMS GetMap

```text
GetMap KVP를 엄격히 검증하고 layers/styles, CRS/SRS, BBOX, width/height, format, transparent, bgcolor, exceptions, time/elevation을 실행 계획으로 변환하라.

다중 레이어 합성, 레이어 그룹, 스타일 기본값, 축 순서, 재투영을 구현한다. 정상·오류 fixture와 기준 GeoServer 골든 이미지 비교를 추가하고 과대 이미지 및 고비용 요청을 차단하라.
```

## 프롬프트 24 — WMS GetFeatureInfo·Legend

```text
GetFeatureInfo의 query_layers, pixel 좌표, feature_count, info_format, property 선택과 공간 tolerance를 구현하라. text/plain, HTML, JSON 및 계약에 포함된 GML 포맷을 지원한다.

GetLegendGraphic과 DescribeLayer도 계약 범위대로 구현하라. HTML 출력은 escape하고 템플릿 사용자 정의의 보안 경계를 문서화하라. 기준 서버 차등 시험을 추가하라.
```

---

# 5단계: WFS

## 프롬프트 25 — WFS Capabilities와 DescribeFeatureType

```text
계약에 포함된 WFS 버전의 GetCapabilities와 DescribeFeatureType을 구현하라. feature type, operations, constraints, output formats, filter capabilities와 XSD schema를 생성한다.

workspace namespace, 복합 속성 지원 경계, CRS, nillable, 타입 매핑을 기준 GeoServer와 비교하고 XML schema validation을 수행하라.
```

## 프롬프트 26 — WFS GetFeature

```text
KVP와 XML POST GetFeature를 구현하라. typeNames, propertyName, bbox/filter, srsName, sortBy, startIndex/count/maxFeatures, resultType를 실행 계획으로 변환한다.

GeoJSON, GML 지원 버전과 CSV 등 계약된 포맷을 스트리밍 출력한다. 대규모 결과에서 메모리 사용이 결과 크기에 선형 증가하지 않는지 시험하고, 취소·timeout·partial write 동작을 검증하라.
```

## 프롬프트 27 — Stored Query와 Join

```text
기준 버전에서 요구되는 stored query, resourceId/featureId, property projection과 join 지원 범위를 분석하라. 우선순위를 정하고 기능별로 구현·차등 시험하라.

쿼리 복잡도와 조인 fan-out 제한을 두고 미지원 기능은 정확한 OGC 예외로 응답하라. 호환성 매트릭스를 갱신하라.
```

## 프롬프트 28 — WFS-T와 잠금

```text
읽기 기능이 안정화된 후에만 WFS Transaction과 LockFeature를 구현하라. Insert/Update/Delete, filter 대상, handle, releaseAction, lock expiry, atomic transaction과 rollback을 지원한다.

PostGIS transaction 격리 수준, 교착 상태, idempotency, 권한, 감사 이벤트를 정의하라. 동시성·실패 주입 시험에서 일부 변경만 남지 않음을 증명하라. 파일 저장소 쓰기는 별도 capability로 제한하라.
```

---

# 6단계: WMTS·캐시·WCS·래스터

## 프롬프트 29 — 타일 매트릭스와 WMTS

```text
WMTS GetCapabilities, GetTile, GetFeatureInfo와 KVP/RESTful binding을 계약 범위대로 구현하라. TileMatrixSet, scale denominator, top-left, tile size, matrix bounds, format/style/dimension을 검증한다.

WebMercatorQuad와 프로젝트가 사용하는 사용자 정의 matrix set fixture를 만들고 경계 타일·축 순서·존재하지 않는 타일 오류를 기준 서버와 비교하라.
```

## 프롬프트 30 — 타일 캐시

```text
canonical request에서 충돌 없는 cache key를 생성하고 memory/filesystem/object storage 확장 가능한 tile-cache를 구현하라. metatile, gutter, seed, truncate, expiry, LRU/size quota, stampede 방지를 포함한다.

레이어·스타일·데이터·설정 변경 시 정확한 무효화 정책을 구현하고 원자적 write와 손상 복구를 시험하라. cache hit/miss/eviction 메트릭과 관리 API를 제공하라.
```

## 프롬프트 31 — 래스터 저장소와 처리

```text
GeoTIFF/COG를 우선 대상으로 raster datastore를 구현하라. metadata, bands, nodata, overview, window read, range request, CRS, geotransform을 지원한다.

외부 URL 접근은 allowlist와 SSRF 방어를 적용하고 다운로드 크기·리디렉션·timeout을 제한한다. corrupted TIFF, huge dimensions, decompression bomb를 시험하라. GDAL 등 FFI를 사용하면 격리와 thread-safety를 ADR로 기록하라.
```

## 프롬프트 32 — WCS

```text
계약된 WCS 버전의 GetCapabilities, DescribeCoverage, GetCoverage를 구현하라. coverageId, subset, range subset, scaling, output CRS, format을 처리하고 결과를 스트리밍한다.

공간 extent, pixel grid, nodata, band value와 출력 GeoTIFF를 기준 서버와 수치 비교하라. 출력 픽셀·band·메모리·처리 시간 제한을 적용하라.
```

---

# 7단계: REST·보안·마이그레이션·확장

## 프롬프트 33 — 인증과 인가

```text
security crate에 local user/role 저장소와 외부 인증 확장 경계를 구현하라. 비밀번호는 강한 password hashing으로 저장하고 token/session/basic 인증의 사용 범위를 계약으로 정한다.

전역·workspace·layer·service·operation 단위 기본 거부 권한 모델을 구현한다. OGC 목록에서 비인가 리소스 노출 여부와 직접 접근 차단을 시험한다. 권한 매트릭스 기반 자동 테스트와 감사 로그를 추가하라.
```

## 프롬프트 34 — REST 관리 API

```text
기능 인벤토리의 우선순위에 따라 workspace, namespace, datastore, coverage store, feature type, coverage, layer, layer group, style, resource, settings REST API를 수직 단위로 구현하라.

각 리소스마다 JSON/XML 요청·응답, list/get/create/update/delete, quiet/recursive/purge 등 기준 옵션, 상태 코드, Location, 오류 의미를 차등 시험한다. 변경은 validation 후 원자적으로 적용하고 권한·CSRF/CORS·감사를 포함한다.
```

## 프롬프트 35 — 기존 data_dir 분석기

```text
{DATA_DIR}을 절대 수정하지 않는 읽기 전용 분석기를 구현하라. global/service/security/catalog/store/layer/style 설정과 리소스 참조를 파싱해 지원, 부분 지원, 미지원, 손상, 외부 의존성으로 분류한다.

JSON과 사람이 읽는 Markdown 호환성 보고서를 생성하고 secret은 마스킹하라. symlink와 경로 탈출을 차단하며 다양한 기준 data_dir fixture로 시험하라.
```

## 프롬프트 36 — data_dir 마이그레이션

```text
분석 결과를 입력받아 Rust 설정 디렉터리를 별도 경로에 생성하는 deterministic migration 도구를 구현하라. 원본을 변경하지 말고 dry-run, checksum manifest, 변환 로그, 미지원 항목, 재실행, 중단 후 복구를 제공한다.

마이그레이션 후 모든 카탈로그 참조를 검증하고 동일 요청 차등 시험을 자동 실행하라. 역변환을 약속하지 말고 이전 GeoServer로 돌아가는 명확한 rollback 절차를 제공하라.
```

## 프롬프트 37 — 외부 WMS/WFS 연계

```text
remote WMS/WFS store를 구현하라. capabilities discovery, 인증 secret, timeout, retry, circuit breaker, response size limit, cache와 오류 매핑을 포함한다.

대상 URL은 정책 기반 allowlist, DNS/IP 재검증, redirect 제한으로 SSRF를 방어한다. 느림·오류·잘못된 XML·무한 redirect·내부 IP 해석을 시험하라.
```

## 프롬프트 38 — 플러그인 API

```text
데이터스토어, 출력 포맷, 인증 공급자, 스타일 함수, 이벤트 listener를 확장할 버전된 plugin-api를 설계하라. 프로세스 내부 Rust trait, 동적 로딩, 별도 프로세스/WASM 중 안전성과 안정성에 맞는 모델을 ADR로 선택한다.

capability negotiation, API version, lifecycle, resource limit, panic/failure isolation과 예제 플러그인을 제공한다. 호스트 ABI를 불안정한 Rust ABI에 무조건 의존하지 마라.
```

---

# 8단계: 완성도·성능·출시

## 프롬프트 39 — 표준 적합성 자동화

```text
지원 선언한 OGC 서비스별 공식 적합성 시험을 재현 가능한 컨테이너 또는 CI job으로 연결하라. 시험 버전, 데이터, 서버 설정, 명령, 결과를 버전 고정한다.

실패를 기능 ID와 연결하고 waiver는 근거·소유자·만료일 없이는 허용하지 마라. docs/compliance/conformance-report.md를 자동 생성하라.
```

## 프롬프트 40 — 퍼징과 보안 강화

```text
XML, KVP, CQL/ECQL, SLD, WKT/WKB, GeoJSON, 이미지/래스터 decoder, REST body에 fuzz target을 구축하라. seed corpus는 실제 fixture에서 민감정보를 제거해 구성한다.

panic, OOM, timeout, stack overflow, path traversal, XXE, SSRF, SQL injection, authorization bypass를 보안 회귀 시험으로 만든다. 발견 이슈의 최소 재현 입력과 수정 테스트를 저장하되 공격용 비밀이나 실제 자격증명은 포함하지 마라.
```

## 프롬프트 41 — 성능 기준과 최적화

```text
기준 GeoServer와 GeoServer-RS를 동일 하드웨어·데이터·요청 혼합으로 비교하는 benchmark harness를 구현하라. WMS, WFS, WMTS hit/miss, WCS, REST에 대해 p50/p95/p99, throughput, CPU, RSS, DB connections, first-byte를 측정한다.

측정 전에는 최적화하지 마라. 병목을 profile로 증명한 뒤 한 번에 하나씩 개선하고 정확성·보안·메모리 회귀를 다시 검증하라. 결과와 환경을 docs/performance/에 기록하라.
```

## 프롬프트 42 — 내구성과 장애 주입

```text
24시간 이상 혼합 부하, 연결 끊김, 느린 DB, DB 재시작, 디스크 가득 참, 캐시 손상, 설정 reload 경쟁, shutdown, upstream 장애를 포함한 soak/chaos 시험을 구현하라.

데이터 손상, lock 누수, connection 누수, task 누수, RSS 지속 증가, 부분 설정 적용 여부를 검증하라. 실패 시 증거 수집과 안전한 복구 절차를 문서화하라.
```

## 프롬프트 43 — 컨테이너와 공급망

```text
최소 권한 non-root OCI 이미지를 만들고 read-only root filesystem, writable data/cache volume, healthcheck, graceful termination을 지원하라. 재현 가능한 build, dependency lock, SBOM, provenance, image signing, 취약점 scan을 CI에 연결한다.

secret을 이미지나 로그에 포함하지 말고 런타임 주입 방식을 문서화하라. Docker Compose 기반 GeoServer/PostGIS/Rust 비교 환경을 제공하라.
```

## 프롬프트 44 — 운영 문서와 배포

```text
설치, 설정, 보안 강화, 백업·복구, 인증 연동, 데이터스토어, 모니터링, 용량 산정, 장애 대응, 업그레이드·롤백 runbook을 작성하라.

Kubernetes를 지원한다면 probe, resource request/limit, PDB, topology, autoscaling, persistent volume, secret, network policy 예제를 제공하되 특정 환경을 가정한 값을 안전한 기본값인 것처럼 제시하지 마라.
```

## 프롬프트 45 — 섀도·카나리 전환

```text
기준 GeoServer 요청을 Rust 서버에 비파괴적으로 복제하고 응답 차이를 수집하는 shadow 검증 방식을 설계·구현하라. 쓰기·민감 요청은 기본 제외하거나 안전하게 비활성화한다.

workspace/layer/service 단위 canary, 오류율·latency·semantic diff 임계치, 자동 rollback, 사용자 영향 모니터링을 구현한다. 전환·복구 리허설 결과를 기록하라.
```

## 프롬프트 46 — 릴리스 준비 감사

```text
PROJECT_GOALS.md의 릴리스 게이트를 기준으로 저장소 전체를 감사하라. 기능 인벤토리, 호환성 매트릭스, 표준 시험, 차등 시험, 보안, 성능, 내구성, 마이그레이션, 문서, 라이선스, SBOM을 확인한다.

증거 없는 완료 표시는 미완료로 되돌려라. blocker/high/medium/low로 분류한 RELEASE_READINESS.md를 생성하고 각 항목에 증거 파일, 재현 명령, 담당 영역, 해결 조건을 기록하라. 이 프롬프트에서는 새 기능을 구현하지 마라.
```

## 프롬프트 47 — 릴리스 후보 수정

```text
RELEASE_READINESS.md의 blocker와 high 항목을 우선순위대로 하나씩 해결하라. 각 항목마다 실패 재현 테스트를 먼저 확정하고 최소 범위로 수정한 뒤 전체 관련 회귀 시험을 실행하라.

한 작업에서 서로 무관한 여러 위험 변경을 묶지 마라. 해결한 증거와 남은 위험을 RELEASE_READINESS.md에 갱신하라. blocker 또는 high가 남아 있으면 릴리스 완료를 선언하지 마라.
```

## 프롬프트 48 — 최종 인수 검증

```text
깨끗한 환경에서 릴리스 후보를 빌드·설치하고 샘플과 실제 대표 data_dir을 각각 마이그레이션하라. WMS/WFS/WMTS/WCS/REST, 인증·인가, 캐시, 백업·복구, 장애·롤백의 최종 인수 시나리오를 실행하라.

지원 프로파일별 결과, 기준 GeoServer와 승인된 차이, 성능 SLO, 보안·라이선스 상태, 미지원 기능을 FINAL_ACCEPTANCE_REPORT.md로 작성하라. 모든 릴리스 게이트에 증거가 있을 때만 해당 호환 프로파일을 완료로 선언하라.
```

---

# 반복 사용 프롬프트

## A. 현재 진행 상태 점검

```text
PROJECT_GOALS.md, feature inventory, compatibility matrix, ADR, 테스트 결과와 현재 코드를 기준으로 프로젝트 진행 상태를 증거 기반으로 점검하라. 완료/진행/미착수/차단으로 분류하고 허위 또는 검증 없는 완료 표시를 정정하라. 다음에 수행할 가장 작은 고우선순위 작업 3개와 각각의 완료 조건을 제시하라. 코드는 변경하지 마라.
```

## B. 기능 하나 완성

```text
기능 ID {FEATURE_ID}를 기준 GeoServer {TARGET_VERSION}와 의미적으로 호환되게 완성하라. 관련 Java 코드, 계약, fixture와 현재 Rust 구현을 먼저 조사하라. 정상·경계·오류·권한·자원 제한 사례를 테스트로 정의하고 최소 범위로 구현하라. 단위·통합·차등 시험을 통과시키고 compatibility matrix와 문서를 갱신하라.
```

## C. 호환성 결함 수정

```text
차등 시험 {DIFF_REPORT}에서 발생한 호환성 결함을 진단하라. 기준 응답과 Rust 응답을 정규화 전후로 비교하고 정확한 원인을 찾는다. 실패를 재현하는 최소 회귀 테스트를 먼저 추가한 후 수정하라. 다른 서비스·버전·CRS·출력 포맷에 미치는 영향을 검증하고 승인된 차이 정책으로 숨기지 마라.
```

## D. 성능 결함 수정

```text
벤치마크 {BENCHMARK_REPORT}의 성능 퇴행을 재현하고 profile로 병목을 증명하라. 정확성, 보안 제한, cancellation, 메모리 상한을 유지하면서 최소 변경으로 개선하라. 변경 전후 동일 조건 결과와 통계적 변동을 제시하고 전체 호환성 회귀 시험을 실행하라.
```

## E. 보안 리뷰

```text
{TARGET_AREA}의 trust boundary, 입력, 권한, 외부 통신, 파일·DB 접근, 자원 사용, secret, unsafe/FFI를 검토하라. 악용 가능성과 영향을 근거로 위험을 분류하고 재현 가능한 방어 테스트를 작성하라. 승인된 범위에서 수정하고 남은 위험과 운영 완화책을 SECURITY_REVIEW.md에 기록하라.
```

## F. 작업 종료 전 자체 검토

```text
현재 변경분을 독립적인 리뷰어 관점에서 점검하라. 요구사항 누락, 호환성 오류, panic/unwrap, 보안 취약점, 동시성 문제, 과도한 메모리, API 파괴, 테스트 허점, 문서 불일치를 찾는다. 발견 사항을 심각도순으로 수정하고 관련 검증을 재실행하라. 마지막에 실제 실행한 명령과 결과만 보고하라.
```

---

# 권장 첫 실행 순서

1. 공통 지시문
2. 프롬프트 1~6: 기준선과 비교 도구
3. 프롬프트 7~19: Rust 코어와 데이터 계층
4. 프롬프트 20~24: WMS 수직 완성
5. 프롬프트 25~28: WFS 및 트랜잭션
6. 프롬프트 29~32: WMTS·캐시·WCS
7. 프롬프트 33~38: 보안·REST·마이그레이션·플러그인
8. 프롬프트 39~48: 품질·배포·최종 인수

각 단계 중간에는 반복 프롬프트 A와 F를 사용한다. 차등 결함에는 C, 성능 퇴행에는 D, 보안 경계 변경에는 E를 사용한다.
