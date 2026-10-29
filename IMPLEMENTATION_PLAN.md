# TasteGeo implementation plan

## Whole-product completion program — 2026-10-30

**IN_PROGRESS_WHOLE_PRODUCT** · baseline main0b4e204 + 현재 DEV 변경. core/extension/community 전체가 최종 대상이며, 과거 core 완료와 전체 제품 완료를 분리했습니다. 고정GeoServer2.27.1 Git 객체로 기존221행을 보존하고 추가77발견·419매핑후보 및 A–F 의존성/인수 백로그를 생성합니다. 후보는 확정API/완료수가 아니며 상세 계약 검토는 미완료입니다. Native 소유권19그룹/30crate 계약과 실제버전 기반 생성기 검증을 보완했습니다.

첫A단위 A-CREDENTIAL-INTEGRITY는 잘못된 키/손상 비밀의 익명 upstream 쓰기 결함을 실제 재현해503으로 차단했습니다. Admin346·전체lint/최종route lint·production/TypeScript·격리production HTTP5 PASS, 로드맵13회귀 PASS. 591입력/5248산출물 해시가 맞는 제한된 결함 영수증이며 집계기능/단계 전체 합격이 아닙니다. 기존i18n 언어별188누락은 HEAD에서도 재현됐고 C-I18N-COVERAGE로 남았습니다. 이번 안내문/노트25언어는 반영했습니다.

전체와 A–F는 미완료이며 다음은 ASSESS-CAT-001·ASSESS-SEC-001 공통계약 검토입니다. Native157입력/샘플242 보존, Rust변경·재빌드0. 실제두브라우저 전체업무/새GeoServer차등/독립QA/패키지/설치/운영배포·커푸는 미실행입니다. 아래는 당시 입력·범위의 역사적 기록입니다.

[전체 실행 계약](docs/PRODUCT_COMPLETION_PLAN.md) · [생성된 전체 지도](docs/compatibility/product-roadmap.md) · [근거·제한](resources/guides/product-completion-20261030/RESULT.ko.md) · [재개 지점](resources/guides/product-completion-20261030/checkpoint.json).


## Current 0.2.11 recovery set management — 2026-10-17

**DEV_VERIFIED_RECOVERY_SET** · baseline main `86e8ada` + 현재 미커밋 입력. 실제 백업 SHA·version3 명세 원문 SHA·카탈로그/대상/DB 식별자를 세트로 묶고 DB 밖 Native anchor로 신뢰를 고정합니다. 복원 확인/CAS/audit를 같은 트랜잭션에 기록하며 확인 없는 전환·잘못된 조합·복원 환경 재capture·검증 후 anchor 변경의 재개를 차단합니다. Admin 단계 안내·로컬 파일 해시·진행 재조회와 운영자 migration을 추가했습니다.

Rust Debug/Release 고유각1010 PASS·28 ignored, 최종 범위27 재검증/전체 Clippy/fmt/Native Release build PASS. Admin고유268·전체 lint/production build/TypeScript PASS. 실제 전용 Server/Admin/PostGIS·두 브라우저에서 일관/데이터·결과·카탈로그 불일치 SQL 복원·응답 유실·COMMIT 전 프로세스 종료·동시 재개·옛 요청·anchor 변경·양 테마/390px 포함 고유12 PASS. 성공 범위 재사용과 실패 재개는 정본에 기록합니다.

[결과와 제한](resources/guides/recovery-set-20261017/RESULT.ko.md), [운영 계약](resources/guides/recovery-set-20261017/PROTOCOL.ko.md), [checkpoint](resources/guides/recovery-set-20261017/checkpoint.json)가 현재 근거입니다. 단일 Native/명시 연결·외부 신뢰 기준·전체 작성자 중단 계약이며 Server가 외부 복원 실행을 자동 증명하지 않습니다. 기존 근거·원본 fixture/실제 백업·운영 데이터를 보존하고 소유 runtime4개를 종료했습니다. 미커밋 DEV 입력이며 독립 QA/설치/출시 합격이 아닙니다. 설치 패키지는 사용자 담당입니다.

이전 coverage 구현은 `dae43ee`, 근거는 `86e8ada`에 포함됐습니다. 아래 당시 미커밋 표현은 검증 시점의 기록입니다.

## Historical 0.2.11 recovery target coverage — 2026-10-17

