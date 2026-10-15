# 피처 편집 저장 결과 복구 (0.2.8)

Admin의 피처 편집 저장은 작업 키를 브라우저 탭의 계정/issuer·연결·페이지별 저장 의도에 먼저 보관합니다. 보관에 실패하면 요청하지 않습니다. 결과가 미확정이면 같은 계정과 연결에서 **저장 결과 확인**을 누릅니다. 재로그인 뒤에도 같은 탭의 기록을 사용하며 다른 계정에는 표시하지 않습니다. 확정 전에는 편집·되돌리기·버리기를 보류합니다.

Admin은 `TASTEGEO_ADMIN_EDIT_OPERATIONS_DIR` 또는 credentials 파일 옆 `edit-operations` 절대 경로에 계정·연결·요청 지문을 원자적으로 먼저 기록합니다. 기존 키의 연결/내용 변경은 DB 요청 전에 거부하며 다른 계정은 404입니다. 최초 기록은 임시 파일 fsync 후 덮어쓰지 않는 원자적 링크로 게시하고 기존 기록을 교체하지 않습니다. Node 프로세스 종료 시 완성된 기록을 재사용합니다.

## DB 준비

운영자가 대상 편집 DB에 [receipt-schema.sql](receipt-schema.sql)을 명시적으로 적용해야 합니다. 런타임은 DDL을 실행하지 않으며 테이블 부재/권한/기록 실패 시 쓰기를 거부합니다. 이미 설치된 스키마에는 무조건 재실행하지 말고 기존 구조와 migration 상태를 확인합니다. 실제 DB 사용자에게 schema USAGE 및 operations SELECT/INSERT 권한이 필요하며 결과 테이블은 외부 공개하지 않습니다.

피처 변경과 `tastegeo_edit.operations`의 결과(생성 ID/추가·수정·삭제 개수)는 같은 PostGIS 트랜잭션에 저장합니다. advisory transaction lock으로 같은 키의 동시 요청을 직렬화합니다. 결과 기록 실패·SQL 실패·커밋 전 프로세스 종료는 데이터와 기록을 함께 롤백하며 커밋 후 응답 유실은 기록된 결과를 돌려줍니다. 결과 재조회는 현재 피처 값이 이후 바뀌었더라도 이전 작업을 다시 적용하지 않습니다.

수정·삭제의 경합 보호에는 기존 durable WFS 잠금 backend도 필요합니다. 이번 격리 시험은 `GEOSERVER_RS_LOCK_SCHEMA=edit_locks`, `GEOSERVER_RS_LOCK_PREFIX=qa`와 [기존 계약의 fixture DDL](lock-schema.sql)을 사용했습니다. 운영자는 자신의 schema/prefix와 권한을 확인해 명시적으로 준비해야 하며 이 fixture를 운영 DB에 자동 실행하지 않습니다.

## Native 계약

`POST /rest/feature-edit-operations/{UUID}`는 WFS 2.0 Transaction XML과 다음 헤더를 받습니다. 일반 WFS 인증·쓰기 정책·레이어 ACL은 그대로 적용됩니다.

- `x-tastegeo-edit-mode`: lookup / execute.
- `x-tastegeo-edit-owner`: Admin이 계정/issuer·전체 연결 설정을 비밀 키로 HMAC한 64자리 16진수 범위.
- `x-tastegeo-edit-digest`: Admin의 레이어·변경 목록·원본·덮어쓰기 선택을 SHA-256한 64자리 값.

Native는 인증 주체와 owner를 결합하고 실제 XML(최상위 Transaction의 재획득 lockId와 명시된 기본 releaseAction=ALL만 제외)도 지문에 묶습니다. lookup은 lockId를 빼고 같은 변경 XML을 전달하며 쓰지 않습니다. 직접 호출자도 오래된 잠금 토큰을 재전송하기 전에 이 결과 조회 절차를 사용해야 합니다. 200은 저장된 WFS TransactionResponse, 202는 결과 미존재, 404는 다른 범위, 409는 다른 내용, 503은 결과 저장소 조회 실패입니다. 정상 execute는 WFS TransactionResponse입니다. 실패는 기존 OWS 예외를 사용하며 Admin은 의도를 보존합니다. 다른 범위/내용의 execute도 결과를 반환하거나 피처를 변경하지 않습니다. 응답은 no-store입니다.

Admin `POST /api/tastegeo/features/transaction`은 기존 layer/changes/overwrite에 `operationKey` UUID를 요구합니다. Admin은 먼저 Native lookup을 실행하고 결과 미존재(202)일 때만 기존 WFS 잠금·원본 비교·Transaction 경로를 수행합니다. 이미 커밋된 작업은 원본 비교 실패로 잘못 분류하거나 새로운 잠금을 얻기 전에 결과를 반환합니다. 새 편집은 기존 충돌 검사와 명시적 덮어쓰기를 따릅니다. TASTEGEO 연결과 지원되는 PostGIS 저장소가 필요합니다. 구 Server나 준비되지 않은 DB에 안전하지 않은 자동 재전송으로 대체하지 않습니다.

## 보존과 한계

키·결과를 자동 만료/삭제하지 않습니다. Admin의 의도 메타데이터와 결과 테이블을 포함해 원본 데이터와 일관된 시점으로 백업해야 합니다. 전체 DB를 과거로 복구하거나 결과를 삭제하면 이전 요청의 중복 방지 보장을 잃을 수 있습니다. Admin 비밀 키/계정 issuer/연결/Native 주체가 바뀐 기록은 자동 채택하지 않습니다. 브라우저 프로필/장비를 바꾸는 초안 이관과 강제 취소는 이번 범위가 아닙니다.

저장 결과의 범위는 실제 행 변경과 TransactionSummary입니다. 기존 프로세스 메모리의 피처 버전 이력·후속 관측 메트릭까지 DB와 원자적으로 복구한다고 주장하지 않습니다. 다중 독립 DB를 하나로 묶거나 직접 SQL 작성자의 변경을 WFS 잠금으로 막지 않습니다. 설치 패키지/운영 DB 마이그레이션을 자동 실행하지 않습니다.
