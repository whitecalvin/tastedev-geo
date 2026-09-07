# TasteGeo 핵심 기능 최종 완료 보고서

문서 기준일: 2026-09-08 (Asia/Seoul)
제품명: TasteGeo  
라이선스: GPL-2.0-or-later  
저작권: Copyright (c) 2026 GXSOFT Co., Ltd.

## 1. 판정

TasteGeo의 `core-required-functional` 프로파일은 **완료(PASS)**로 판정한다.

- 알려진 blocker/high 제품 결함: **0건**
- 미해결 핵심 기능 관측: **0건**
- WFS 2.0.2 full-applicability: **183/183 PASS**
- WMTS 1.0 full-applicability: **62/62 PASS**
- 기준 GeoServer 차등 검증: **17/17 case, 76/76 요청 PASS**
- 자동 보안 검증: **91/91 PASS**
- 전체 Rust 품질 게이트: **PASS**

이 판정은 핵심 기능 정확성과 제품 검증에 한정된다. Linux preview Revision 4 내구시험은
86,400초를 완료했지만 `release_evidence=false`다. 서명, production 검증과 외부 감사가
완료되지 않았으므로 **최종 출시 승인은 HOLD**다.

WMTS 전체 62-test는 Attempt 39의 새 zero-state 격리 fixture에서 공식 TEAM Engine
suite를 정확히 1회 실행해 **62 total / 62 pass / 0 fail / 0 skip**으로 확인했다.
EARL 결과도 60/60 PASS이며 source, dependency lock, admitted data, native binary, harness,
pinned runner source와 runner artifact binding이 실행 전후 일치한다. 이 결과는 로컬
기능 적합성 증거이며 독립 서명된 출시 증거를 의미하지 않는다.

## 2. 검증 범위

다음 항목을 핵심 기능 완료 범위로 검증했다.

- 공통 HTTP/OWS 요청, 오류, 제한, 취소 및 관측성
- WMS 핵심 지도·범례·FeatureInfo·Capabilities
- WFS 1.x/2.0.2 읽기, 필터, join, WFS-T, locking, stored query 및 feature versioning
- WMTS Capabilities, GetTile, FeatureInfo, matrix limit, dimension 및 타일 캐시
- WCS 핵심 coverage 조회와 GeoTIFF 출력
- 핵심 REST 관리 API와 원자적 catalog/config 갱신
- PostGIS, GeoPackage, Shapefile 및 GeoTIFF/COG 저장소 핵심 경로
- 인증·인가, XXE, SSRF, 경로 탈출, SQL 주입, 자원 제한 및 decoder 경계

GeoServer의 모든 community/extension 모듈과 전체 REST vocabulary는 이 최초 핵심
프로파일에 포함하지 않는다.

## 3. WFS 공식 기능 결과

### Attempt 28

- optimized candidate 빌드: 정확히 1회 시도
- 결과: Windows 가상 메모리 부족으로 candidate 생성 전 중단
- fixture/preflight/공식 suite: 실행 0회
- 분류: **fixture 또는 실행 환경 결함**
- 제품 결함 증거: 없음
- 보존 증거: `.runtime/wfs20-cite-attempt-28/`

Attempt 28은 동일 승인으로 재실행하지 않았다.

### 최종 후속 Attempt 31

- optimized candidate 빌드: 정확히 1회 (`CARGO_BUILD_JOBS=1`)
- zero-state fixture: 정확히 1회 생성
- Docker runtime binding 및 PostgreSQL final-generation readiness: PASS
- authenticated preflight 및 WFS 2.0.2 readiness: PASS
- digest-bound ETS v3 공식 suite: 정확히 1회 실행
- 결과: **183 total / 183 pass / 0 fail / 0 skip**
- source/binary/harness binding: PASS
- 실행 전후 source와 binary 불변성: PASS

Attempt 31을 최종 WFS 2.0.2 로컬 기능 증거로 채택한다. 해당 관측은 독립 서명된
출시 증거가 아니므로 `release_eligible=false`를 유지한다.

## 4. 수정한 주요 제품 결함

### WFS 상태 전이와 원자성

