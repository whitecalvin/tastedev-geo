# 화면 구조

| 경로 | 목적 | 주요 기능 |
| --- | --- | --- |
| `/login` | 운영자 접근 | 관리자 아이디 · 비밀번호, credential 비노출 안내 |
| `/admin/dashboard` | 운영 현황 | health, version, catalog count, OGC probe, system response |
| `/admin/catalog/workspaces` | Workspace | 목록·상세·JSON CRUD |
| `/admin/catalog/namespaces` | Namespace | 목록·상세·JSON CRUD |
| `/admin/catalog/datastores` | DataStore | Workspace 범위 CRUD |
| `/admin/catalog/feature-types` | FeatureType | Workspace/DataStore 범위 CRUD |
| `/admin/catalog/layers` | Layer | 목록·상세·수정·삭제; 생성은 서버 API 미지원 |
| `/admin/catalog/styles` | Style | 목록·상세·SLD 업로드·편집·삭제 |
| `/admin/catalog/layer-groups` | LayerGroup | Workspace 범위 CRUD |
| `/admin/catalog/coverage-stores` | CoverageStore | Workspace 범위 CRUD |
| `/admin/catalog/coverages` | Coverage | Workspace/CoverageStore 범위 CRUD |
| `/admin/map-preview` | WMS 지도 | 레이어·스타일·투명도, GetFeatureInfo |
| `/admin/services/{wms,wfs,wmts,wcs}` | 서비스 | 설정 조회·수정, Capabilities XML·다운로드 |
| `/admin/system/status` | 시스템 상태 | system-status 원본 |
| `/admin/system/settings` | 전역 설정 | 안전한 effective settings 조회 |
| `/admin/system/logging` | 로깅 | effective logging profile 조회 |
| `/admin/system/security` | 보안 | catalog ACL mode, 역할 조회 |
| `/admin/system/operations` | 위험 작업 | 확인 문구 기반 reload/reset |

관리자 레이아웃은 tastedev-admin 과 같은 IDE 셸입니다(2026-10-02). 넓은 화면(1024px~)은 맨 위 줄(상표 · 화면 찾기 · 서버 상태 · 운영자 · 로그아웃),
레일(운영 · 카탈로그 · 서비스 · 시스템 묶음과 맨 아래 테마 단추), 왼쪽 판(그 묶음의 화면 나무, 끌어서 너비 조절), 무대(본문만 스크롤), 상태 줄로 나뉩니다.
좁은 화면은 위 막대(심볼 · 지금 화면 · 찾기 · 전체 메뉴 · 로그아웃)와 아래에서 올라오는 전체 메뉴 시트를 씁니다. Ctrl K 로 화면을 찾습니다.
어두운 쪽이 기본이고 테마는 브라우저(`tastegeo-admin-theme`)에 남습니다.

화면은 상자(카드) 대신 문서 머리(`PageHeader`) · 괘선 항(`Section`) · 괘선 표(`TableWrap`) · 장부 칸(`Ledger`/`StatTile`) · 항목|값(`FieldGrid`)으로 짭니다.
표 목록에는 찾기, 불러오는 중, 빈 상태, 오류 다시 시도, 쪽 넘김, 상세 원본(오른쪽 판)과 이름을 다시 입력하는 삭제 확인이 있습니다.