**DEV_VERIFIED_RECOVERY_TARGET_COVERAGE** · 기준 main `6dd4e05` + 현재 미커밋 입력. WFS 피처 리소스와 등록 대상 대조, version3 카탈로그/연결 지문, 공유 async gate/HTTP 단절 후 COMMIT 임대로 누락·연결·점검 후 카탈로그 변경의 재개를 차단합니다. Admin에 원인·조치·대상 매핑을 표시합니다. 지도 Layer가 없어도 WFS에 남는 피처를 보호합니다.

Rust 고유 Debug/Release각1008 PASS·28 ignored, 전체/범위별 Clippy·최종 Native build/fmt PASS. lint-only 함수 분리 뒤 최종 Debug복구7개와 실제 최종산출물12사례로 갱신했습니다. Admin고유266·전체lint·production build/TypeScript PASS/재사용. 최소 역할·타 계정·누락/별칭·카탈로그/연결 변경·두 브라우저 재개200/409·실제SQL대기 중 발행/HTTPabort·한글/명세export/양테마390px를 검증했습니다.

[결과·정확한 재사용](resources/guides/recovery-coverage-20261017/RESULT.ko.md), [계약](resources/guides/recovery-coverage-20261017/PROTOCOL.ko.md), [checkpoint](resources/guides/recovery-coverage-20261017/checkpoint.json)가 정본입니다. Native `ce655bad6857…` · Admin `HBtQtgHZw214P9_0xloK3`. 원본피처1/결과0·활성잠금0·소유4개포트 종료, 기존6831산출물/266원본근거 보존. version2의 기존 결과를 version3 카탈로그 보호의 합격으로 바꾸지 않습니다.

단일 Native·명시 PostGIS 연결 계약입니다. 복수 연결/미지원 backend·직접 SQL·동기 임베딩API/다중노드·대형/물리/PITR·고객IdP·전체언어/접근성·독립QA/설치/출시를 인증하지 않습니다. 새 소스는 미커밋이며 설치 패키지는 사용자 담당입니다. 아래 0.2.10의 미커밋/버전 유지 표기는 검증 당시 기록입니다. 그 구현은 e4c7c18, 근거는6dd4e05에 커밋됐으며 현재 설치 자산의 합격으로 확대하지 않습니다.

## Historical 0.2.10 restore consistency — 2026-10-17

기준 main `2c40677` + 현재 미커밋 입력은 **DEV_VERIFIED_RESTORE_CONSISTENCY**입니다. 버전0.2.10 유지. version2 레코드 텍스트 지문으로 M 측정값도 보존하는 등록 대상·스키마·전체 행/결과·소유 시퀀스 명세와 외부 SHA256을 비교하고 verify/resume 때 다시 검사합니다. 불일치면 needs_verification으로 닫고 Admin에 원인·대상·조치를 표시합니다. 운영자 migration/대상 등록과 모든 작성자 중단이 필수이며 런타임 DDL은 없습니다.

Rust Debug/Release 고유1003각·ignored28각, 전체 Clippy와 변경 PostGIS 최종 D/R28/Clippy·Native build PASS. Admin265·전체/변경 lint·최종 운영 build/TypeScript PASS. 최소 권한 실제 Server/Admin/PostGIS·독립 Chromium2개로 업무15+UI2 PASS: 일관/불일치/M만 변경한 실제 복원·중단·동시 재개200/409·응답 유실·권한 취소/복구·재개 직전 변경 재검사·한도·한글 안내/양테마/390px/키보드. Native `2526c26e…`, Admin `AAuZewU8N5ouOaYkn_AvI`와 전체 파일 manifest에 연결합니다.

[정확한 결과·실패·제한](resources/guides/restore-consistency-20261017/RESULT.ko.md), [계약](resources/guides/restore-consistency-20261017/PROTOCOL.ko.md), [checkpoint](resources/guides/restore-consistency-20261017/checkpoint.json)가 현재 정본입니다. 이전7445산출물/129원본 근거 보존·소유4포트 종료. 초기 자체 Admin 출력 EBUSY 정리로 불완전한 초기 권한 근거는 역사 자료로 남기고 최종 산출물에서 재검증했습니다. 이전 지문의 M 누락을 확인해 그 단계의16사례는 역사 자료로 보존하고 새 exact 클러스터·백업에서 최종17사례를 확보했습니다. Admin 빌드와 영향 없는 자동 검증은 해시/소스 차이로 재사용했습니다.