- Delete·Replace·stored-query Lock 사이의 retired fixture 재사용 lifecycle 수정
- retired feature 재활성화 시 `previousRid` 및 version 상태 전이 수정
- `LAST/PREVIOUS/NEXT` 이력 탐색 의미와 durable history 복구 검증
- mixed feature type cleanup Insert 원자성 수정
- lock migration과 durable lock/history/PostGIS binding 검증

### PostGIS 취소와 복구

- PostgreSQL backend에 늦게 도착한 `CancelRequest`가 후속 쿼리를 취소할 수 있던 경쟁
  조건을 재현했다.
- 일반 읽기와 join에 정책 제한된 요청별 연결을 적용했다.
- 취소·제한 스트림이 terminal state까지 정리된 뒤 오류를 노출하도록 수정했다.
- 반복 취소 후 equality, bbox 및 spatial query 복구를 검증했다.

### WMTS 호환성

- 범위 밖 tile matrix 오류 응답이 기준 GeoServer/GWC의 `text/xml` 대신
  `application/xml`을 반환하던 결함을 실패 테스트로 고정했다.
- early parse 및 operation-level WMTS 예외 응답을 최소 수정했다.
- 수정 후 DIFF-014 status, media type, OGC 오류 본문 의미가 모두 정확히 일치했다.
- Attempt 36에서 관측한 unsupported AcceptFormats 미디어, update sequence `0`, 단일 sample
  dimension 및 누락된 dimensioned-layer limits 원인을 수정하고 회귀 테스트로 고정했다.

모든 제품 수정은 분석 → 실패 테스트 → 최소 수정 → 회귀 검증 순서로 수행했다.

### WMTS Attempt 32 추가 관측

- current-source optimized build: 정확히 1회, PASS
- source/binary/harness binding: PASS
- zero-state fixture start: 정확히 1회 시도, Docker network admission 실패
- authenticated preflight: 0회
- 공식 WMTS suite: 0회
- 최신 완료 공식 결과: Attempt 9의 **62 total / 58 pass / 0 fail / 4 skip**
- 분류: fixture 또는 실행 환경 결함
- 자동 재실행: 없음

### WMTS Attempt 36 공식 관측

- pinned WMTS/TEAM Engine source identity: PASS
- runner archive materialization: 정확히 1회, 5/5 digest 및 manifest PASS
- optimized candidate build·zero-state fixture·authenticated preflight: 각각 정확히 1회, PASS
- 공식 WMTS suite: 정확히 1회
- 결과: **62 total / 53 pass / 1 direct fail / 4 inherited fail / 4 skip**
- source/binary/harness/artifact binding: PASS
- 자동 재실행: 없음, 모든 격리 리소스와 비식별 증거 보존
- 네 근본 원인 수정 후 Rust fmt, clippy, workspace test 및 doc test: PASS

### 최종 후속 WMTS Attempt 39

- 검증된 atomic prebuild binding 사용: PASS
- optimized candidate 빌드: 정확히 1회 (`CARGO_BUILD_JOBS=1`)
- zero-state 격리 fixture: 정확히 1회 생성
- authenticated preflight와 WMTS dimension/limit readiness: PASS
- pinned 공식 WMTS 1.0 TEAM Engine suite: 정확히 1회 실행
- 결과: **62 total / 62 pass / 0 fail / 0 inherited fail / 0 not tested / 0 skip**
- EARL 결과: **60 total / 60 pass / 0 fail / 0 skip**
- source/binary/harness/runner/artifact binding: PASS
- 실행 전후 source, admitted data와 binary 불변성: PASS
- persisted evidence 비밀 패턴 검사: 0건
- 자동 재실행: 없음

Attempt 39를 최종 WMTS 1.0 로컬 기능 증거로 채택하며 이전 58-pass/4-skip 결과를
대체한다. 해당 관측은 독립 서명된 출시 증거가 아니므로 `release_eligible=false`를
유지한다.

## 5. 제품 결함과 분리한 항목

| 항목 | 분류 | 판정 |
|---|---|---|
| ETS RFC3339 whole-second 파싱 | ETS/harness 결함 | digest-bound 최소 패치로 고정 |
| ETS LockFeature 응답 노드 처리 | ETS/harness 결함 | digest-bound 최소 패치로 고정 |
| 일반 data_dir의 CITE 전용 레이어 부재 | fixture 선택 불일치 | Attempt 31 격리 fixture에서 PASS |
| Attempt 28 가상 메모리 부족 | 실행 환경 결함 | 제품 결함 아님 |
| 최초 differential DIFF-001 orchestration 중단 | 일시적 실행 환경 문제 | 단독 13/13 PASS, 나머지 case 순차 PASS |

