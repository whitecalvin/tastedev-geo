# TasteGeo Admin Implementation Plan

## Current 0.2.5 bounded recovery work unit — 2026-10-15

DEV_VERIFIED_EDIT_SESSION_RECOVERY: authenticated account/issuer scopes, session-expiry return-path login, pending/raw field restoration with original values, stale-account transaction refusal, and explicit field/all/conflict discard. [Result and source-bound checkpoint](../../resources/guides/edit-session-recovery-20261015/RESULT.ko.md) separate actual-time expiry evidence from the supplementary cookie-removal login boundary and final discard/UI verification. Reuse unaffected green gates; retain owned fixtures, earlier artifacts and pre-existing changes. No installer or production scope is implied. Next candidate is uncertain-save status/duplicate-insert prevention under a separately approved contract.

## Phase 0 — 조사와 계약

- TasteGeo-Rust 필수 문서와 Axum routes 조사
- REST DTO wrapper와 method matrix 확인
- 화면 구조, API capability, 보안 경계 문서화

종료 조건: `docs/API_CAPABILITY_MATRIX.md`에 화면별 실제 API 의존성이 존재한다.

## Phase 1 — 기반

- Next.js 16 App Router Node.js 프로젝트와 standalone 출력
- 자체 관리자 계정, 암호화된 HttpOnly 세션과 protected layout
- server-only TasteGeo client, timeout, Basic/Bearer, normalized errors
- 공식 TasteGeo brand/favicon/social metadata

종료 조건: 로그인 화면과 health 연결이 개발 런타임에서 렌더링되고 품질 검사가 통과한다.

## Phase 2 — 운영 대시보드

- live/ready/version/status/system-status/metrics
- Workspace 범위 catalog count
- WMS/WFS/WMTS/WCS Capabilities probe
- offline/error/retry 상태

## Phase 3 — Catalog CRUD

- 우선 리소스 9개
- scope, search, paging, detail, JSON/SLD editor, delete confirmation
- exact REST wrapper validation

## Phase 4 — 지도와 서비스

- OpenLayers WMS/GetFeatureInfo
- service settings GET/PUT
- Capabilities XML/download

## Phase 5 — 시스템과 안정화

- status/settings/logging/security viewer
- protected reload/reset
- unit tests, opt-in integration verification, docs, final build

각 Phase는 관련 검증과 `IMPLEMENTATION_STATUS.md` 갱신 후 완료로 판정한다.
