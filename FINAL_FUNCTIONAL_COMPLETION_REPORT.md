# TasteGeo 핵심 기능 최종 완료 보고서

문서 기준일: 2026-09-21 (Asia/Seoul)

제품명: TasteGeo

라이선스: GPL-2.0-or-later

저작권: Copyright (c) 2026 GXSOFT Co., Ltd.

## 1. 최종 판정

TasteGeo의 첫 `core-required-functional` 프로파일은 **기능 완료(PASS)**다.

| 판정 항목 | 결과 |
|---|---:|
| 알려진 blocker/high 제품 결함 | 0건 |
| 미해결 핵심 기능 관측 | 0건 |
| WFS 2.0.2 full-applicability | 183/183 PASS |
| WMTS 1.0 full-applicability | 62/62 PASS |
| 기준 GeoServer 차등 검증 | 17/17 case, 76/76 request PASS |
| 자동 보안 검증 | 91/91 PASS |
| Revision 4 Linux preview 내구시험 | 86,400초, 오류 0 |
| Windows Service 로컬 qualification | PASS |
| 로컬 rollout·rollback | PASS |
| 로컬 migration·backup·restore | PASS |

이 판정은 제품 기능과 로컬 운영 동작에 대한 완료 판정이다. 독립 서명, 외부 감사,
production 관측 및 최종 acceptance binding은 제품 기능 구현과 분리된 **출시 단계**로
유지한다. 따라서 기능은 완료지만 최종 출시 승인은 아직 HOLD다.

## 2. 완료 범위

다음 핵심 기능을 구현하고 검증했다.

- 공통 HTTP/OWS 요청 문맥, 버전 협상, 오류 모델, 제한, 취소 및 관측성
- WMS Capabilities, GetMap, GetFeatureInfo, Legend 및 DescribeLayer 핵심 경로
- WFS 1.x/2.0.2 읽기, 필터, 공간·시간 비교, join, WFS-T, locking, stored query 및
  feature versioning
- `previousRid`, `LAST/PREVIOUS/NEXT`, retired feature 상태 전이 및 durable history 복구
- WMTS Capabilities, GetTile, FeatureInfo, matrix limit, version/section/update-sequence,
  sample dimension 및 타일 캐시
- WCS 핵심 coverage 조회, 부분 영역 처리와 GeoTIFF 출력
- 핵심 REST 관리 API와 validation 후 원자적 catalog/config 갱신
- PostGIS, GeoPackage, Shapefile, GeoTIFF/COG 핵심 저장소 경로
- 기본 거부 인증·인가, XXE, SSRF, 경로 탈출, SQL 주입, decoder 및 자원 제한 방어
- Windows/Linux native package 실행, Windows Service, graceful shutdown과 상태 복구

GeoServer의 모든 community/extension 모듈 및 전체 REST vocabulary는 첫 핵심 프로파일에
포함하지 않는다. 이는 미완성 결함이 아니라 명시적으로 분리한 후속 확장 범위다.

## 3. 기능 검증 결과

### WFS

- 공식 WFS 2.0.2 suite: **183 total / 183 pass / 0 fail / 0 skip**
- authenticated preflight, PostGIS binding, transaction, lock 및 durable history: PASS
- 재시작 후 history 복구와 version navigation: PASS
- WFS 1.0/1.1과 GML 세대별 schema/null 직렬화 회귀: PASS

### WMTS

- 공식 WMTS 1.0 suite: **62 total / 62 pass / 0 fail / 0 skip**
- EARL: **60 total / 60 pass / 0 fail / 0 skip**
- sample dimension, matrix limits, alternate style, legend 및 raster/vector tile decoding: PASS
- source, binary, harness, runner artifact 및 admitted data binding: PASS

### WCS

- WCS 핵심 coverage 기능과 오류 경계: PASS
- 기준 GeoServer 차등 비교 및 WMS/WFS/WMTS/WCS 혼합 Revision 4 workload: 오류 0
- 최신 exact candidate에 대한 독립 공식 WCS suite 재결합은 출시 evidence 단계로 분리한다.
  이것은 미해결 제품 기능으로 계산하지 않는다.

### 차등·보안·데이터 저장소

- 기준 GeoServer differential matrix: **17/17 case, 76/76 request PASS**
- reader/admin identity, schema, hits, feature parity, 취소, timeout 및 후속 복구: PASS
- 자동 보안 matrix: **91/91 PASS**
- PostGIS cancellation 후 정상 쿼리 복구: PASS
- 기존 GeoPackage 읽기 전용, 실제 Shapefile fixture 및 GeoTIFF/COG 핵심 경로: PASS
- known differences: pending 0, resolved 2

## 4. Revision 4 내구시험

Ubuntu Linux preview zero-state Attempt 2를 정확히 한 번 실행했다.

| 항목 | 결과 |
|---|---:|
| 실행 시간 | 86,400/86,400초 |
| 전체 request pair | 306,396 |
| WMS/WFS/WMTS/WCS pair | 서비스별 76,599 |
| reference 오류 | 0 |
| candidate 오류 | 0 |
| candidate 시작 횟수 | 1 |
| readiness 보존 | PASS |
| source/binary/qualification binding | PASS |
| immutable bundle 재검증 | PASS |

