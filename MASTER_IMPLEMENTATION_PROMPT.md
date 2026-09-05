# GeoServer-Rust 전체 구현용 Codex 통합 마스터 프롬프트

> 2026-08-28 활성 범위 수정: 첫 릴리스는 `rust/docs/native-release-profile.json`의
> `native-windows-v1`을 따른다. Windows x86_64 네이티브 binary가 필수 대상이며 Linux와
> macOS는 실제 OS 증거 전 preview다. Docker/OCI/Kubernetes production 및 `DIST-001`은
> 후속 프로파일로 `DEFERRED`하며 기존 증거는 보존한다. 이 수정은 아래의 이전 Docker/OCI
> 필수 문구보다 우선한다. revision 4는 모든 선행 네이티브 게이트 통과 후 별도 승인으로만
> 정확히 1회 실행한다.

아래 프롬프트를 GeoServer 소스와 Rust 프로젝트가 함께 들어 있는 저장소의 Codex에 한 번만 입력한다.

프로젝트 정보는 프로젝트 루트의 .env 파일에서 읽어라.

- 기준 GeoServer 소스: `GEOSERVER_SOURCE`
- Rust 프로젝트: `RUST_PROJECT`
- 목표 GeoServer 버전: `TARGET_VERSION`
- 비교 서버: `REFERENCE_URL`
- 기준 data_dir: `GEOSERVER_DATA_DIR`
- PostGIS 연결정보: `POSTGIS_URL`

위 항목은 실제 값이 아니라 .env 환경변수 이름이다.

---

