# 복합 문자 키 중단·잠금·레거시 쓰기

Native205c31cf의 실제 격리 업무 결과다. 새로운 Rust 변경이나 Native 재컴파일은 하지 않았다. 기존 후보의 기록·키·세대·원본 데이터와 과거 실패를 보존했다.

## 실제 저장 중단

추가한 문자 기본값 키 행의 AFTER UPDATE에서만 20초 지연하는 격리 DB 트리거를 사용했다. pg_stat_activity의 store_app UPDATE/PgSleep, 변경 전 값/xmin2491, 완료 기록0, mutation 예약1을 확인한 뒤 실행 경로·SHA가 맞는 Native PID 하나만 강제 종료했다. 브라우저는503을 받았고 DB 연결 정리 후 행/xmin·완료 기록이 원래 상태였다. 지연 트리거는 제거했다. 서버 재시작 후 결과 조회는 unconfirmed이며 실제 행을 바꾸지 않았다. 원래 키·원래 본문으로 명시적 재시도해 completed/updated1을 확인했다.

근거: literal-crash-observation.json, literal-crash-drained.json, browser-literal-crash-intent.json, browser-literal-crash-recovery.json. 강제 종료에 따른 runtime watchdog exit1은 의도한 장애 관찰이며 테스트/컴파일 실패와 구분한다.

## 잠금 중단과 자연 만료

처음30초 잠금은 재시작 조작 후 이미 만료되어 만료 전 보호를 판정할 수 없었다. 해당 기록을 보존하고 별도120초 잠금으로 유효 구간을 확보했다. 정확한 문자 FID 잠금 획득 → 해당 Native만 강제 종료 → 동일 후보/DB 재시작 → 기존 토큰을 주지 않은 편집자의 새 저장은409 FEATURE_LOCK_FAILED. 토큰·시계·expires_at을 바꾸지 않고 실제 잠금1→0 자연 만료를 관찰했다. 차단된 같은 작업 키로 재시도200, 다시 보내도 xmin동일로 물리적 중복 쓰기가 없었다. 임시 행은 API로 삭제했다.

근거: literal-lock-crash-120.json, browser-literal-lease120-before-expiry.json, literal-lock-natural-expiry.json, browser-literal-lease120-after-expiry.json, literal-lease-retry-xmin-after.json, browser-literal-crash-cleanup.json. 원시 토큰은 private에만 보존했다.

## 세 버전 쓰기와 기준의 제한

현재 Native에서 문자 기본값+identity 조합은 WFS1.0/1.1/2.0 CRUD·실제 두 번째 INSERT CHECK 실패의 원자적 롤백·reader 거부를 통과했다. 고정 GeoServer는 같은 조합의 첫 INSERT를 'Column tenant is not generated'로 거부했다. literal-write-205c31cf.json의 FAILED와 기준 XML/로그를 보존한다. Native의 추가 지원을 기준과 동일하다고 표현하거나 기준의 제한을 따라 기능을 제거하지 않는다.

공통 지원인 문자+bigint 표에서는 Native/고정 GeoServer 모두 세 버전의 생성→조회→수정→삭제, 실제 쉼표 키 수정/원래 값 복원, DB CHECK 실패 시 앞선 UPDATE까지 롤백, reader 거부가 성공했다. 생성 nonce와 sequence 차이는 동일 값 비교 대상이 아니다. literal-common-write-205c31cf.json에6 프로필과 원시73응답을 보존한다.

## 발견한 실제 제품 격차와 진행

기존 '내 저장 작업'은 미확정 결과를 조회할 수 있지만 브라우저 초안이 사라졌을 때 원래 변경 내용을 화면에서 복원할 수 없었다. 현재 Admin 제품 코드에 선택적인 원래 요청 영속화, 본인/대상/세대·요청 digest 검증, 미확정 요청만 복원하는 읽기 API와 명시적 복원 버튼을 구현 중이다. 예전 XML만 있는 기록은 덮어쓰지 않고 조회 전용으로 보존한다. 복원은 쓰기를 실행하지 않으며 기존 저장 경로의 잠금·충돌·세대 검사를 재사용한다. 새 Admin의 실제 UI 인수 전까지 이 추가 기능을 검증 완료로 올리지 않는다.

패키지·설치·운영 배포·버전/태그·커푸는 수행하지 않았다.