등록 최대32테이블·각100000행/16MiB·명세256KiB의 논리 점검입니다. 미등록 객체·큰 DB·트리거/함수 구현·물리/PITR/다중 노드·고객 IdP·전체 접근성·독립 QA/설치/출시를 인증하지 않습니다. 미커밋 소스는 READY_FOR_QA가 아닙니다. 아래0.1.3/0.2.9 등의 당시 소스/산출물 기록을 현재 릴리스의 합격으로 해석하지 않습니다. 운영 데이터·기존 변경·설치 자산을 보존했고 설치 패키지는 사용자 담당입니다.

## Historical 0.2.9 recovery maintenance — 2026-10-16

기준 main `d7c415ff6fa8c65ef6ac704d13e003b4350a5275` + 이번 미커밋 소스는 **DEV_VERIFIED_RECOVERY_MAINTENANCE**입니다. 당시 검증 판 번호는 0.2.9입니다. 구현은 4ec179c에 커밋되었으며 아래 미커밋 표기는 검증 당시 기록입니다. 이전 0.2.8 표기는 당시 검증 입력을 뜻하며 구현은 `3115940`, 기존 근거는 `d7c415f`에 포함됐습니다. 과거 블록의 당시 미커밋/버전 유지 표현을 현재 배포 상태로 해석하지 않습니다.

PostGIS 영속 유지보수 상태·공유/배타 행 잠금·revision CAS로 진행 중 저장의 완료/롤백 뒤 쓰기를 차단하고 세대 전환 → 외부 설정 재시작 → 점검 → 명시적 재개를 연결했습니다. 상태/감사 기록은 같은 트랜잭션이며 실패 요청의 자동 재실행은 없습니다. Admin 제어는 관리자와 계정/전체 연결/레이어/revision의 서명 binding을 요구합니다. 차단된 본인 초안의 원본·요청·현재 값을 비교하고, 선택한 변경만 이전 의도를 보존한 새 요청으로 준비합니다. 재검토 후의 동시 수정은 기존 WFS 잠금/비교로 충돌 처리합니다.

Rust Debug/Release 각각 고유1,001 PASS·28 ignored(유효한 나머지720 + 최종 PostGIS26/Server255), 전체 all-targets/all-features Clippy/fmt·Native Release build PASS. Admin 고유263 PASS·전체/변경 lint·최종 production build/TypeScript PASS. 실제 전용 Server/Admin/PostGIS·독립 Chromium 2개·관리자2계정/편집자/조회 계정으로 업무12+추가UI2 사례 PASS. 처음13개는 이전 전체 Admin, 표시만 바꾼 마지막1개는 최종 Admin에 연결하고 역변환 해시로 기존 요청 로직의 재사용을 확인합니다.

[현재 결과/정확한 범위](resources/guides/recovery-maintenance-20261016/RESULT.ko.md), [복구 절차](resources/guides/recovery-maintenance-20261016/PROTOCOL.ko.md), [checkpoint](resources/guides/recovery-maintenance-20261016/checkpoint.json)가 이번 개발 검증의 정본입니다. 전용 DB 원본 id1 유지·4행/결과2개·활성 잠금0·소유4포트 종료, 과거 산출물/근거 보존을 확인했습니다. 모든 작성자/Native 중단과 새 외부 세대 설정은 운영 절차로 남으며 점검을 백업 무결성 인증으로 보지 않습니다. 같은 옛 외부 설정까지 함께 복원한 상황의 자동 탐지·다중 DB/노드·PITR/손상·고객 IdP·최소권한 DB 역할 수용·독립 QA·설치/출시 합격으로 확대하지 않습니다. 기존 변경·운영 데이터·버전/태그·설치 자산을 보존하며 설치 패키지 작업은 사용자 담당입니다.

## Historical 0.2.8 feature restore guard — 2026-10-16

당시 기준 main 360257a + 당시 미커밋 입력의 검증 상태는 DEV_VERIFIED_FEATURE_RESTORE_GUARD입니다. 외부 Native 설정·PostGIS·Admin/브라우저 의도에 복구 세대를 고정하고 옛/불일치 요청을 차단합니다. Admin의 본인 작업 목록과 읽기 전용 상태/결과 조회를 추가했으며, 실제 PG crash 후 durable WFS 잠금 Client가 닫힌 채 남는 결함을 제한 시간 내 재연결로 수정했습니다. SQL/COMMIT 자동 재실행은 없습니다.

