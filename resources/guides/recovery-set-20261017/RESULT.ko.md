# 복구 세트 관리 구현·검증 결과

**DEV_VERIFIED_RECOVERY_SET** · baseline main `86e8ada` / 0.2.11 + source-inputs.json의 미커밋 소스. 설치·출시·독립 QA 합격이 아니다. 기존 변경·운영 데이터·버전/태그·설치 자산을 보존했다.

## 결과와 구현

실제 백업 SHA-256, version3 명세의 원본 UTF-8 SHA, 카탈로그 지문·논리 DB 식별자·정렬된 보호 테이블을 version1 복구 세트로 연결한다. 로컬 Node 도구는 실제 파일을 스트리밍 읽어 hash하고 새 세트만 배타 생성한다. 백업·복원·설치·패키징을 실행하는 도구가 아니다. 원본 명세 원문을 내보내므로 JSON을 다시 직렬화한 다른 바이트를 원래 SHA로 오인하지 않는다.

Native는 DB/data_dir/백업 밖 운영자 설정 TASTEGEO_EDIT_RECOVERY_SET_SHA256으로 세트의 정확한 바이트를 고정한다. HTTP가 신뢰 기준을 지정할 수 없다. bounded base64url transport/typed deny-unknown-fields/버전·UUID·SHA·대상 정렬·크기 검사를 적용한다. DB는 세트·복원 확인·revision/audit를 같은 트랜잭션에 기록한다. 확인 없는 rotate, 잘못된 세트·명세·백업 SHA, 검증 후 anchor 변경은 닫힌 상태로 남는다. verify/resume은 현재 전체 version3 스냅샷도 다시 검사한다. anchor가 설정된 복원 환경에서는 capture를 금지한다.

Admin은 세트 확인·쓰기 중단 → 외부 복원 확인 → 세대 전환 → 재시작/조회 → 일관성 점검 → 명시 재개를 표시한다. 본인 관리자 상태 binding과 Native 권한을 유지한다. 브라우저는64 MiB 이하 백업을 로컬 WebCrypto SHA 계산하고 바이트를 업로드하지 않는다. 큰 파일은 스트리밍 도구로 검증 후 SHA를 입력한다. 복원 완료 자체는 인증된 운영자의 명시 확인이며 Server가 외부 DB 복원 실행을 자동 증명한다는 뜻이 아니다. [운영 계약](PROTOCOL.ko.md)을 따른다.

운영자는 기존 consistency migration 뒤 `apps/admin/docs/RECOVERY_SET_SCHEMA.sql`을 적용해야 한다. 앱 런타임 DDL·자동 권한 확대·등록 변경은 없다. 기존 일반 쓰기를 지원한 DB도 이 migration을 적용할 때 maintenance로 닫는다. migration 없는 복구 제어는 실패로 남으며 완료로 위장하지 않는다.

## 실제 전용 검증 — 고유12 PASS

1. 최소 DB 역할 non-superuser/non-BYPASSRLS/non-create/등록 UPDATE 불가. anonymous401, viewer/editor403. 외부 anchor 없는 rotate는 maintenance/RECOVERY_SET_ANCHOR_REQUIRED, 실제 저장0.
2. 원본 version3 capture/원문 SHA 일치. Native 중단 후 실제 pg_dump SQL 백업과 독립 source DB 복사, 로컬 세트 생성·검증. 다른 파일의 verify 실패. 원본 백업 유지.
3. 실제 SQL 백업을 동일 URI의 전용 DB로 복원하고 카탈로그/Native 상태를 복원. 확인 → 새 generation/재시작 → verify MATCH → resume normal. 실제 Admin 피처 저장1/같은 트랜잭션 처리 결과1 확인.
4. 세트 누락·변조·다른 백업 SHA·복원 환경 capture 거부. baseline digest 유지/확인 false/실제 저장 차단.
5. 복원된 baseline digest를 바꾸면 RECOVERY_SET_BASELINE_MISMATCH, 쓰기 차단.
6. 실제 복원 후 데이터만 다르게 한 경우와 결과 테이블만 다르게 한 경우 각각 CONTENT_MISMATCH/needs_verification/저장 차단.
7. 실제 복원 후 카탈로그 workspace 추가는 CATALOG_CHANGED/저장 차단.
8. confirm_restore COMMIT 뒤 프록시 응답 유실로 Admin503. 상태 조회와 Native 재시작 후 BACKUP_CONFIRMED/확인 true 유지.
9. 실제 recovery 행 잠금 대기 중 검증된 소유 Native를 COMMIT 전에 종료. revision/확인 기록 불변·저장 차단, 재시도 성공.
10. 독립 Chromium2개/서로 다른 관리자 계정의 같은 revision 동시 resume200/409. 옛 generation의 저장 거부·추가0.
11. 실제 Admin 세트 파일 선택·백업 WebCrypto SHA·명시 확인·새로고침 후 상태 유지. 양 테마/390px/키보드 표본·가로 넘침 없음.
12. 이미 verified인 상태에서 외부 anchor를 바꿔 Native 재시작하면 setTrusted false, resume RECOVERY_SET_UNTRUSTED/needs_verification/저장 차단.

