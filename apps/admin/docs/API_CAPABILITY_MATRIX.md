# TasteGeo-Rust API Capability Matrix

## Current 0.2.8 feature-save recovery — 2026-10-15

[피처 저장 복구](FEATURE_SAVE_RECOVERY.ko.md)는 Admin 안정 키/영속 의도와 Native/PostGIS의 피처·결과 동일 트랜잭션, 결과 우선 조회를 제공합니다. actual18 사례의 범위는 [정본](../../../resources/guides/feature-save-recovery-20261015/RESULT.ko.md)을 따릅니다. 현재 목록은173개 Native REST/GWC 경로·메서드이며 전체 API의 실제 수용 완료와 구분합니다.

## Historical REST publication recovery — 2026-10-15

`GET/POST /rest/publication-operations/{key}`는 소유자 범위·본문 결합 멱등성, 카탈로그와 원자적 결과 저장 및 원래 결과 재조회/재실행을 제공합니다. 응답 유실·중단·중복·타 계정·동시 변경의 실제 격리 검증은 [현재 근거](../../../resources/guides/rest-publication-recovery-20261015/RESULT.ko.md)를 따릅니다. 모든 172개 경로의 실제 수용 검증을 뜻하지 않습니다.

0.2.7 구현: [단계별 PostGIS 레이어 발행](REST_PUBLICATION.ko.md). Admin 도움말에서 새 워크스페이스·저장소·피처 타입·스타일·조건부 레이어 갱신·WFS/WMS 확인을 실행하며 계정/연결별 발행 기록을 보존합니다. 실제 검증 범위는 제품 발행 작업 checkpoint를 따릅니다.

현재 정본 라우터는 저장소 루트 `crates/tastegeo-server/src/lib.rs::router`입니다. [REST API 문서](REST_API.ko.md)와 Admin `/admin/help/rest-api`에서 현재 173개 REST/GWC REST 경로·메서드, 요청·응답·인증·오류를 확인할 수 있습니다. `scripts/generate-rest-reference.mjs --check`로 라우터와 목록을 대조합니다. 실행 샘플은 조회 25개와 워크스페이스 생성·이름 변경·삭제 3개로 제한하고 실제 연결에서 명시적으로 실행합니다. 아래 2026-08-27 표는 당시 MVP 범위의 역사 기록이며 현재 전체 API 범위 판정에 사용하지 않습니다.

## Historical MVP matrix — 2026-08-27

정본: `rust/crates/server/src/lib.rs`의 Axum route와 `rust/crates/rest-api/src/lib.rs`의 JSON 계약. 2026-08-27 현재 소스 기준입니다.

| 영역 | TasteGeo-Rust 경로 | Method | Admin 기능 | 상태 |
| --- | --- | --- | --- | --- |
| Health | `/health/live`, `/health/ready` | GET | Dashboard | 구현 |
| Metrics | `/metrics` | GET | bounded Prometheus summary | 구현 |
| About | `/rest/about/{status,version,system-status}.json` | GET | Dashboard/System | 구현 |
| Workspace | `/rest/workspaces.json`, `/rest/workspaces/{name}` | GET/POST, GET/PUT/DELETE | CRUD | 구현 |
| Namespace | `/rest/namespaces.json`, `/rest/namespaces/{prefix}` | GET/POST, GET/PUT/DELETE | CRUD | 구현 |
| DataStore | `/rest/workspaces/{ws}/datastores*` | GET/POST/PUT/DELETE | scoped CRUD | 구현 |
| FeatureType | `/rest/workspaces/{ws}/datastores/{store}/featuretypes*` | GET/POST/PUT/DELETE | scoped CRUD | 구현 |
| Layer | `/rest/workspaces/{ws}/layers*` | GET, GET/PUT/DELETE | 조회·수정·삭제 | 구현; create 사용 불가 |
| Style | `/rest/workspaces/{ws}/styles*` | GET/POST/PUT/DELETE | raw SLD CRUD | 구현 |
| LayerGroup | `/rest/workspaces/{ws}/layergroups*` | GET/POST/PUT/DELETE | CRUD | 구현 |
| CoverageStore | `/rest/workspaces/{ws}/coveragestores*` | GET/POST/PUT/DELETE | CRUD | 구현 |
| Coverage | `/rest/workspaces/{ws}/coveragestores/{store}/coverages*` | GET/POST/PUT/DELETE | CRUD | 구현 |
| Remote WMS | `/rest/workspaces/{ws}/wmsstores*`, `wmslayers*` | GET/POST/PUT/DELETE | API 확인 | UI 후속 |
| Remote WFS | `/rest/workspaces/{ws}/wfsstores*` | GET/POST/PUT/DELETE | API 확인 | UI 후속 |
| Service settings | `/rest/services/{service}/settings.json` | GET/PUT | WMS/WFS/WMTS/WCS | 구현 |
| Capabilities | `/wms`, `/wfs`, `/gwc/service/wmts`, `/wcs` | GET/POST | XML 조회·다운로드 | GET 구현 |
| WMS map | `/wms` | GET/POST | GetMap/GetFeatureInfo proxy | 구현 |
| Global settings | `/rest/settings.json` | GET | read-only viewer | 구현; 수정 사용 불가 |
| Logging | `/rest/logging.json` | GET | read-only viewer | 구현; 수정 사용 불가 |
| Catalog ACL | `/rest/security/acl/catalog.json` | GET/PUT | read-only viewer | 조회 구현; 수정 후속 |
| Roles | `/rest/security/roles.json` | GET | viewer | 구현 |
| Reload/Reset | `/rest/reload`, `/rest/reset` | POST/PUT | protected operation | POST 구현 |