Rust workspace Debug/Release 각각 distinct999 PASS·28 ignored(유효한 영향5개412 + 추가587 재사용/합산), all-targets/all-features Clippy/fmt와 최종 Native Release build PASS. Admin distinct259 PASS·전체/변경 lint·최종 production build/TypeScript PASS. 실제 격리15개 사례로 PG crash/재시작·일관/불일치 복원·과거 Admin 기록·계정 격리·세대 변경 경합·실제 blocked UI를 검증했습니다. 이전/최종 산출물과 전체 Admin BUILD_ID/파일을 보존해 정확한 단계로 연결합니다.

[현재 결과/제한](resources/guides/feature-restore-guard-20261016/RESULT.ko.md)과 checkpoint가 정본입니다. source/consistent/incomplete DB 원본 행 보존·source 전체 snapshot 불변·활성 잠금0·소유4개 프로세스/포트 종료. 복원 전에 외부 설정과 DB의 세대를 새 UUID로 바꾸고 데이터/결과를 함께 복원해야 합니다. 같은 옛 외부 설정까지 되돌린 복원의 자동 탐지·손상/PITR/다중노드·고객 IdP·독립 QA·설치/출시 합격은 주장하지 않습니다. 버전0.2.8과 설치 자산 유지, 설치 패키지 작업은 사용자 담당입니다.


## Historical feature-save recovery completion — 2026-10-15

승인된 편집 저장 응답 유실·중복·프로세스 중단 복구를 DEV 범위에서 완료했습니다. 브라우저의 안정 키/초안, Admin의 원자적 계정·연결·본문 admission, Native/PostGIS의 같은 트랜잭션 처리 결과와 피처 쓰기를 연결했습니다. 결과 조회가 잠금 재획득/원본 비교보다 먼저이며 기존 충돌/명시적 덮어쓰기를 유지합니다. [현재 결과와 제한](resources/guides/feature-save-recovery-20261015/RESULT.ko.md) 및 checkpoint가 정본입니다. 이전 문서의 uncertain-save 후속 제안은 이 범위에서 처리됐으며 과거 제안으로 새 작업을 자동 시작하지 않습니다.

## Historical REST publication recovery completion — 2026-10-15

승인된 응답 유실·중복 재시도·프로세스 중단 복구 구현 및 DEV 범위 검증을 완료했습니다. Native 결과 기록과 카탈로그의 원자적 커밋, Admin 안정 키와 결과 지문 확인, 계정/연결 격리, 커널 잠금 및 증명 가능한 종료 PID 잠금 복구를 적용했습니다. [13개 실제 격리 사례와 재사용 범위](resources/guides/rest-publication-recovery-20261015/RESULT.ko.md)가 현재 정본입니다. 다음 작업은 별도 승인 범위이며 이 문서의 과거 제안으로 자동 시작하지 않습니다. 설치 패키지 작업은 사용자 담당입니다.

## Historical REST publication work unit — 2026-10-15

DEV_VERIFIED_REST_PUBLICATION on `bf3714b` / 0.2.7 plus source hashes. Six explicit PostGIS REST publication stages, account/connection-bound durable progress, revision/file-lease conflict refusal, Native atomic layer If-Match, redacted datastore ETag comparison and failure/relogin recovery are implemented. Thirteen bounded isolated browser scenarios and applicable Native/Admin gates are recorded in [result/checkpoint](resources/guides/rest-publication-20261015/RESULT.ko.md). Existing resources and original DB rows are preserved; ambiguous create results and crashed leases require review instead of automatic adoption/removal. Owned runtimes stopped. No automatic installer/release/operational continuation.

The current sample contract uses existing EPSG:4326 PostGIS tables and point/line/polygon SLD templates; actual backend/render qualification here uses points. Further CRS/backend, geometry, source-table migration, multi-node and crash/power-loss qualification require separate scoped evidence. Any later protocol/UI/source change invalidates only affected gates.

## Historical REST help work unit — 2026-10-15