cardinality, applicability 또는 허용 기준은 완화하지 않았다.

## 6. 전체 검증 결과

| 검증 | 결과 |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| workspace/all-target/all-feature Clippy `-D warnings` | PASS |
| workspace all-feature tests | PASS |
| workspace doc tests | PASS |
| 자동 OGC case | 10/10 PASS |
| 공식 WFS 2.0.2 full-applicability | 183/183 PASS |
| 공식 WMTS 1.0 full-applicability | 62/62 PASS |
| differential compatibility | 17/17 case, 76/76 요청 PASS |
| 자동 보안 case | 91/91 PASS |
| known differences | pending 0, resolved 2 |
| 기존 data_dir import/analysis/migration/rollback | PASS |
| PostGIS 외부 통합 | 6/6 PASS |
| 기존 GeoPackage 읽기 전용 통합 | PASS |
| 실제 Shapefile fixture | PASS |
| legacy WFS geometry | PASS |
| admitted WMTS 범례·타일 렌더링 | PASS |

## 7. 핵심 기능 상태

| 기능 | 상태 | 비고 |
|---|---|---|
| 공통 OWS/HTTP | 완료 | 제한·취소·오류·관측성 포함 |
| WMS | 완료 | 핵심 프로파일 로컬 검증 |
| WFS | 완료 | WFS 2.0.2 full applicability 183/183 |
| WMTS | 완료 | full applicability 62/62, EARL 60/60 PASS |
| WCS | 완료 | 핵심 coverage 프로파일 검증 |
| REST | 부분 지원 | 핵심 관리 API 완료, 전체 GeoServer vocabulary는 후속 범위 |
| PostGIS | 완료 | 읽기·트랜잭션 rollback·취소·복구 검증 |
| GeoPackage | 완료 | 실제 기존 파일 읽기 전용 검증 |
| Shapefile | 완료 | 실제 fixture 검증 |
| GeoTIFF/COG | 완료 | 핵심 raster 경로 검증 |
| 보안 | 완료 | 로컬 자동화 범위 91/91 |
| Plugin API | 완료 | 버전·capability 기반 핵심 계약 |

## 8. 소스 및 증거 상태

- 기능 및 Revision 4 기준 Git HEAD: `bcc16f250544236ac8d7a84e46e843674f7e8fad`
- 해당 revision은 Revision 4 시작과 종료 시 clean source였고 `origin/main`과 일치했다.
- main-only 통합 기준: `c4a04da72347fed4a23107f5f5b2396888cdac27`; 요청 revision `3660a13`과
  tree digest가 동일하며 기능 빌드 입력 변경은 없다.
- WFS Attempt 31, WMTS Attempt 39 및 Revision 4는 각 실행의 source/binary/harness 또는
  qualification binding에 별도로 고정되어 있다.
- 이 보고서와 상태 문서 갱신은 증거 수집 이후의 문서 변경이며 Candidate bytes를 변경하지 않는다.

주요 증거:

- `docs/core-functional-verification.json`
- `docs/feature-inventory.json`
- `docs/ogc-conformance-matrix.json`
- `docs/security-attack-matrix.json`
- `.runtime/wfs20-cite-attempt-31/candidate/evidence/official-attempt31-observation.json`
- `.runtime/wfs20-cite-attempt-31/candidate/evidence/source-binary-binding.json`
- `.runtime/wfs20-cite-attempt-32/candidate/evidence/official-attempt32-admission-failure.json`
- `.runtime/wfs20-cite-attempt-33/candidate/evidence/official-attempt33-fixture-failure.json`
- `.runtime/wfs20-cite-attempt-34/candidate/evidence/official-attempt34-preflight-failure.json`
- `.runtime/wfs20-cite-attempt-35/candidate/evidence/official-attempt35-runner-archive-failure.json`
- `.runtime/wfs20-cite-attempt-36/candidate/evidence/official-attempt36-result.json`
- `.runtime/wfs20-cite-attempt-36/candidate/evidence/source-binary-harness-artifact-binding.json`
- `.runtime/wfs20-cite-attempt-39/candidate/evidence/official-attempt39-result.json`
- `.runtime/wfs20-cite-attempt-39/candidate/evidence/source-binary-harness-artifact-binding.json`
- `.runtime/wfs20-cite-attempt-39/candidate/evidence/runner-source-manifest.preserved.json`
- `.runtime/wfs20-cite-attempt-39/candidate/evidence/runner-artifact-manifest.preserved.json`
- `.runtime/ogc-cite-observation-wmts10-a36-r1/execution-manifest.json`
- `.runtime/ogc-cite-observation-wmts10-a39-r1/execution-manifest.json`
- `.runtime/ogc-cite-observation-wmts10-a39-r1/earl-results.rdf`
- `.runtime/ogc-cite-observation-wfs20-a31-r1/execution-manifest.json`
- `docs/evidence/revision4-linux-preview-bcc16f2-attempt2.json`
- `docs/adr/0552-wfs202-cite-attempt31.md`
- `docs/adr/0553-wmts-exception-media-parity.md`
- `docs/adr/0554-external-core-fixture-integration-audit.md`
- `docs/adr/0555-core-functional-profile-completion.md`
- `docs/adr/0560-wmts-attempt36-official-failure-remediation.md`
- `docs/adr/0563-wmts-cite-atomic-data-admission.md`
- `docs/adr/0564-wmts10-attempt39-zero-skip-conformance.md`
- `docs/adr/0565-revision4-linux-preview-endurance.md`

### Revision 4 Linux preview 내구시험

- zero-state Attempt 2: 정확히 1회 실행, 자동 재실행·resume·checkpoint 결합 없음
- 실행 시간: **86,400/86,400초**
- 요청: **306,396 pairs**, reference/candidate 각각 306,396 requests
- workload: WMS, WFS, WMTS, WCS 각각 **76,599 pairs**
- 오류: reference **0**, candidate **0**
- Candidate 시작: **1회**, readiness 보존: **PASS**
- 가용 메모리: 시작 13,736 MiB, 최소 11,317 MiB, 종료 11,327 MiB; 요구조건 보존
- source, candidate binary, bounded qualification, boot identity와 최종 summary/checkpoint binding: **PASS**
- 원격 verifier와 재다운로드한 19파일 immutable bundle 독립 검증: **PASS**
- 증거 상태: Linux x86_64 preview, `release_evidence=false`

## 9. 연기된 release gate

다음 항목은 기능 완료 이후의 별도 출시·운영 작업이다.

- 공식 독립 attestation 및 서명
- independently hosted manual release assembly; GitHub Actions is disabled
- hosted coverage fuzz (`FUZZ-002`) independent signature; the manual Ubuntu 3-target campaign passed
- production runtime/OCI 검증
- 다중 노드·failure domain·partition·자동 rollback (`DIST-001`)
- 독립 FFI 감사 (`FFI-001`)
- production shadow/canary/rollout 및 migration·backup·restore
- Revision 4 결과의 독립 attestation과 release-profile 승인
- immutable artifact bundle과 최종 release acceptance binding

위 항목은 이번 기능 완료 작업에서 실행하지 않았다.

## 10. 최종 결론

TasteGeo의 첫 `core-required-functional` 프로파일은 검증된 범위에서 기능 완료다.
알려진 blocker/high 제품 결함과 미해결 기능 관측은 없다.

다만 독립 서명, production 검증과 외부 감사가 남아 있다. Revision 4 Linux preview 실행은
완료됐지만 서명된 release evidence로 승격되지 않았다. 따라서 판정은 다음과 같다.

- **핵심 기능 구현:** PASS / 완료
- **제품 버그 제거 목표:** PASS / 완료
- **WFS 전체 183-test 공식 검증:** PASS / 183 pass, 0 fail, 0 skip
- **WMTS 전체 62-test 공식 검증:** PASS / 62 pass, 0 fail, 0 skip
- **Revision 4 86,400초 기능 내구시험:** PASS / Linux preview, release evidence 아님
- **최종 출시 승인:** HOLD / 후속 release gate 필요
