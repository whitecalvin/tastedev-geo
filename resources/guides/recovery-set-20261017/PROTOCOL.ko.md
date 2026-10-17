# 복구 세트 운영 계약

단일 Native·하나의 명시 PostGIS 연결 계약, version3 명세의 한도와 최소 권한을 유지한다. 앱은 백업·복원을 실행하지 않는다. 설치 패키지 작업과 무관하다.

## 신뢰와 생성

1. 모든 외부 SQL 작성자도 중단한다. 신뢰할 원본에서 maintenance를 시작하고 capture한다. 명세 내려받기는 JSON 객체와 원본 manifestText UTF-8 및 그 SHA를 포함한다.
2. maintenance를 유지하고 Native를 멈춘 뒤 운영자가 DB 백업과 카탈로그/Native 상태를 같은 시점으로 확보한다. 상태·명세·대상·처리 결과·시퀀스를 함께 보존한다.
3. `node apps/admin/scripts/recovery-set.mjs create <backup-file> <manifest-export.json> <backup-id> <new-set.json>`은 실제 백업을 스트리밍 SHA-256 계산한다. 새 세트 파일만 배타 생성하며 원본 백업을 변경하지 않는다. 백업 이름은 경로가 아닌 ASCII 식별자다.
4. 세트는 version1/setId/backupId/backupSha256/manifestSha256/catalogFingerprint/databaseIdentity/정렬된 targets를 포함한다. 명세는 반드시 version3이며 manifestText SHA와 외부 export SHA가 같아야 한다. 명세 기록과 백업 사이 데이터가 바뀌었다면 세트를 생성해도 실제 verify가 실패한다.
5. 출력된 TASTEGEO_EDIT_RECOVERY_SET_SHA256을 DB·data_dir·백업과 별도의 신뢰된 Server 실행 설정에 저장한다. 세트의 **정확한 UTF-8 바이트**를 고정하므로 파일을 다시 포맷하면 새 hash가 된다. 세트의 자체 hash 필드는 신뢰하지 않는다. 백업 파일과 세트·외부 anchor 보관은 운영자 책임이다. 비밀 값/연결 문자열은 세트에 없다.

## 복원과 재개

1. 모든 작성자와 Native를 중단한다. `node apps/admin/scripts/recovery-set.mjs verify <backup-file> <set.json>`으로 실제 파일 SHA를 확인하고 외부에 보관한 set SHA와 비교한다. 도구는 파일을 읽기만 한다.
2. 동일 카탈로그·연결 설정과 DB 전체 보호 대상을 외부 도구로 복원한다. 다른 물리 DB URI를 자동으로 동등 처리하지 않는다. 스키마가 없으면 운영자가 apps/admin/docs/RECOVERY_SET_SCHEMA.sql을 기존 consistency migration 뒤에 적용해야 한다. 런타임 DDL이나 자동 권한 확대는 없다.
3. Native에 외부 anchor를 지정해 시작한다. Admin 복구 상태 조회 → 세트 불러오기 → 사용한 백업 SHA 확인 → 운영자의 외부 복원 완료 확인을 수행한다. 브라우저는 64 MiB 이하 파일을 로컬 WebCrypto로 해시하며 백업 바이트를 업로드하지 않는다. 더 큰 백업은 스트리밍 도구로 검증 후 SHA를 입력한다.
4. confirm_restore는 revision CAS와 같은 DB 트랜잭션에 확인 기록·세트·audit를 저장한다. 실제 외부 복원을 Server가 실행/자동 증명하지 않는다. SHA는 백업 선택의 일치 확인이며 복원 완료는 인증된 운영자의 명시 확인이다. 잘못된 세트·anchor·baseline·백업 SHA는 maintenance를 유지한다.
5. 새로운 복구 세대로 rotate하고, 외부 generation 설정을 바꿔 Native를 재시작한다. 상태·확인 기록은 다시 조회할 수 있다. 응답 유실 시 자동 재실행하지 않고 상태/revision부터 확인한다.
6. verify와 resume 모두 외부 anchor/확인 기록/명세 SHA와 현재 전체 스냅샷을 재검사한다. 일치해야 verified → normal이다. 확인 이전 세대 전환, 재개 직전 변경, 옛 generation 요청은 거부한다. 동일 revision의 동시 제어는 한 번만 반영된다.

## 차단 원인

RECOVERY_SET_ANCHOR_REQUIRED: 외부 설정 누락. RECOVERY_SET_REQUIRED: 아직 세트 확인 안 됨. RECOVERY_SET_UNTRUSTED: 고정한 원본 세트와 다름. RECOVERY_SET_BASELINE_MISMATCH: 세트와 복원 명세의 식별자/카탈로그/대상/버전 불일치. BACKUP_CONFIRMATION_REQUIRED: 실제 백업 SHA 또는 복원 완료 확인 누락. SOURCE_CAPTURE_FORBIDDEN: anchor가 설정된 복원 환경의 새 capture 금지. 기존 CONTENT_MISMATCH/CATALOG_CHANGED/TARGETS_MISSING 차단도 유지한다.

신뢰할 수 없는 복원본에서 새 capture해도 별도 원본 anchor를 만족하지 못한다. anchor가 설정된 환경에서는 capture 자체를 거부한다. 운영자가 외부 anchor까지 임의로 바꾸거나 이전 외부 generation을 함께 복원하는 사고를 자동 인증하는 기능은 아니다. 원본 재기록은 별도 신뢰된 원본 운영 절차로만 수행한다.

## 범위

32 targets/100k rows/16 MiB row text/256 KiB manifest 및 기존 timeout을 유지한다. 헤더 transport16 KiB/세트 UTF-8 12 KiB 이하, 백업 도구는 파일 스트리밍이다. 대규모/PITR/물리 복원/다중 DB·노드·동기 embedding·직접 SQL 작성자 통제·손상 백업의 DB 도구 수용 검증·전체 언어/접근성·독립 QA·설치·출시는 별도다. 이전 증거를 새 계약 전체의 복원 합격으로 승격하지 않는다.