DEV_VERIFIED_REST_HELP on `de00bcc` / 0.2.6 plus source-bound changes. Admin help documents the current native REST route/method registry, payload/error/authentication contracts, searchable reference and Markdown download. The bounded sample runner provides 25 reads and explicit workspace CRUD with role/owner/connection checks. [Result/checkpoint](resources/guides/rest-help-20261015/RESULT.ko.md) records 236 distinct Admin unit cases, changed-file lint, production builds/types and 12 real isolated browser scenarios, including corrected JSON suffixes and narrow UI. Runtimes are stopped and receipts/fixtures/earlier outputs retained. Future native router changes require registry generation/check; additional executable write examples need their own permission/payload contracts and owned verification. No automatic continuation into installer, operational, publication or all-endpoint acceptance work.

## Historical edit-session recovery work unit — 2026-10-15

Baseline `483fe31` / 0.2.5 plus source-manifest-bound uncommitted Admin changes is DEV_VERIFIED_EDIT_SESSION_RECOVERY. Authenticated account/issuer/connection/page scopes retain pending and unapplied drafts, protect account transitions, and preserve the original used for WFS conflict checks after actual RP expiry/relogin. Explicit discard clears associated raw input. [Result and exact gates](resources/guides/edit-session-recovery-20261015/RESULT.ko.md) distinguish ten primary production-browser scenarios from six final-build supplement scenarios, 231 distinct Admin unit cases, lint/types/build and native artifact reuse. Preserve successful receipts, old builds, owned fixtures and all pre-existing changes.

Next product scope is uncertain-save outcome recovery and duplicate-insert prevention; it requires its own confirmed failure/response-loss cases and transaction receipt/idempotency contract. Browser/profile restart or cross-device draft recovery is a separate product decision. Do not automatically start these next scopes. Installer/package generation and installation/upgrade/rollback testing belong to the user under workspace policy; the historical installer recommendations below are not agent continuation authorization.

## Historical isolated Windows service integration work unit — 2026-10-14

Baseline `5e3e179` / 0.2.4 plus source-bound service-host and installer fixes is DEV_VERIFIED_ISOLATED_WINDOWS_SERVICE_INTEGRATION. Actual SCM registration/restart/reinstall/removal, independent-browser editing/conflict resolution, actual PostGIS rollback, actual Keycloak login and 300-second RP expiry/relogin are verified. Preserve the [result and checkpoint](resources/guides/windows-integrated-20261014/RESULT.ko.md); unchanged Server/Admin builds and hash-verified SSO evidence are reused. Only the changed Windows service host is rebuilt and tested.

The initial inherited ambient file catalog read is a diagnosed isolation failure, with no operational writes; its state and backup are retained. Product environment inheritance is now filtered and the successful editing gates use only the owned qa catalog. Owned services are removed, test DB/IdP stopped and fixtures preserved. Next separate scopes are MSI/NSIS UI and version-to-version installer migration, exact signed candidate QA, consuming GIS/print clients and release acceptance. Do not repeat successful current gates or restart historical official suites automatically.

## Historical SSO evidence recovery work unit — 2026-10-14

Preserve baseline `7940443`, use product resources only, prove the deletion cause, restore recoverable original bytes using the preserved migration SHA-256 manifest, and reacquire only unrecoverable SSO evidence. Forty-one historical assertions and original input identities are recovered; reuse them. Rebuild only the deleted Admin runtime required for current captures and the actual 300-second RP expiry gate. Do not regenerate historical DB fixtures or rerun unaffected key rotation/unit/lint/Rust gates. Exact accounting is in the [recovery result](resources/guides/evidence-recovery-20261014/RESULT.ko.md).

## Historical isolated SSO work unit — 2026-10-14

Verify the actual isolated Keycloak lifecycle on baseline `ef556e4` / 0.2.4, repair reproduced Admin callback/logout defects and preserve operational state. The [current task result](resources/verification/dev-01/tasks/tastedev-geo/sso-idp-20261014/RESULT.ko.md) binds exact source inputs, reused native artifact and rebuilt Admin production output. Retain successful unit/lint/build/browser evidence; resume only failed or invalidated gates.

Keep local RP logout, configured RP-session expiration, native bearer expiration and provider-wide logout distinct. Next separately authorized scopes are customer IdP/federation/MFA, installed package/service QA and candidate-bound release acceptance. Product-only resources are migrated with hash/link verification; shared workspace originals and integrated records remain shared. No automatic official-suite retry, operational data change, commit, push or publication is part of this unit.

