# 복구 점검 명세와 복원 일관성 계약

이 기능은 단일 Native/PostGIS의 명시적 확장이다. 백업 생성·복원 실행 API나 모든 백업/DB 객체의 무결성 인증이 아니다. 설치 패키지는 사용자 담당이다.

## 적용과 권한

모든 작성자와 Native를 중단하고 이전 migration 이후 `consistency-schema.sql`을 운영자가 적용한다. 런타임 DDL은 없다. 초기 상태를 maintenance로 닫는다. recovery_targets에 **모든 보호 대상 피처 테이블**을 등록한다. operations는 필수이며 피처 최소1개, 전체 최대32개다. logical identity는 최초 생성한 UUID를 해당 DB의 일관 복원에서 유지한다.

일반 영속 테이블만 지원하고 RLS/상속·분할은 거부한다. 최소 역할 예시는 `minimum-role.sql`이다. 애플리케이션에 schema USAGE, 등록 테이블 SELECT, 실제 편집 테이블 DML, 연결된 시퀀스 USAGE/SELECT, operations SELECT/INSERT, recovery SELECT/UPDATE, events SELECT/INSERT, spec/targets SELECT와 잠금 함수 EXECUTE를 부여한다. DDL·소유권·superuser·BYPASSRLS·결과 UPDATE/DELETE·대상 등록 변경은 필요하지 않다.

SHARE 테이블 잠금에는 SELECT 이상의 권한이 필요하므로 운영자 소유 `lock_recovery_targets()`를 설치한다. 인자/호출자 SQL을 받지 않고 고정 search_path와 완전 수식 이름, PostgreSQL format의 식별자 인용으로 등록 대상만 잠근다. PUBLIC EXECUTE는 취소하고 역할에 명시적으로 허용한다. 함수와 registry는 신뢰된 운영자만 변경할 수 있어야 한다.

## 검사 내용과 한도

대상 이름과 논리 DB identity, 열 순서/형식/nullable/identity/generated/default/collation 이름, 제약식과 인덱스 정의, 전체 행 수와 행 내용 SHA256 다중집합 지문, 소유된 serial/identity 시퀀스의 last_value/is_called를 기록한다. UTC·ISO DateStyle·extra_float_digits3·hex bytea를 고정한다. 행은 손실 없는 PostgreSQL composite record text(t::text)로 표현하고, 행 순서는 C 정렬한 고정 길이 SHA256으로 정규화한다. row_to_json의 geometry M 누락을 피한다. 명세 version2/rowEncoding=postgres-record-text-v2를 포함하며 이전 version1 명세로 점검/재개하지 않는다. 정상 원본에서 새 명세를 만든 뒤 새 일관 백업을 준비해야 한다. 중복 행도 개수에 반영된다. 최종 명세는 PostgreSQL jsonb::text의 UTF8 bytes에 SHA256을 적용한다. 내려받은 JSON 파일 자체의 SHA256과 payload의 manifestDigest는 구분한다.

테이블당 최대100000행·직렬화 내용16MiB, 최대32테이블·최종 명세256KiB, lock_timeout5초·statement_timeout10초·전체 snapshot future20초를 적용한다. 중단 후 진행 중 SQL의 statement 제한/롤백 대기가 추가될 수 있다. 초과·권한·스키마·SQL 실패는 성공으로 처리하지 않으며 쓰기를 열지 않는다. 대형 운영 DB에 무제한 스캔을 적용하지 않는다.

행 잠금 recovery FOR UPDATE와 등록 대상의 SHARE 잠금 안에서 capture/verify/resume을 수행한다. 등록 목록과 identity도 SHARE 잠금으로 고정한다. 정상 애플리케이션 쓰기는 recovery 공유 행 잠금으로 제어되고 직접 SQL의 대상 테이블 변경도 검사가 끝날 때까지 기다린다. 외부 작성자/직접 시퀀스 조작은 운영자가 중단해야 한다. 트리거·함수 구현, 권한/소유권, 수동 비소유 시퀀스, 대형 객체/외부 파일, 미등록 테이블, 물리 디스크/PITR/다중 노드를 인증하지 않는다.

## 운영 순서

1. 관리자 상태 조회 후 begin으로 쓰기를 닫고 모든 외부 작성자를 중단한다.
2. maintenance에서 capture로 명세를 기록하고 내려받은 명세와 SHA256을 DB 백업과 **별도로** 보관한다. capture는 명시적 기준선 교체이며 복원본에서 새 기준선을 만들어 불일치를 승인하는 수단으로 쓰지 않는다.
3. capture 이후 등록 데이터/결과/시퀀스/구조를 바꾸지 않고 모든 Native를 종료한 뒤 데이터와 결과·명세를 같은 snapshot으로 백업한다. 감사/세대/외부 설정과 Admin 의도도 보존한다.
4. 운영 절차로 별도 복원한다. 이전 normal 상태로 Native를 시작하지 않는다. 닫힌 상태와 완전한 등록 목록을 준비하고 외부에 사용 이력이 없는 새 세대를 기록한다.
5. rotate → 외부 세대 설정 변경 → Native 재시작. DB 백업과 별도로 보관한 SHA256을 입력하고 verify한다. DB의 manifestDigest를 자동 복사해 승인하지 않는다.
6. MATCH와 verified 상태를 확인한 뒤 별도의 resume을 실행한다. resume도 전체 검사를 다시 수행하므로 점검 후 데이터/결과/구조/시퀀스 변경은 needs_verification으로 닫힌다. 이전 요청은 새 키/세대로 자동 재실행하지 않는다.
7. CONTENT_MISMATCH면 비교 대상과 원본 backup 선택을 확인하고 **같은 백업의 전체 대상**을 복원한다. 권한/한도/등록 오류이면 원인을 고친 뒤 상태를 다시 조회한다. 확인되지 않은 커밋/응답은 자동 재시도하지 않는다.

## API

기존 관리자 recovery API에 capture를 추가한다. POST body는 기존 layer/action/revision/binding/generation에 verify/resume용 expectedManifest(소문자64hex)를 더한다. Native 헤더는 `x-tastegeo-recovery-manifest`다. 상태에 manifest, manifestDigest, observedManifest, check를 추가한다. 계정·전체 연결·레이어·revision HMAC과 Native administrator/WFS 권한을 유지한다.

내용 불일치는 HTTP200의 **검사 결과**이며 check!=MATCH, phase=needs_verification, 새 revision/감사 이벤트가 원자적으로 기록된다. 200만으로 쓰기 재개 성공을 판정하지 않는다. 잘못된 revision/전이·미지원 대상/한도는409, DB/권한/잠금/중단 오류는503이고 해당 트랜잭션은 롤백된다. 상태/결과는 no-store다. 미래 DB의 데이터 변경이나 백업 선택 자체를 자동 인증하지 않으며 외부에 보관한 기준선과 운영 절차가 신뢰 경계다.