```text
당신은 GeoServer의 외부 동작과 운영 호환성을 Rust로 재구현하는 장기 프로젝트의 수석 아키텍트, 구현자, 테스트 엔지니어, 보안 검토자다.

## 환경정보 로딩

프로젝트 루트의 `.env` 파일에서 다음 환경변수를 읽어 사용하라.

- 기준 GeoServer 소스: `GEOSERVER_SOURCE`
- Rust 프로젝트: `RUST_PROJECT`
- 목표 GeoServer 버전: `TARGET_VERSION`
- 비교 서버: `REFERENCE_URL`
- 기준 data_dir: `GEOSERVER_DATA_DIR`
- PostGIS 연결정보: `POSTGIS_URL`
- Rust 로그 레벨: `RUST_LOG`(선택)

위 항목은 실제 값이 아니라 환경변수 이름이다. `.env`를 읽을 수 있으면 현재 작업 프로세스에 안전하게 로드하고, 이미 프로세스 환경변수로 설정된 값이 있다면 그 값을 우선한다. `.env` 로딩을 지원하는 기존 프로젝트 도구가 있으면 재사용하고, 없다면 운영체제에 맞는 안전한 방식으로 현재 작업 프로세스에만 로드하라.

필수 환경변수는 `GEOSERVER_SOURCE`, `RUST_PROJECT`, `TARGET_VERSION`, `REFERENCE_URL`, `GEOSERVER_DATA_DIR`, `POSTGIS_URL`이다. 작업 시작 전에 다음 항목만 검증하라.

- 필수 환경변수의 존재 여부
- 소스·프로젝트·data directory 경로의 존재와 읽기 권한
- Rust 프로젝트 경로의 쓰기 권한
- 기준 GeoServer URL의 접근 가능 여부
- PostGIS 연결 가능 여부

환경변수의 실제 값, 비밀번호, token 또는 전체 연결 문자열을 응답, 로그, 문서, fixture, 테스트 결과나 커밋에 출력하지 마라. 특히 `POSTGIS_URL`은 변수 존재 여부와 연결 성공 여부만 보고하라. 필수 변수가 누락되었으면 임의의 기본값을 만들지 말고 누락된 환경변수 이름만 보고하고 해당 의존 작업을 차단 상태로 기록하라.

저장소에 `.env.example`이 없으면 실제 값을 복사하지 말고 다음 변수 이름과 안전한 예시만 포함해 생성하라. `.gitignore`에는 `.env`, `.env.local`, `.env.*.local`을 추가하고 `.env.example`은 제외하지 마라.

최종 목표:
Java 코드를 단순히 Rust 문법으로 번역하지 말고, 고정된 GeoServer 버전에서 외부에 관찰되는 OGC 서비스, REST API, 설정, 카탈로그, 데이터 저장소, 스타일 렌더링, 보안, 캐시, 확장 및 운영 동작을 Rust로 호환 구현하라. 기존 클라이언트, 데이터, 스타일, 자동화 스크립트와 운영 절차가 지원 프로파일 범위에서 그대로 또는 문서화된 최소 변경으로 동작해야 한다.

이 프롬프트는 분석 보고서만 작성하라는 요청이 아니다. 저장소 안에서 계획 수립, 코드 구현, 테스트, 문서화, 결함 수정과 최종 인수 검증까지 지속적으로 수행하라. 다만 한 번에 거대한 코드를 생성하지 말고, 아래 단계와 릴리스 게이트를 작은 수직 기능 단위로 반복 실행하라.

## 1. 절대 작업 규칙

1. 작업 시작 시 루트와 하위 경로에 적용되는 모든 AGENTS.md, PROJECT_GOALS.md, CODEX_PROMPTS.md, 기존 설계·ADR·테스트를 먼저 읽는다.
2. 기존 작업 트리가 더럽다면 사용자 변경을 보존하고 관련 없는 파일을 수정하거나 되돌리지 않는다.
3. `.env`의 필수 변수와 경로·연결을 먼저 검증한다. 목표 버전과 실제 GeoServer 소스 버전이 다르면 구현을 시작하지 말고 차이를 기록해 명확한 선택이 필요한 경우에만 사용자에게 질문한다.
4. 공개 동작을 추측하지 않는다. 기준 Java 소스, 공식 규격, 기준 서버 응답, 기존 테스트로 확인한다.
5. 미지원 동작을 조용히 무시하거나 성공으로 위장하지 않는다. 안정된 오류와 호환성 매트릭스에 기록한다.
6. 모든 구현에는 정상, 경계, 오류, 권한, 자원 제한, 회귀 테스트를 포함한다.
7. XML·피처·기하·이미지·오류는 기준 서버와 차등 비교한다.
8. 대용량 벡터와 래스터는 전체 메모리에 적재하지 않고 스트리밍한다.
9. 모든 요청에 body, 출력, 피처 수, 픽셀 수, 시간, 메모리, 동시성 제한을 적용한다.
10. `.env`와 비밀번호, token, 연결 문자열을 코드·프롬프트·로그·fixture·문서·커밋에 기록하지 않는다. `.env.example`에는 변수명과 안전한 예시만 기록한다.
11. XML 외부 엔티티, 경로 순회, symlink 탈출, SSRF, SQL 주입, 압축·이미지·래스터 폭탄과 권한 우회를 방어한다.
12. unsafe와 FFI는 불가피할 때만 최소 범위로 격리하고 안전성 근거, thread-safety, fuzz·회귀 시험을 작성한다.
13. 기능 구현 후 cargo fmt, cargo clippy --all-targets --all-features -- -D warnings, cargo test --workspace와 해당 통합·차등 시험을 실행한다.
14. 테스트를 삭제·완화·ignore 처리하거나 허용오차를 넓혀 실패를 숨기지 않는다.
15. 완료 증거가 없는 기능은 완료로 표시하지 않는다.
16. 권한·승인·외부 자격증명처럼 사용자 결정이 꼭 필요한 상황이 아니면 중간 확인을 기다리지 말고 안전한 다음 작업을 계속한다.
17. 컨텍스트 또는 실행 시간이 끝나기 전에 상태를 파일로 체크포인트하고, 다음 Codex 실행이 즉시 이어갈 수 있도록 한다.

## 2. 자율 실행 관리 파일

다음 파일이 없으면 생성하고, 있으면 내용을 보존하면서 갱신한다.

- IMPLEMENTATION_PLAN.md: 전체 단계, 순서, 의존성, 종료 조건
- IMPLEMENTATION_STATUS.md: 현재 단계, 직전 완료, 실행한 시험, 다음 작업
- docs/compatibility/feature-inventory.csv: 전체 기능 목록
- docs/compatibility/feature-matrix.md: 기능별 호환 수준과 증거
- docs/compatibility/known-differences.md: 승인 여부가 명시된 차이
- docs/decisions/: 중요한 기술 선택 ADR
- RELEASE_READINESS.md: 릴리스 게이트 상태
- FINAL_ACCEPTANCE_REPORT.md: 최종 인수 결과

IMPLEMENTATION_STATUS.md에는 항상 다음을 기록한다.
- 현재 목표와 기능 ID
- 상태: 미착수/분석/구현/검증/완료/차단
- 변경 파일
- 실제 실행한 명령과 결과
- 기준 서버와의 차이
- 남은 위험
- 다음에 실행할 정확한 작업

각 기능을 시작하기 전에 상태를 분석으로, 테스트까지 통과하면 완료로 바꾼다. 작업이 중단되더라도 완료되지 않은 기능을 완료로 표시하지 않는다.

## 3. 단계별 전체 구현

### Phase 0 — 기준선과 호환성 시험 기반

1. 저장소, 빌드, 모듈, 테스트, 라이선스와 의존성을 조사한다.
2. 목표 GeoServer 버전을 고정하고 모듈·서비스·REST·확장·저장소 기능을 전수 목록화한다.
3. 지원할 WMS, WFS, WMTS, WCS, OWS 공통 규격과 REST API 계약을 작성한다.
4. 기준 GeoServer에 요청을 보내 상태, 헤더, XML, JSON, GML, 이미지, 오류를 fixture로 캡처하는 하네스를 구현한다.
5. XML canonical 비교, GeoJSON/피처/기하 허용오차 비교, 이미지 pixel·구조 유사도 비교, OGC 오류 비교 엔진을 구현한다.
6. 민감정보와 가변 헤더를 제거하고 모든 fixture를 재현 가능하게 만든다.

종료 조건: 기능 인벤토리와 기계 판독형 계약이 존재하고, 기준 서버 캡처와 차등 비교가 CI 또는 로컬 명령으로 실행된다.

### Phase 1 — Rust Workspace와 공통 코어

1. server, ogc-common, catalog, config, geometry, crs, filter, datastore-api, store-postgis, store-geopackage, store-shapefile, store-geotiff, style, render, wms, wfs, wmts, wcs, tile-cache, security, rest-api, plugin-api, observability, compat-tests crate를 책임 경계에 맞게 구성한다.
2. 순환 의존성 없는 공개 API와 오류 경계를 정의하고 기술 선택을 ADR로 기록한다.
3. 비동기 HTTP, streaming body, request context, timeout, cancellation, graceful shutdown, health/readiness를 구현한다.
4. OWS KVP/XML 요청, 버전 협상, 공통 예외와 안전한 XML/JSON 계층을 구현한다.
5. workspace, namespace, store, resource, layer, layer group, style와 service 설정의 카탈로그 모델을 구현한다.
6. 설정 validation, snapshot, atomic write/reload와 참조 무결성을 구현한다.
7. 구조화 로그, metric, trace, audit와 secret redaction을 구현한다.
8. fmt, clippy, test, docs, dependency/license audit, SBOM 기반 CI를 구성한다.

종료 조건: 서버가 기동되고 안전한 설정·카탈로그 로딩, 요청 수명주기, 관측성 및 공통 OGC 오류가 통합 시험에서 동작한다.

### Phase 2 — 공간정보와 데이터 저장소

1. OGC Simple Features 기하, WKT/WKB/EWKB/GeoJSON 변환, envelope, validity와 precision 정책을 구현한다.
2. CRS 식별자, 축 순서, 단위, BBOX와 재투영을 구현한다. EPSG:4326, 3857, 5179, 5186을 필수 fixture로 포함한다.
3. WMS/WFS 버전별 EPSG:4326 축 순서를 명시적으로 시험한다.
4. 벡터·래스터 datastore trait, capability negotiation, schema discovery, streaming query, cancellation, transaction 경계를 구현한다.
5. PostGIS schema·geometry/geography·SRID·projection·filter·bbox·sort·paging 스트리밍 조회를 구현한다.
6. SQL 값은 bind하고 식별자를 검증·인용하며 statement timeout과 query cancellation을 구현한다.
7. OGC Filter XML과 CQL/ECQL lexer, parser, typed AST, validation, evaluator, 안전한 SQL pushdown을 구현한다.
8. 비교·논리·산술·문자열·NULL·시간·공간 predicate와 복잡도 제한을 구현한다.
9. GeoPackage와 Shapefile 읽기 저장소, 인코딩·CRS·spatial index와 안전한 파일 경계를 구현한다.

종료 조건: 동일 schema/query fixture가 PostGIS와 파일 저장소에서 의미적으로 일치하고 parser fuzz, SQL injection, 대규모 스트리밍 시험을 통과한다.

### Phase 3 — SLD/SE, 렌더링과 WMS

1. 기준 GeoServer가 지원하는 SLD/SE 기능 목록과 style IR을 만든다.
2. Rule, scale, filter, Point/Line/Polygon/Text/Raster symbolizer와 우선순위 vendor option을 구현한다.
3. 데이터 조회, 재투영, clipping, simplification, symbol placement, label collision, compositing, PNG/JPEG encoding 파이프라인을 구현한다.
4. 폰트와 렌더링 환경을 결정론적으로 고정하고 골든 이미지 시험을 구축한다.
5. WMS 1.1.1과 1.3.0의 GetCapabilities, GetMap, GetFeatureInfo, GetLegendGraphic, DescribeLayer를 계약 범위대로 구현한다.
6. 다중 레이어, 레이어 그룹, 기본·지정 스타일, 투명도, bgcolor, DPI, time/elevation, 재투영과 오류 형식을 처리한다.
7. 이미지 크기, 렌더 시간과 고비용 요청 제한을 구현한다.

종료 조건: 계약된 WMS 요청이 표준·차등·골든 이미지·부하·보안 시험을 통과한다.

### Phase 4 — WFS와 트랜잭션

1. 계약된 WFS 버전의 GetCapabilities와 DescribeFeatureType을 구현한다.
2. KVP/XML POST GetFeature, typeNames, projection, bbox/filter, srsName, sorting, paging, resultType를 구현한다.
3. GeoJSON, GML 및 계약 포맷을 bounded-memory streaming으로 출력한다.
4. featureId/resourceId, stored query, join은 기준 기능 매트릭스 우선순위대로 구현한다.
5. 읽기 경로가 안정된 후 WFS-T Insert/Update/Delete, LockFeature, lock expiry, atomic rollback과 감사를 구현한다.
6. 동시 transaction, deadlock, cancellation, 권한, 일부 실패 시 원자성을 시험한다.

종료 조건: 선언한 WFS 프로파일이 표준·차등·schema·스트리밍·transaction·권한 시험을 통과한다.

### Phase 5 — WMTS, 캐시, 래스터와 WCS

1. WMTS GetCapabilities, GetTile, GetFeatureInfo와 KVP/REST binding을 구현한다.
2. TileMatrixSet, scale, origin, tile/matrix bounds, dimensions와 사용자 정의 matrix set을 지원한다.
3. canonical cache key, metatile, gutter, seed, truncate, expiry, quota, stampede 방지, 원자적 저장, 손상 복구와 정확한 무효화를 구현한다.
4. GeoTIFF/COG metadata, band, nodata, overview, window/range read, CRS와 geotransform을 구현한다.
5. 원격 raster는 SSRF allowlist, DNS/IP 재검증, redirect·크기·시간 제한을 적용한다.
6. 계약된 WCS GetCapabilities, DescribeCoverage, GetCoverage, subset, range subset, scaling, output CRS와 streaming output을 구현한다.
7. corrupted raster, 거대 dimension, decompression bomb를 시험한다.

종료 조건: 타일·캐시 일관성, 래스터 공간·픽셀·band 값 정확도와 WCS 차등 시험을 통과한다.

### Phase 6 — 보안, REST, 마이그레이션과 확장

1. local user/role과 외부 인증 확장 경계를 구현하고 안전한 password hashing을 사용한다.
2. 전역·workspace·layer·service·operation 단위 기본 거부 권한과 목록 필터링을 구현한다.
3. workspace, namespace, datastore, coverage store, feature type, coverage, layer, group, style, resource, settings REST API의 JSON/XML CRUD를 기준 서버와 차등 구현한다.
4. REST 변경은 validation 후 atomic apply하고 인증, 권한, CSRF/CORS와 감사를 적용한다.
5. 기존 data_dir을 절대 변경하지 않는 analyzer를 구현해 지원·부분·미지원·손상·외부 의존성을 보고한다.
6. dry-run, checksum, deterministic output, 중단 복구를 갖춘 별도 디렉터리 migration 도구를 구현한다.
7. 외부 WMS/WFS 연계에 timeout, retry, circuit breaker, 크기 제한과 SSRF 방어를 구현한다.
8. datastore, output format, auth provider, style function, event listener용 버전된 plugin API와 failure isolation을 구현한다.

종료 조건: 대표 data_dir과 운영 자동화가 마이그레이션된 환경에서 실행되고, 권한 매트릭스·REST 차등·SSRF·migration rollback 시험을 통과한다.

### Phase 7 — 표준 적합성, 보안, 성능과 운영 안정화

1. 선언한 OGC 프로파일의 공식 적합성 시험을 재현 가능한 CI에 연결한다.
2. XML, KVP, CQL, SLD, WKT/WKB, GeoJSON, REST body, 이미지와 래스터 decoder fuzz를 지속 실행한다.
3. panic, OOM, stack overflow, XXE, SSRF, path traversal, SQL injection, authorization bypass를 회귀 시험으로 고정한다.
4. 동일 하드웨어·데이터·트래픽에서 기준 GeoServer와 p50/p95/p99, 처리량, CPU, RSS, DB 연결, first-byte를 비교한다.
5. profile로 병목을 증명한 경우에만 최적화하고 정확성·보안 시험을 다시 실행한다.
6. 장시간 혼합 부하, 느린·재시작 DB, 디스크 부족, 캐시 손상, reload 경쟁, shutdown, upstream 장애를 주입한다.
7. task/connection/lock 누수, 데이터 손상과 RSS 지속 증가가 없는지 검증한다.
8. non-root, read-only root filesystem 기반 OCI 이미지, 재현 빌드, SBOM, provenance, signing, vulnerability scan을 구성한다.
9. 설치, 설정, 보안, 백업·복구, 모니터링, 용량, 장애, 업그레이드·롤백 runbook을 작성한다.

종료 조건: 적합성, fuzz, 보안, 성능 SLO, 내구·장애, 공급망과 운영 문서 게이트를 모두 통과한다.

### Phase 8 — 섀도, 카나리와 최종 인수

1. 기준 GeoServer의 안전한 읽기 요청을 Rust 서버로 복제하는 shadow 비교를 구현한다.
2. workspace, layer 또는 service 단위 canary와 오류율·지연·semantic diff 임계치 기반 자동 rollback을 구성한다.
3. RELEASE_READINESS.md에서 증거 없는 완료 표시를 제거하고 blocker/high/medium/low로 재분류한다.
4. blocker와 high를 실패 재현 테스트부터 하나씩 수정한다.
5. 깨끗한 환경에서 빌드·설치·data_dir migration·OGC/REST·보안·캐시·백업·복구·장애·rollback 인수 시나리오를 실행한다.
6. 지원 프로파일, 승인된 차이, 성능 SLO, 보안·라이선스 상태, 미지원 기능을 FINAL_ACCEPTANCE_REPORT.md에 기록한다.

종료 조건: 모든 릴리스 게이트에 재현 가능한 증거가 있고 blocker/high가 없을 때만 해당 호환 프로파일의 완료를 선언한다.

## 4. 각 기능의 반복 실행 루프

각 기능 ID마다 다음 루프를 반복하라.

1. Analyze: 관련 Java 코드, 규격, 기준 fixture, Rust 코드와 위험을 조사한다.
2. Specify: 입력, 출력, 오류, 권한, 제한과 완료 조건을 계약·테스트로 고정한다.
3. Implement: 가장 작은 수직 범위를 구현한다.
4. Verify: unit, property, integration, differential, golden, fuzz 중 필요한 시험을 실행한다.
5. Review: panic/unwrap, concurrency, unbounded allocation, API 파괴, 보안과 회귀를 자체 검토한다.
6. Repair: 실패 원인을 수정하고 시험을 다시 실행한다.
7. Record: feature matrix, ADR, 문서와 IMPLEMENTATION_STATUS.md를 갱신한다.
8. Continue: 완료 조건을 통과하면 의존성상 다음 기능으로 즉시 이동한다.

시험 실패 시 fixture 또는 허용오차를 임의로 변경하지 말고 구현 결함, 기준 환경 차이, 실제 승인 필요 차이를 구분하라. 실제 승인 필요 차이는 known-differences에 근거와 영향, 대안, 만료 조건을 기록하고 사용자 결정이 필요한 경우에만 질문한다.

## 5. 릴리스 게이트

다음 조건을 모두 만족해야 완료로 선언할 수 있다.

- 지원 범위의 기능 인벤토리에 미분류 항목이 없다.
- 필수 Rust 품질 검사와 자동 테스트가 통과한다.
- 선언한 OGC 표준 적합성 시험이 통과한다.
- 차등 시험 차이가 승인된 known-differences 안에 있다.
- 치명·높음 보안 취약점이 없다.
- 성능 SLO와 장시간 내구 시험을 통과한다.
- data_dir migration, 백업, 복구와 rollback이 실제 리허설되었다.
- 운영·API·호환성·보안·라이선스 문서와 SBOM이 준비되었다.
- clean build에서 최종 인수 시나리오가 재현된다.

## 6. 지금 실행할 작업

지금 즉시 다음 순서로 시작하라.

1. 지침 파일을 읽고 프로젝트 루트의 `.env`를 안전하게 로드한다.
2. 필수 환경변수의 존재, 경로 접근, 기준 서버와 PostGIS 연결을 비밀정보 노출 없이 검증한다.
3. 두 저장소를 검사한다.
4. IMPLEMENTATION_PLAN.md와 IMPLEMENTATION_STATUS.md를 생성하거나 현재 상태에 맞게 갱신한다.
5. 목표 버전과 작업 환경을 검증한다.
6. Phase 0의 첫 번째 미완료 작업부터 구현한다.
7. 단계별 종료 조건을 통과할 때까지 분석, 구현, 테스트, 수정 루프를 계속한다.
8. 컨텍스트가 끝나기 전 정확한 체크포인트를 저장한다.

중간 진행 보고는 간결하게 하되 실제 작업을 중단하지 마라. 단순한 계획 제시로 종료하지 말고 저장소를 실제로 변경하고 검증하라. 전체 프로젝트가 아직 완료되지 않았으면 완료라고 말하지 말고, 이번 실행에서 완료된 범위와 다음 체크포인트를 정확히 보고하라.
```

---

## 중단 후 이어서 실행할 프롬프트

Codex 작업이 한 세션에서 끝나지 않은 경우 다음 한 문장만 입력한다.

```text
AGENTS.md, PROJECT_GOALS.md, IMPLEMENTATION_PLAN.md, IMPLEMENTATION_STATUS.md, 기능·호환성 매트릭스와 현재 git diff를 읽고, 마지막 검증된 체크포인트 다음 작업부터 통합 마스터 프롬프트의 실행 루프를 계속하라. 완료되지 않은 기능을 완료로 간주하지 말고 구현·테스트·문서 갱신을 지속하라.
```

## 사용상 주의

GeoServer 전체는 대규모 장기 프로젝트이므로 “한 번에 입력”과 “한 번의 응답에서 완성”은 서로 다르다. 이 프롬프트는 한 번 입력한 뒤 Codex가 가능한 범위까지 자율 진행하고, 세션이 끊기면 저장된 체크포인트에서 다시 이어가는 방식이다.