## Historical Server/Admin/PostGIS work unit — 2026-10-14

Baseline `04bb1f3` / 0.2.4 plus focused local fixes: the authorized isolated runtime editing/concurrency task is DEV_VERIFIED_SERVER_ADMIN_POSTGIS. Preserve the twelve business scenario results, separate light/dark observations, related Debug/Release/static/build evidence and owned fixture. Admin saves now lock before comparing/writing; generated IDs are omitted and readonly. No operational configuration was changed to enable locking.

Evidence and exact resume boundaries: [server-admin-edit-20261014](resources/verification/dev-01/tasks/tastedev-geo/server-admin-edit-20261014/RESULT.ko.md). Existing-feature editing requires an explicitly configured WFS lock backend and operator-created lease tables. The isolated task uses its own `edit_locks` schema; do not apply its fixture DDL to operational data. Native settings are `GEOSERVER_RS_LOCK_SCHEMA` and `GEOSERVER_RS_LOCK_PREFIX` with the existing operator-managed PostGIS secret reference. Missing/contended locks fail safely with drafts retained.

Remaining separate integration scopes are installed package/service lifecycle, actual external IdP, consuming GIS/file/print clients and candidate-bound release acceptance. Do not rerun unchanged successful gates or historical official-suite attempts as an automatic continuation.

## Historical isolated PostGIS work unit — 2026-10-13

The user-authorized actual DB editing/rollback/concurrency work is locally complete at version 0.2.3: eight live cases pass in Debug/Release, affected store/WFS/server tests and required static/build gates pass, and the owned cluster is stopped with fixtures retained. Both PostGIS transaction implementations now reject aborted-commit success reporting.

Checkpoint and remaining integration boundaries: [postgis-edit-20261013](resources/verification/dev-01/tasks/tastedev-geo/postgis-edit-20261013/RESULT.ko.md). Preserve existing success evidence; the next integration scope is installed native HTTP/Admin against an owned DB or actual external IdP QA when requested. Do not infer approval for production DB changes, publication or historical official-suite retries.

## Historical 0.2.2 work unit — 2026-10-13

User-authorized scope: inventory current functionality and verification, execute recent-feature business scenarios, preserve existing changes and fix reproduced defects. No release or official conformance execution is included.

The current task record is [v022-scenarios-20261013](resources/verification/dev-01/tasks/tastedev-geo/v022-scenarios-20261013/RESULT.ko.md). Resume only a failed or invalidated current checkpoint gate; do not execute the old numbered attempts below as the next development action.

Follow-up integration work requires exact source/artifact/environment identity: isolated writable PostGIS insert/update/delete and rollback; actual IdP code/PKCE/role/key-rotation login; packaged Server+Admin lifecycle; exported files in their consuming applications; Korean-font print inspection. The current task documents their unexecuted status and does not substitute historical qualification for them.

## Historical implementation / qualification plan — v0.1.3

Re-audited on 2026-09-20 against candidate source revision
`b7ee4f716657e377f19c4648353cde2d631a0173`, qualification implementation revision
`61d12fb29577407863f0aae4061ba864f5225d74` and current release revision
`0fed47ab71a924cd43fa3e6509f0f9bcfd810401` (`v0.1.3`).

## Current execution checkpoint

- Preserve Attempt 50's exact-candidate PASS prefix: WMS 1.1 92/92, WMS 1.3 231/231,
  WFS 1.0 290/290 and WFS 1.1 99/99. These suites must not be executed again while candidate
  SHA-256 `53d40dfd7745f71e4e92313e6437a2a6ee09036d64b1a82c65a2f52c4d2396e8`
  and their report bindings remain unchanged.
- Attempt 50's WFS 2.0 result is invalid qualification input, not product evidence: the combined
  catalog expanded the fixed 183-test graph to 926 tests. Attempt 51 proved the separated fixture
  reaches database readiness, then exposed a second cross-service preflight leak before any suite.
- Qualification revisions `91d2830` and `61d12fb` separated service ownership in preflight and
  added immutable prefix reuse. Attempt 52 consumed that qualification-only continuation once and
  stopped at WFS 2.0. The later application remediation supersedes prefix eligibility for a new
  candidate; ADR 0584 is the current binding rule.