이 결과는 Linux x86_64 preview 기능 내구 증거다. 독립 attestation을 거치지 않았으므로
`release_evidence=false` 상태를 유지한다. 시험 자체를 다시 실행할 필요는 없다.

## 5. Native 운영 검증

### Windows Service

- LocalService 실행 및 제거: PASS
- read-only data ACL 쓰기 거부: PASS
- cache/state 쓰기: PASS
- readiness: PASS
- 강제 장애 후 자동 복구: 7,694ms
- graceful shutdown 및 잔여 service/process 0: PASS

### Rollout과 복구

- Stable 100% → shadow → canary → 장애 주입 → 자동 rollback: PASS
- rollback: 173ms, 허용 기준 60초 이내
- migration → backup → 별도 restore → rollback: PASS
- restore: 3.005초
- rollback 복구: 2.952초
- RPO: 0

위 결과는 로컬 staging 증거다. production traffic controller와 승인된 production storage
관측은 출시 단계에서 별도로 수행한다.

## 6. Attempt 54 후속 진단과 최종 경계

최신 exact candidate의 Attempt 54는 기존 5-suite PASS prefix를 재사용하고 WMTS만 실행했다.
공식 결과는 62 total / 55 pass / 2 direct fail / 5 inherited fail / 0 skip이며 WCS는
실행하지 않았다. 이 결과는 이전 WMTS 62/62 기능 완료를 취소하지 않는다.

오프라인 분석 결과는 다음과 같다.

- 동일 ImageMosaic 요청은 5초 이내에 정상 완료됐다.
- 262,488-byte 256×256 PNG가 생성됐고 보존된 cache digest와 일치했다.
- ImageMosaic reader와 TasteGeo renderer는 정체되지 않았다.
- 인증 forwarder가 upstream `Content-Length`를 제거하고 명시적인 chunked framing도 설정하지
  않아 TEAM Engine이 정상 응답 종료를 connection reset으로 관측했다.

forwarder는 알려진 길이를 `ContentLength64`로 보존하고, 미상 길이는 명시적으로 chunked
전송하며, 전송 byte 수와 최대 응답 크기를 검증하도록 수정했다. 실제 loopback에서
262,488-byte 응답의 status, length 및 전체 body 일치 검증이 PASS했다.

이 변경은 검증 도구 경계 수정이며 애플리케이션 runtime source와 기존 candidate binary를
변경하지 않는다. 따라서 기능 완료를 다시 개방하거나 새로운 공식 Attempt를 연속 생성할
근거가 아니다.

## 7. 완료 판정에 사용한 주요 증거

- `docs/core-functional-verification.json`
- `docs/feature-inventory.json`
- `docs/ogc-conformance-matrix.json`
- `docs/security-attack-matrix.json`
- `docs/evidence/differential-v0.1.3-matrix-aggregate-pass.json`
- `docs/evidence/revision4-linux-preview-bcc16f2-attempt2.json`
- `docs/evidence/windows-service-v0.1.3-attempt3.json`
- `docs/evidence/native-rollout-v0.1.3-local-attempt1.json`
- `docs/evidence/native-migration-v0.1.3-local-attempt1.json`
- `docs/evidence/exact-ogc-attempt54-wmts-forwarder-framing-assessment.json`
- `docs/adr/0552-wfs202-cite-attempt31.md`
- `docs/adr/0564-wmts10-attempt39-zero-skip-conformance.md`
- `docs/adr/0565-revision4-linux-preview-endurance.md`
- `docs/adr/0587-ogc-forwarder-response-framing.md`

과거 실패 attempt와 중간 cardinality는 원인 추적 및 감사 목적으로 보존한다. 이 보고서는
실패 결과를 PASS로 변경하지 않으며, 최종 성공 증거와 실패 이력을 구분한다.

## 8. 출시 단계로 연기한 항목

다음 항목은 기능 구현 완료 조건이 아니라 실제 출시 승인 조건이다.

- qualification component 독립 서명 및 immutable acceptance binding
- 독립 `FFI-001` 감사
- production traffic controller 기반 shadow/canary/automatic rollback 관측
- 승인된 production storage 기반 migration/backup/restore 관측
- production profile을 확장하는 경우에만 OCI/Kubernetes 및 다중 노드 `DIST-001`
- GitHub release 및 production 배포 확인

이 항목을 수행하기 전까지 기능 suite를 반복 실행하거나 candidate를 불필요하게 재빌드하지
않는다. 검증 도구·문서만 변경된 경우에는 해당 도구의 로컬 회귀만 수행한다.

## 9. 최종 결론

- **핵심 기능 구현:** PASS / 완료
- **알려진 blocker/high 제품 버그:** 0건
- **WFS 공식 full-applicability:** 183/183 PASS
- **WMTS 공식 full-applicability:** 62/62 PASS
- **WCS 핵심 기능·차등·내구 검증:** PASS
- **GeoServer differential:** 17/17 case, 76/76 request PASS
- **Revision 4 86,400초 기능 내구시험:** PASS
- **Windows Service 및 로컬 복구:** PASS
- **최종 출시 승인:** HOLD / 독립 서명·감사·production evidence 대기

TasteGeo 핵심 기능 개발은 완료됐다. 이후 작업은 기능 결함 수정이 아니라 출시 증거의
독립 검증·서명·production 관측 단계다.
