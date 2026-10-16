# 복구 유지보수 계약

이 기능은 TASTEGEO의 명시적 확장이다. GeoServer 호환 REST나 백업 복원 실행 API로 표시하지 않는다. 단일 Native와 같은 PostGIS DB의 편집 경계를 다룬다.

## 설치와 상태

운영자가 모든 쓰기를 중단한 상태에서 기존 결과·세대 테이블에 [migration](maintenance-schema.sql)을 적용한다. 애플리케이션은 DDL을 실행하지 않는다. 기존 행과 결과는 보존하며 초기 상태는 `maintenance`다. Native의 `TASTEGEO_EDIT_RECOVERY_GENERATION`과 DB 세대는 복원 시 별도로 관리한다.

상태 흐름은 `normal → maintenance → needs_verification → verified → normal`이다. `begin`은 정상 또는 검증 통과 상태를 다시 닫는다. `rotate`는 닫힌 상태에서 새 소문자 UUID를 지정하며 현재·감사 기록에 남은 세대의 재사용을 거부한다. `verify`는 외부 세대 일치와 결과 테이블의 필수 열·조회 권한을 확인한다. `resume`은 검증 통과 상태에서 같은 조건을 다시 확인하고 쓰기를 연다. 검증 전 재개·건너뛰기·자동 재개는 없다.

모든 변경은 현재 `revision`을 요구한다. DB 행의 배타 잠금 아래 revision을 비교하고 상태와 `recovery_events`의 수행자 해시·시각·작업·세대를 같은 트랜잭션에 기록한다. 오래된 revision과 전이 조건 오류는 409다. DB·권한·감사 기록 실패는 503이며 상태 갱신도 롤백한다. 응답이 유실되면 상태를 다시 조회하고 새 revision으로 작업 여부를 결정한다. 실패한 제어 요청을 자동 재실행하지 않는다.

Native 복구 설정이 활성화된 PostGIS WFS 쓰기는 트랜잭션 시작 때 `normal`과 외부 세대를 `FOR SHARE`로 검사한다. 기존 브로커의 키 claim·결과 기록도 같은 검사로 보호한다. `begin`은 이미 공유 잠금을 잡은 저장의 커밋/롤백까지 기다리며, 그 뒤 시작하는 쓰기는 거부한다. 제어 요청의 잠금 대기는 5초, statement는 10초로 제한하며 시간 초과는 성공이 아니다. 표준 WFS 잠금 해제가 실패한 경우 기존의 유한 lease 만료가 적용된다.

복구 설정을 사용하지 않는 기존 표준 WFS 및 다른 DB·직접 SQL 작성자까지 전역 차단한다고 주장하지 않는다. 복원을 시작하기 전 관련 작성자를 모두 중단해야 한다.

## 운영자 순서

1. Admin 피처 편집의 **운영자 복구 점검 → 복구 상태 조회 → 쓰기 중단**을 실행한다. 응답 유실이면 조회로 `maintenance`를 확인한다. 확인되지 않은 중단을 근거로 복원을 시작하지 않는다.
2. 모든 Native·직접 SQL·다른 작성자를 종료하고 원본 데이터·결과·Admin 의도·외부 세대 설정을 별도 보존한다. 백업 복원은 별도 운영 절차로 실행한다. 이전 DB의 `normal` 상태를 복원한 채 Native를 실행하지 않는다.
3. 복원된 DB를 닫힌 상태로 준비하고 사용하지 않은 새 UUID를 외부에 기록한다. 데이터와 결과는 같은 snapshot을 사용한다. 필요 시 작성자를 차단한 관리 전용 실행 환경에서 새 세대로 전환한다.
4. **세대 전환**을 실행한다. 새 DB 세대가 외부 설정과 달라지면 쓰기는 계속 차단된다. 외부 설정을 새 값으로 변경하고 Native를 재시작한다. UI는 환경 설정·서비스·설치 패키지를 임의로 수정하지 않는다.
5. 상태의 외부 세대 일치를 확인하고 **복구 점검**을 실행한다. 백업 manifest와 복원 데이터의 내용 대조는 운영자가 별도로 수행한다. 이 점검은 전체 레이어·결과 내용의 무결성 인증이 아니다.
6. 검증 통과 상태에서 **쓰기 재개**를 명시적으로 실행한다. 이전 세대 요청은 새 세대를 부여해 자동 재전송하지 않는다.

동일한 옛 외부 설정과 DB를 함께 되돌리는 복원은 이 프로토콜로 자동 식별하지 못한다. 감사 기록 자체까지 과거로 복원했으면 과거 세대의 전체 목록도 보장되지 않으므로 외부에서 사용하지 않은 새 UUID를 생성해야 한다.

## API와 권한

- Admin `GET /api/tastegeo/features/recovery?layer=ws:name`: 관리자만 현재 선택 연결의 상태를 조회한다.
- Admin `POST /api/tastegeo/features/recovery`: `{layer, action, revision, binding, generation?}`. `action`은 begin·rotate·verify·resume이다. 조회 응답의 binding은 계정·전체 연결·레이어·revision을 서명하며 대상이 바뀐 요청을 upstream 전송 전에 거부한다. 현재 계정 owner 검사도 거치며 결과는 Admin 감사에도 남는다.
- Native 기존 `POST /rest/feature-edit-operations/{uuid}`에 `x-tastegeo-edit-mode: recovery`, `x-tastegeo-recovery-action`, `x-tastegeo-recovery-revision`, rotate 시 `x-tastegeo-recovery-generation`을 사용한다. 기존 owner·digest 헤더와 레이어를 식별하는 WFS Transaction descriptor가 필요하다. descriptor는 실행하지 않는다. Native `administrator` 역할과 정상 WFS 권한 검사를 모두 요구한다.
- 제어 상태는 `{generation, phase, revision, externalMatches}`이며 캐시하지 않는다. Native 주체와 Admin 계정에서 유도한 해시가 DB 수행자 식별자다. DB 역할은 recovery SELECT/UPDATE, recovery_events INSERT와 기존 피처·결과 권한이 필요하다.

## 차단된 초안 검토

**차단된 초안과 현재 데이터 비교**는 원래 요청의 계정·현재 연결·레이어 기록을 확인하고, 새 세대에서 현재 피처를 읽는다. 같은 세대의 미확정 요청을 새 키로 바꾸는 우회로는 제공하지 않는다. 원본·요청·현재 값을 보여주고 선택은 처음에 모두 해제한다. 현재 없는 수정·삭제는 선택할 수 없다. 추가는 이미 반영된 데이터가 복원 DB에 있을 수 있으므로 사용자가 별도로 대조해야 한다.

명시적으로 선택한 변경만 현재 피처를 원본으로 삼아 새 UUID·새 세대·덮어쓰기 false로 준비한다. 이전 요청은 계정·연결·탭별 엄격한 저장소에 보존한다. 보존 실패나 한도 초과이면 새 요청을 준비하지 않는다. 준비만으로 네트워크 쓰기는 실행하지 않는다. 저장 시 기존 WFS 잠금과 현재 값 재비교를 적용하므로 검토 후의 동시 수정도 충돌로 처리한다. 브라우저 프로필 삭제·디스크 손상·프로필 이관 복구를 보장하지 않는다.