## Execution rules

- Preserve completed, source-bound evidence and do not repeat it.
- Treat missing or indirect evidence as HOLD, never as completion.
- Never resume or splice a failed endurance checkpoint into release evidence.
- GitHub Actions is prohibited for the remaining work. Use independently hosted manual runners and
  preserve their source-bound evidence instead.
- Do not start another revision 4 execution; Linux preview Attempt 2 is complete and immutable.
- Keep credentials, authorization values, endpoints, hosts, and connection strings out of logs,
  documents, fixtures, and artifacts.
- Trusted Access For Cyber is outside the project scope.
- Keep `docs/feature-inventory.json` exhaustive over workspace crates and linked to every current
  differential compatibility case. Source presence is not release completion; promote a feature's
  release state only with source-bound external evidence.

## Dependency-ordered work

1. Preserve the completed core functional qualification: WFS 183/183, WMTS 62/62, the 17-case and
   76-request differential matrix including reference-backed PostGIS parity, the manual Ubuntu
   three-target fuzz campaign, and the 86,400-second Revision 4 Linux preview Attempt 2. Do not
   rebuild or rerun these unchanged gates.
2. Preserve the local `v0.1.3` release checkpoint and signed Windows/Linux artifacts. Their aggregate
   SHA-256 manifest passes 12/12, Windows Authenticode and timestamps pass 3/3, and Linux SSH
   detached signatures pass 3/3. Do not republish or rebuild them solely to refresh documentation.
3. Re-authenticate GitHub only when remote verification is resumed, then compare the existing source,
   distribution and website state with the local `published-and-promoted` checkpoint. Remote state
   was intentionally not reverified during the 2026-09-19 local-only continuation.
4. Generate and independently verify the remaining nine signed component attestations, including
   the differential, fuzz and Revision 4 evidence, then assemble one immutable acceptance bundle
   bound to the exact source and package identities.
5. Complete the independent `FFI-001` audit and same-candidate production shadow, canary, automatic
   rollback, migration, backup, restore and recovery observations. Independently observe the Windows
   application exit code and qualify installation/removal for the published package formats.
6. Keep production OCI/Kubernetes and multi-node `DIST-001` deferred under the active native-first
   profile unless that profile is explicitly expanded.
7. Run clean final acceptance only when blocker/high counts are zero. Create
   `FINAL_ACCEPTANCE_REPORT.md` only after that gate passes.

## Next executable gate

The guarded exact-`v0.1.3` candidate build is complete for source revision `8061110`, with build count
one and official-suite invocation count zero. Attempts 40 through 52 remain immutable diagnostics and
are never resumed. Because the Attempt 52 remediation changed application source, Attempt 50's
four-suite prefix cannot be rebound to this binary. The next executable gate is a separately approved
zero-state live admission followed, only if every preflight passes, by one complete seven-suite
confirmation for this exact candidate. The revision-scoped output keeps the preserved prior candidate
untouched.

The authorized exact-candidate run has now completed the first five suites with fixed zero-error,
zero-skip cardinalities: WMS 1.1 92/92, WMS 1.3 231/231, WFS 1.0 290/290, WFS 1.1 99/99 and
WFS 2.0 183/183. WMTS stopped before TEAM Engine because the authenticated console path retained the
focused WFS data-directory binding instead of applying the explicit combined WMTS directory. ADR 0586
closes that orchestration defect without changing application source or the candidate binary. The next
executable gate must revalidate and import exactly those five immutable suites, then execute only WMTS
1.0 and WCS 1.0 once. It must not rebuild the candidate or repeat the first five suites.

Attempt 54 consumed that continuation once. It preserved the five-suite prefix, then WMTS reported
55/62 with two direct and five inherited failures; WCS was not invoked. Offline reproduction shows
the exact ImageMosaic tile renders and decodes successfully, while a response-framing regression
reproduces and closes the authenticated forwarder's missing length/chunking contract. Do not resume
Attempt 54. After a separate approval, the next executable gate is one new zero-state continuation
that revalidates the five-suite prefix, runs WMTS once, and runs WCS once only after WMTS passes. The
candidate is unchanged and must not be rebuilt.
Attempt 50's four successful suite directories remain immutable evidence for their original binary.
They are not imported for a corrected candidate. Before any new official suite executes, the guarded
build binding and service-scoped static/live preflights must pass against that same clean source-bound
candidate. A failure stops the gate and does not authorize a successor attempt.