[browser-results](browser-results.json)의11번은12번 이전에 수행한 유효한 UI이며 실행 순서를 보존한다. 동일 최종 Native/Admin 소스와 산출물을 사용했다. 추가 UI-controls 촬영은 제어 영역 양 테마 직접 시각 검토용이며 고유12에 더하지 않는다. 한국어 표본이며 전체 언어/접근성 인증이 아니다.

## 자동 검증과 재개

Rust Debug 고유1010 PASS·28 ignored. 최초 workspace는 catalog23 PASS 뒤 compat lib82 PASS/링크 권한3 FAIL에서 중단했다. 실패 범위23개 재개 중20은 중복,3개만 대체한다. 미실행 나머지 workspace868/ignored25와 compat bins34를 수행했다. catalog ignored3을 포함해 고유1010/28이다. PostGIS state-load 함수 분리 이후 최종 lib27/ignored6을 별도 확인하며 중복 합산하지 않는다.

전체 Release1010 PASS·28 ignored, workspace all-targets/all-features Clippy·최종 Native Release build·fmt PASS. 첫 compile의 테스트 UUID serialize 오류를 string으로 고쳤고, Clippy 함수 길이 지적은 state-load 함수로 분리해 해결했다. 성공한 다른 범위는 처음부터 반복하지 않았다.

Admin root266 중262 PASS/파일 admission4 FAIL은 Windows 실행 제한에서 발생했다. 해당 파일5개를 권한 있는 실행으로 재개해 성공했고 중복1개는 더하지 않는다. server2 포함 고유268 PASS. 전체 ESLint·독립 production build/TypeScript PASS. 의미 없는 JS Debug/Release 이중 구성을 만들지 않는다. Next 생성 tsconfig include 추가만 원래 바이트로 복원했다. source/dependency/lockfile/컴파일 설정을 바꾸지 않아 이 성공 빌드로 모든 실제 사례를 수행했다.

[gate-records](gate-records.json)는 실패 로그도 포함한다. 최초4초 blocker의 프로세스 중단 사례는 종료 검사 동안 COMMIT이 먼저 완료돼200을 받았다. 제품 결함으로 단정하지 않고 소유권을 먼저 검사/실제 DB wait에서 즉시 종료하도록 하네스만 보완했다. 이미 성공8개를 재사용해 실패부터 재개했다. 파일 이름 충돌/미실행 resume 보조 분기 보완은 [실행 기록](execution-notes.md)에 구분한다.

## 보존·범위·인계

전용 raw 경로는 resources/verification/recovery-set-20261017이며 loopback Admin3308/Native6910/proxy6911/PostGIS5590만 사용했다. 실제 앱 DB 역할은 geo_set_app, 운영자 fixture 역할은 geo_set_owner다. 새 source-copy geo_set_original과 SQL 백업·카탈로그 사본·실패·시퀀스·모든 근거를 보존했다. 고유12 종료 시 point1/original preserved/receipt0/needs_verification, 이후 UI-controls는 다시 일관 복원+확인하여 마지막 fixture는 maintenance/확인 true다. 시점별 증거를 구분한다. 소유4 runtime 종료와 별도 포트 readback 통과. 운영 DB/서비스·고객 IdP에는 연결하지 않았다.

이전 recovery-coverage의 봉인 manifest/산출물/원본 근거/하네스는 실제 hash로 보존 확인하고 새 기능의 실행 합격으로 합산하지 않는다. 이전 카탈로그-발행 gate 동시성의 source 불변 범위만 재사용하며 이번 새 confirm/rotate/resume은 실제로 검증했다.

단일 Native·명시 단일 연결/보호 대상 한도다. 서로 다른 URI/여러 DB·노드, 직접 SQL 작성자 통제, 물리/PITR/대규모 복원, 임의 손상 백업, 전체 언어/접근성·독립 QA·설치/출시는 별도다. 운영자가 원본 anchor와 generation까지 잘못 복원하거나 재지정하는 사고를 자동 인증하지 않는다. 커밋/푸시/버전 증가/설치 패키지 생성은 실행하지 않았다.

최종 Native SHA-256: `6f413c08cd9da686232d87d216d1e048ef888f261e9e07f32b536f044b606627` · Admin BUILD_ID: `6OgUCNjCTMoOTHXWdIQ0s`.

명세에 묶인 백업 원문은 raw/source-backup.sql에 보존하고 동일 바이트를 source-backup.sql.gz fixture로도 보관합니다. gzip을 푼 SQL의 SHA를 검증해야 하며 gzip 컨테이너 자체의 SHA를 세트 백업 SHA로 사용하지 않습니다. 원문 줄바꿈을 수정하지 않았습니다.

성능 영향은 복구 제어 시12 KiB 이하 세트 SHA/JSON 검증과 기존 snapshot/잠금 경계에 한정하며 일반 피처 저장에 백업 해시나 파일 전송을 추가하지 않았습니다. 대규모 성능 수치를 측정했다고 주장하지 않습니다. 롤백할 때는 모든 작성자를 중단하고 maintenance를 유지해야 하며, 이전 binary는 세트 차단 계약을 이해하지 못하므로 이전 코드로 쓰기를 재개하지 않습니다. migration 열·명세·audit/백업을 삭제하는 자동 역마이그레이션은 제공하지 않습니다. 코드 복귀와 운영 쓰기 재개는 별도 검토 대상이며 롤백 시험은 이번 실행 범위가 아닙니다.
