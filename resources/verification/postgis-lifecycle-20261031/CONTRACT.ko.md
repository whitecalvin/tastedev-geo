# A-POSTGIS-CONNECTION-LIFECYCLE

기준: Native e33a5a7에서 시작한 변경 후보. GeoServer 3.1.0-SNAPSHOT 소스43aad8a81dec0d5376ad58f7929b3cac60a7dbbb, 고정 WAR revision fbf8bbc9e2c82271c1129fc77effbb09b1f20ae3. 소스와 실행 WAR의 revision을 혼동하지 않는다. 실행 WAR·JDBC 및 후보 해시는 별도 manifest로 연결한다.

## 연결과 취소 계약

- Native는 DNS/TCP/TLS/인증 전체에 기본10초, 양수 connect_timeout이 있으면 해당 값(최대30초)의 제한을 적용한다. SET·테이블/카탈로그 발견을 포함한 초기화 전체 제한은30초다.
- 요청 취소는 연결 획득·세션 준비·BEGIN 대기에도 적용한다. 별도 연결을 사용하는 SQL 취소는5초 제한을 갖는다. 쓰기 재시도·자동 재실행은 추가하지 않는다.
- 스키마와 하위 타입 힌트는 함께 발견한 불변 스냅샷이다. 최초 DB 세션이 끊겨도 힌트를 읽을 수 있다. DDL 변경의 실시간 감지는 별도 계약이며 명시적인 저장소 재로딩이 필요하다.
- sslmode=require의 기존 인증서·호스트 검증과 sslmode=disable의 명시적 평문 선택을 보존한다. downgrade 가능한 모드는 거부한다. pgJDBC require와 이름만 보고 같은 검증 수준이라고 판단하지 않는다. 비교 대상은 verify-full이다.
- 선택 환경 변수 TASTEGEO_POSTGIS_ROOT_CA는 운영체제 신뢰 저장소를 바꾸지 않고 프로세스가 신뢰할 PEM CA를 추가한다. 로컬 절대 경로의 일반 파일만 허용하고1MiB로 제한한다. 잘못된 파일·인증서·호스트는 비밀/경로가 없는 오류로 차단한다. 새 연결과 취소에서 파일을 다시 읽어 인증서 교체 시 구/신 CA를 겹쳐 적용할 수 있다. 기존 세션은 강제 종료하지 않는다.

## 기준 구현과 차이

동결 GeoTools JDBC factory의 Connection timeout은 DBCP 풀의 maxWait 설정이다. Native 전송 연결 전체 시간과 단위/효과를 동일하게 취급하지 않는다. 전용 요청 연결과 유한 제한을 Native 안전 정책으로 유지한다. pgJDBC 연결 제한·취소 정책은 고정 JAR로 직접 측정하고, 실제 GeoServer HTTP DB 중단·재시작 결과와 구분한다. 현재 DB 오류의 HTTP 상태/예외 문서 차이는 결과에서 숨기지 않는다.

참고: [pgJDBC 연결 옵션](https://jdbc.postgresql.org/documentation/use/), [tokio-postgres connect_timeout 범위](https://docs.rs/tokio-postgres/latest/tokio_postgres/config/struct.Config.html#method.connect_timeout). 세부 기준은 이 폴더의 고정 JAR javap 출력과 실제 실행 결과다.

## 재현과 경계

setup.py는 새 루프백 cluster를 만들며 기존/운영 DB를 사용하지 않는다. private/environment.json은 Git에서 제외한다. 상태 변경 전 marker와 data_directory를 확인한다. gates.py의 성공 단계는 로그와 입력 해시로 확인해 재사용하며 전체를 무조건 다시 실행하지 않는다. reference-live.py는 고정 원본의 새 사본만 사용한다. 실제 Server HTTP 중단/복구는 http-lifecycle.py, JDBC/TLS 취소는 tls-probes.py, 같은 Server 프로세스의 인증서 교체는 tls-http.py로 분리한다.

원본·운영 설정·운영 데이터·샘플·복구 키·이전 근거를 변경하지 않는다. 이 단위는 풀링/풀 상한 구현, 임의 DDL 재발견, 전체 WFS 쓰기 프로파일, 전체 제품/공식 QA, 패키지·설치·운영 배포의 완료를 의미하지 않는다.