The final preflight now validates the complete WMS 1.1/1.3 catalog, WFS 1.0/1.1/2.0.2 feature and
operation inventories, WFS write/lock/stored-query enablement, WMTS dimensions/limits/operations,
WCS 1.0 coverages/operations, authenticated forwarding, anonymous denial, PostGIS hits and durable
lock/history binding. Its current-source diagnostic passes all seven capability observations with
official-suite invocation count zero.

Historical context: that diagnostic exposed and closed one application defect before any official execution: separate
catalog stores backed by the same PostGIS secret reference and native schema were assembled as
different `Arc` objects, so the combined router correctly withheld atomic `Transaction` capability.
Assembly now creates one shared backend only for an identical secret-reference/schema group; all
other cross-store combinations remain fail-closed. Because Rust compilation inputs changed, the
Attempt 48 candidate is invalid and must not be reused. After these changes are committed into one
clean local qualification revision, use the non-numbered single-use builder to create one new
source-bound optimized candidate, rerun the final
preflight against that exact binary. That work was completed before Attempt 50; it is not a current
instruction to rebuild or execute seven suites. GitHub, signing, deployment and Revision 4 remain prohibited.

Attempt 50 supplied four PASS results for its original candidate. Attempt 52 revalidated that prefix and executed
WFS 2.0 once, producing 182/183 with zero skips; WMTS and WCS were not invoked. The sole failure was
an application error translation at the lock authorization boundary, now covered by ADR 0583 and
Debug/Release regressions. Because Rust source changed, the previous binary and its four-suite prefix
are not eligible for a corrected-candidate aggregate. ADR 0584 forbids cross-binary splicing. Do not
resume Attempt 52; build and official execution remain separate approval boundaries.
After that local OGC gate, continue exact security/fuzz binding and unsigned evidence assembly
without repeating unchanged functional qualification.

The authorized final confirmation was started exactly once as zero-state Attempt 49. WMS 1.1 and
WMS 1.3 passed 92/92 and 231/231 respectively. WFS 1.0 stopped the ordered set at 273/290, with 14
direct failures and three inherited failures; the remaining four suites were not invoked and no
automatic retry occurred. Offline diagnosis found two application defects: GML 3-only Curve/Surface
schema property types leaked into the WFS 1.0 GML 2 schema, and optional non-nillable legacy
properties were serialized with `xsi:nil` instead of being omitted. Both fixes and their WFS 2.0
non-regression coverage now pass the local Debug, Clippy and Release gates. Attempt 49 remains
immutable and non-resumable. A future official confirmation requires a new clean source revision,
new source-bound candidate and separate exactly-once authorization; it is not part of this work unit.

The first exact-`v0.1.3` differential matrix stopped at `DIFF-001`; none of the remaining 16 cases
ran. Preserve that attempt and its first diagnostic, which exposed the stale pre-rename comparator
path before requests began. The separately approved corrected DIFF-001 diagnostic now passes all
13/13 status, media-type and semantic-body comparisons with zero residual candidate processes.
The runner repair was committed into clean qualification revision `9688757`. The subsequently
approved full-matrix Attempt 2 passed DIFF-001 through DIFF-008 (44 contracted requests) and stopped
at DIFF-009; later cases were not run and the matrix was not retried. Preserve both attempts and the
passing DIFF-001 diagnostic. The next admissible live action is one separately approved isolated
DIFF-009 diagnostic; fix its root cause before considering another full-matrix attempt. The first
approved DIFF-009 diagnostic stopped before requests because the managed sandbox denied PostGIS TCP,
while the identical read-only probe passed outside the sandbox. Preserve that inconclusive attempt.
The newly approved outside-sandbox DIFF-009 execution passes both KVP GET and XML POST comparisons
with zero residual candidate processes and schemas. Preserve DIFF-001 through DIFF-009 without
rerunning them. The separately approved DIFF-010 through DIFF-017 resume passes all eight cases and
30 requests. Git object equality across the three clean checkpoints permits a fail-closed aggregate
of 17/17 cases and 76/76 requests without repeating completed work. Preserve the local PASS and move
next to independent differential component attestation; do not rerun the matrix.
