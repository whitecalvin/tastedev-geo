# ADR 0036: 원자적 런타임 카탈로그와 process-local REST workspace

## 상태

승인

## 결정

- OWS handler, 활성 catalog, generation을 하나의 `RuntimeSnapshot` 잠금 경계에서 조회·교체한다.
- data_dir reload는 새 handler와 새 catalog가 모두 검증·구축된 뒤 함께 게시한다. 실패하면 이전 snapshot과 generation을 유지한다.
- 첫 REST 수직 범위는 JSON workspace list/get/create/delete다. REST 접근은 명시적인 `REST/*/workspaces` read/write grant가 필요하고 anonymous read profile에는 부여하지 않는다.
- create/delete는 catalog 전체를 복제해 validation한 뒤에만 게시한다. 중복 생성은 409, 없는 항목은 404, 참조 중인 workspace 삭제는 409다.
- 응답의 `x-catalog-generation`은 관측 가능한 snapshot version이며 비밀이나 backend 세부 정보를 포함하지 않는다.

## 제한

- REST write는 현재 process-local이다. 원본 read-only data_dir를 변경하지 않으며 재시작 또는 data_dir reload 후 유지되지 않는다.
- XML representation, default workspace, rename, recurse delete, durable configuration journal은 아직 구현되지 않았다.
- 따라서 REST-001/전체 REST CRUD는 완료가 아니라 부분 지원으로 유지한다.

## 근거

- workspace graph mutation unit test는 참조 무결성 실패 시 snapshot과 generation 보존을 검증한다.
- HTTP regression은 인증·인가 경계 및 JSON 생성→조회→삭제와 generation 전진을 검증한다.
- workspace fmt/clippy/test/doc 및 Phase 0 gate가 모두 통과했다.
