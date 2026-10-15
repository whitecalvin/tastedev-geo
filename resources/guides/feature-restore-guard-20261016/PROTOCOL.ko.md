# 복구 세대와 저장 작업 조회

현재 계약은 단일 Native Server/PostGIS와 영속 Admin 의도를 대상으로 한다. 버전은 0.2.8로 유지한다.

## 세대 준비와 백업 복원

1. `tastegeo_edit.operations`와 durable WFS 잠금 설정을 준비한다. 이어 [명시적 migration](recovery-schema.sql)으로 `tastegeo_edit.recovery` 한 행을 설치한다. 런타임 DDL은 없다.
2. App DB 사용자는 recovery 테이블 SELECT 및 행 잠금에 필요한 UPDATE 권한이 있어야 한다(PostgreSQL은 FOR SHARE에 UPDATE 권한을 요구한다). 최소 권한은 `GRANT SELECT, UPDATE(singleton) ON tastegeo_edit.recovery TO 편집역할`이며 generation 변경 권한은 운영자가 보유한다. 이 시험의 DB 계정은 격리 fixture 소유 계정이며 별도 최소 권한 DB 역할의 수용 시험을 뜻하지 않는다.
3. 운영자가 생성한 소문자 UUID를 DB `generation`과 Native `TASTEGEO_EDIT_RECOVERY_GENERATION`에 동일하게 설정한다. 설정 누락·DB 세대 불일치·권한/테이블 누락은 쓰기 거부다.
4. 일반 프로세스/DB crash 재시작에서는 같은 세대를 유지한다. 피처와 결과의 같은 트랜잭션이 복구되므로 같은 요청 결과를 재조회할 수 있다.
5. **백업 복원 전에는 모든 쓰기와 Native를 중단하고 외부에 새 세대를 기록한다.** 데이터와 결과를 같은 snapshot에서 복원하고 DB 세대를 새 값으로 바꾼 뒤 동일 외부 세대로 Native를 재시작한다. Admin 의도·DB 결과·원본 데이터의 snapshot/해시를 보관한다. 복원 중 쓰기 개방을 금지한다.
6. 옛 세대를 가진 요청은 조회/실행 모두 차단한다. 완료 결과를 확인하지 못했다고 새 UUID/새 세대로 기존 변경을 자동 제출하지 않는다. 작업자가 복원된 현재 데이터를 검토하고 별도 새 편집으로 결정한다.
7. DB만 과거 복원하고 외부 세대를 보존하면 세대가 달라 실패한다. **외부 설정과 DB를 같은 옛 세대로 함께 되돌리거나 복원 후 세대 갱신을 생략하면 자동으로 탐지할 수 없다.** 이 계약은 임의 손상·운영자 프로토콜 위반·수동 재작성 요청을 판별하는 백업 무결성 인증이 아니다. 백업 manifest와 일관된 복원은 운영자 책임이다.

PostGIS의 연결이 닫혔으면 durable WFS 잠금 저장소도 다음 명시적 작업 전에 5초 한도 내에서 재연결하고 기존 테이블을 확인한다. 실패한 SQL/COMMIT 자체는 자동 재실행하지 않으며 DB에 남은 정상 lease를 지우거나 채택하지 않는다.

DB 세대는 쓰기 트랜잭션에서 `FOR SHARE`로 확인한다. 세대 변경은 진행 중 쓰기의 커밋/롤백까지 기다린다. 키 advisory lock·피처 변경·결과 기록은 같은 트랜잭션을 유지한다. 조회는 읽기 전용 트랜잭션을 사용한다.

## Admin / Native API

- `GET /api/tastegeo/features/operations?prepare=true&layer=ws:name`: 선택 연결의 schema와 Native/DB 세대를 검증해 `{generation}` 반환. 쓰기 없음.
- `POST /api/tastegeo/features/transaction`: 기존 body에 `operationKey`와 `generation` 필수. 브라우저는 준비한 세대를 엄격한 sessionStorage 저장 의도에 먼저 보관한다. 옛 의도에 새 세대를 자동 보충하지 않는다.
- `GET /api/tastegeo/features/operations`: 현재 계정/issuer와 전체 선택 연결에 묶인 작업 목록. key/layer/generation/createdAt만 반환하며 본문·XML·인증정보는 노출하지 않는다. 정렬 key 기준 50건·`after` cursor/`next`, 디렉터리 scan 상한8192. 자동 삭제 없음.
- `GET /api/tastegeo/features/operations?key=UUID`: 영속된 원래 XML로 **lookup만** 실행한다. `completed`와 최초 counts/IDs, `unconfirmed`(결과 없음), `blocked`(세대/본문 불일치), `unavailable`(DB/결과 접근 실패)를 구분한다. `unconfirmed` 조회가 execute를 실행하지 않는다. 타 계정/다른 연결/없는 기록404, 세션 없음401.
- 기존 Native broker에 mode `generation`과 헤더 `x-tastegeo-edit-generation`을 추가했다. generation mode는 레이어 식별용 Transaction XML을 파싱하되 실행하지 않고 조회하며 OWS 인증/쓰기 정책을 유지한다. lookup/execute는 외부 세대와 헤더가 다르면409, 준비되지 않은 DB는503이다. XML digest에도 세대를 포함해 과거 결과를 새 세대 요청으로 채택하지 않는다.
- 기존 표준 `/wfs` 클라이언트의 요청에 복구 세대를 자동 주입하지 않는다. 이 계약은 Admin 및 명시적으로 broker를 사용하는 호출자 대상이다.

## 보존·실패

기존 세대 없는 Admin 의도와 DB 결과는 삭제하지 않는다. 새 broker 실행에는 사용하지 않으며 운영자 확인 대상이다. 결과 query XML은 별도 원자적 no-overwrite 파일에 기록한다. 기록 실패는 upstream 쓰기 전에 차단한다. schema가 바뀌어 편집 재전송 준비가 실패해도 작업 조회는 보존된 원래 XML을 사용한다.

Admin 비밀 키/계정 issuer/연결의 안정성, 로컬 filesystem의 원자적 hardlink 보장이 필요하다. 임의 상태 파일 손상·다중 노드·전원/저장장치 장애·피처 이력/메트릭의 원자성까지 보장하지 않는다. 기록을 임의 삭제하거나 완료 데이터를 자동 되돌리는 기능은 없다.