## 응답 wrapper

- Workspace: `workspaces.workspace[]`
- Namespace: `namespaces.namespace[]`
- DataStore: `dataStores.dataStore[]`
- FeatureType: `featureTypes.featureType[]`
- Layer: `layers.layer[]`
- Style: `styles.style[]`
- LayerGroup: `layerGroups.layerGroup[]`
- CoverageStore: `coverageStores.coverageStore[]`
- Coverage: `coverages.coverage[]`

## 명시적 제한

- Layer collection에는 POST route가 없어 UI 등록 버튼을 제공하지 않습니다.
- global settings와 logging은 소스에서 GET만 확인되어 read-only입니다.
- Security ACL PUT는 서버에 존재하지만 위험도를 고려해 MVP UI는 조회만 제공합니다.
- remote WMS/WFS store API는 존재하지만 본 MVP의 핵심 9개 catalog 화면 밖이며 후속으로 표시합니다.

## 피처 저장 복원 보호 (0.2.8 개발 검증)

복구 세대 준비·옛 요청 차단·본인 저장 작업의 GET 목록/상태/결과 조회를 추가했습니다. 읽기 전용 조회는 결과가 없어도 쓰지 않습니다. 실제15개 격리 사례와 적용 조건은 [복원 보호 결과](../../../resources/guides/feature-restore-guard-20261016/RESULT.ko.md)를 따릅니다. Native REST 경로 수173은 그대로이며 Admin 전용 GET API와 구분합니다.

## Recovery maintenance extension — 2026-10-16

`GET/POST /api/tastegeo/features/recovery` is administrator-only. Native uses its existing feature-edit broker in recovery mode, requires the administrator role and normal WFS authorization, and never executes the descriptor. Revision CAS, owner/connection/layer status binding, durable DB state/audit, and explicit verify/resume apply to the configured single-DB profile. This is a TASTEGEO extension, not GeoServer REST parity or automatic backup integrity certification. See [contract and evidence](../../../resources/guides/recovery-maintenance-20261016/RESULT.ko.md).

복원 일관성 확장(0.2.10): 기존 관리자 feature recovery 경로의 capture와 외부 expectedManifest를 추가했습니다. verify/resume은 등록 대상의 명세를 재검사하며 내용 불일치는 needs_verification으로 닫힙니다. GeoServer 호환 백업 API가 아닙니다. 계약은 `resources/guides/restore-consistency-20261017/PROTOCOL.ko.md`에 기록합니다.

편집 대상 대조 확장(0.2.11 개발 소스): 동일 관리자 recovery API에서 version3 카탈로그/연결 지문과 WFS 피처-등록 대상 대조를 수행합니다. TARGETS_MISSING/CATALOG_CHANGED는 재개를 승인하지 않습니다. 단일 연결 계약이며 실제12개 격리 사례와 제한은 [현재 결과](../../../resources/guides/recovery-coverage-20261017/RESULT.ko.md)를 따릅니다.
