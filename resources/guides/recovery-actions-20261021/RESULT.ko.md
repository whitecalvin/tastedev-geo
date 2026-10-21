# 피처·발행 복구 상태와 후속 조치 — 2026-10-21

DEV_VERIFIED · 기준70614a3 + 미커밋 입력. Admin0.2.19 / 기존 Native0.2.15 실행 조합.

## 구현

복구 목록에 작업 상태 조회(GET)와 상태별 원래 편집/결과 반영/발행 계속/현재 데이터 비교를 연결했습니다. 피처는 원래 key/layer/generation/owner/연결, 발행은 recordId/createKey/targetRevision/단계/receipt를 보존합니다. 조회 실패·기록404·미확정은 실행으로 바꾸지 않습니다. 캐시된 상태는 owner/연결 전환 시 분리/폐기하고 복원·삭제 직전 현재 스냅샷을 다시 읽습니다.

확인된 결함 두 가지를 고쳤습니다. 피처 편집기의 저장 결과 확인이 미확정일 때 POST 재시도로 이어지던 것을 GET 조회와 별도의 같은 요청으로 재시도로 분리했습니다. 발행 목록은 레이어가 존재하지만 다른 편집자가 수정한 경우를 원래 snapshot 비교로 감지하며, 삭제/조회 실패를 완료로 표시하지 않습니다. 상세 계약은 apps/admin/docs/WORKSPACE_RECOVERY_ACTIONS.ko.md입니다.

## 검증과 재사용

- Admin 고유301 단위(root299+서버2), 전체 lint PASS. 후속 변경3개(발행 GET 응답/상태 분류/해당 테스트)의5 단위·영향 lint와 최종 production build/TypeScript PASS. Node에는 별도 Debug/Release 단위 구성이 없어 production 실제 브라우저와 구분합니다.
- 실제 Native6990/Admin3360/장애프록시6991/PostGIS5584/두 Chromium 컨텍스트17종 PASS. 목록/편집기 GET에서 execute 횟수와 DB 결과 수가 늘지 않음, 미확정 GET404 후 명시적 동일 키 실행1회, 실제 만료401·재로그인·모두 닫기·원래 키 복구, 두 브라우저 수정/삭제409, 발행 응답 유실 뒤 receipt GET 및 원단계 반영, 수정된 레이어 감지/409·명시 기준 갱신 후 완료, 계정/연결 전환과 타 계정404, 삭제 상태 안내, 양 테마/390px·보호된 원본 복사본 checksum 불변을 확인했습니다. 성공 응답 mock 없음.
- 최초 빌드의11개 유효 사례와 최종 빌드의6개 사례를 구분합니다. 최종에서 다시 확인한 삭제 사례는 이전 것을 대체해 중복 집계하지 않습니다. initial-source-inputs와 scope-reuse로 변경이 후속3개 파일뿐임을 확인했고, 나머지 피처 API/편집기/목록 클라이언트 입력은 동일 해시입니다. 최초 빌드 근거를 최종 전체17개 재실행으로 표기하지 않습니다.
- Native SHA138e22d55bfc196979be646303a27261f927d57dc7adfd1af52f95c3d1bb0d2c가 기존 파일과 일치합니다. f26f0bc 이후 crates 동작 소스 변경이 없고 Cargo.lock 변경은 제품버전 메타데이터뿐입니다. 새 Rust1.99.1/Native0.2.19 빌드·QA 합격을 의미하지 않습니다.

## 격리·실패 재개·한계

새 소유 DB 클러스터에 기존 명시적 schema들을 적용했고 정상 단계에서 편집하는 fixture를 준비했습니다. 유지보수/복구세트 승인 전체를 이번에 재검증한 것은 아닙니다. recovery_app은 superuser/DB생성/역할생성/스키마CREATE 없이 전용 피처 DML과 명세·결과·잠금 권한만 가집니다(postgis-verified.json). 초기 준비 스크립트의 postgis-ready/로그에 남은 과거 readerRole/포트 설명은 재사용 전의 문구이며 실제 실행은5584/recovery_app입니다. 실제 SHOW data_directory·권한 SELECT가 정본입니다.

하네스의 이름 충돌, 응답을 기다리기 전 route 해제, Windows import 경로, 수정용 GET의 owner 헤더 누락428, 409 후 현재 기록 재조회가 필요한 확인 단계를 수정했습니다. 통과한 단계/키/fixture와 실패 로그는 보존하고 실패 또는 입력 무효화 지점만 재개했습니다. 외부 PG 프로세스가 중단된 뒤에는 동일 소유 디렉터리만 재시작했고, 최종 runner에서 소유 경로 확인 후 정상 종료했습니다. 실패 raw 로그는 로컬에 보존하며 추적 사본은 인증 cookie/header와 공백만 정규화하고 양쪽 SHA를 기록합니다.

운영 데이터·기존 변경·검증을 보존했습니다. 보호용 qa_publish.original checksum은 변하지 않았고 시나리오 전용 points만 의도적으로 수정/삭제했습니다. 소유4포트를 종료했습니다. sessionStorage 범위이며 실제 IdP/장비 간 동기화/운영/설치/독립 QA/출시 인증은 아닙니다. 커밋·푸시·패키징·배포는 수행하지 않았습니다. raw 근거는 resources/verification/recovery-actions-20261021, 안전한 추적 사본은 이 폴더입니다.
