# PostGIS 연결 생명주기 검증 결과

**SCOPED_POSTGIS_LIFECYCLE_DEV_VERIFIED · A-POSTGIS-CONNECTION-LIFECYCLE**

e33a5a7에서 시작했습니다. 작업 중 다른 세션이 출시 준비 커밋0134543으로 버전을0.2.32로 변경했으며 이를 보존했습니다. 이번 실행의 Native는 `5f130f7cb926f6ad2d840f3a0e4907d1f8262383b95c31404c573275e9083589`입니다. 고정 기준은 GeoServer3.1.0-SNAPSHOT 소스43aad8a, 실행 WAR fbf8bbc9이며 두 revision을 구분합니다. 컴파일 입력·후보·고정 런타임 라이브러리·Admin 산출물은 각각 manifest로 연결했습니다.

## 수정한 결함과 사용자 동작

1. TCP 연결만 제한하던 문제를 수정해 DNS/TCP/TLS/인증 전체에 기본10초, 양수 connect_timeout(최대30초)의 제한을 적용했습니다. 저장소 초기화 전체는30초, SQL 취소 전송은5초 제한입니다.
2. 연결 획득·세션 준비·BEGIN 대기에서도 요청 취소를 처리합니다. 취소나 중단 뒤 쓰기를 자동으로 재실행하지 않습니다.
3. 최초 DB 세션 종료 뒤 직접 저장소 API의 스키마 하위 타입 조회가 영구 실패하던 문제를 수정했습니다. 스키마와 함께 불변 힌트를 보관합니다. 실제 WFS HTTP는 이전 후보에서도 상위 스키마 캐시 덕분에 복구됐으므로 HTTP 장애를 새로 고쳤다고 주장하지 않습니다.
4. 기존 인증서·호스트 검증과 평문 명시 선택을 유지하며 선택적인 프로세스 CA 파일을 지원합니다. CA 오류는 차단하고 새 연결·취소 시 다시 읽습니다. 같은 Server 프로세스에서 인증서 교체와 CA 파일 오류 후 정상 복구를 확인했습니다. 운영체제 신뢰 저장소는 변경하지 않았습니다.

## 검증

| 범위 | 결과 |
|---|---|
| 변경된 전송·저장소 전체 적용 Debug |50건 통과|
| 같은 범위 Release |50건 통과|
| 최소권한 DB 기본키/메타데이터/취소·기존 편집·롤백 |위50건에 포함, 중복 합산하지 않음|
| Native / 고정 GeoServer JDBC TLS |8쌍 통과: 신뢰 성공·취소 후 재사용·잘못된 CA·호스트 거부·인증서 교체|
| 고정 JDBC 무응답 인증·TLS |명시적 loginTimeout 설정2조건의 유한 실패 확인|
| 실제 Server / GeoServer HTTP |DB 중단·재시작·취소 후 재조회14건, Native TLS5건, GeoServer TLS6건|
| Clippy/Format·개발 Release Server 빌드 |통과|
| Admin |380검사와 린트는 버전 외 의미·의존성 및 기존 산출물 해시 확인 후 재사용. 버전 표시는 빌드 입력이므로 새0.2.32 production-equivalent 빌드, ID Jra2X8n7RyXMt9HfjrTeo|

모든 DB는 새 루프백 소유 cluster이고 상태 변경 전 DB marker/data_directory를 확인했습니다. 정상 TLS HTTP의 피처 값은 Native와 GeoServer가 일치했습니다. 중단·인증서 교체 전후 테이블 행 해시는 유지됐습니다. 소유 Native·두 GeoServer·PostGIS는 종료했으며 사본과 캐시를 보존했습니다.

## 호환성 제한

- GeoTools Connection timeout은 풀 대기 제한이고 Native는 연결 전체·초기화 제한입니다. 풀 동등성/풀 크기 구현 완료를 주장하지 않습니다.
- 잠긴 테이블 조회 중 HTTP 연결 종료 시 Native는 약113ms에 SQL 대기를 취소했습니다. GeoServer는 관찰한 약5.7초 안에는 취소하지 않았으며 소유 잠금을 해제한 뒤 정상 조회를 확인했습니다. SQL 취소 자체의 정상성은 별도 JDBC/Native 검사로 확인했습니다.
- DB 중단 시 WFS 오류의 HTTP 상태·XML 예외 차이는 유지합니다. 요청의 정상·실패 판단이 같다고 전체 응답 동등성으로 계산하지 않습니다.
- Native require는 기존의 신뢰·호스트 검증을 유지하며 GeoServer/JDBC VERIFY_FULL과 비교했습니다. JDBC require와 같은 보안 의미라고 표시하지 않습니다. GeoServer는 신뢰 설정 변경 뒤 풀을 명시적으로 reload했고 Native는 새 전용 연결마다 CA 파일을 읽었습니다.
- DDL 자동 재발견, 전체 WFS 쓰기/복구 프로파일, 전체 공통 계약·전체 제품·공식 QA는 이번 결과로 승격하지 않습니다. 이전 후보의 근거는 원래 해시와 판정을 보존합니다.

## 준비 실패와 재개

소유 cluster의 재시작 포트 누락, Cargo 공유 잠금 오류, 새 테스트의 SDK 라이브러리 경로 누락, CA 인증서를 서버 인증서로 사용한 fixture, TLS HTTP 필수 reader 토큰 누락, GeoServer PUT의 연결 매개변수 전체 교체와 한국어 진단 판독을 구분해 기록했습니다. 제품 검증을 완화하지 않고 실패한 단계만 수정·재개했습니다. GeoServer의 매개변수 누락 실패를 TLS 거부 근거로 계산하지 않았습니다. 원시 로그/응답과 정규화 관계는 raw-evidence.zip 및 manifest에 보존했습니다.

근거의 진입점은 summary.json, checkpoint.json, CONTRACT.ko.md 및 현재 로드맵입니다. 사용자 변경 사항은 docs/releases/next.md의25개 지원 언어에 기록했습니다. 이 세션은 패키지·설치 시험·운영 배포·버전/태그 변경·커밋/푸시를 실행하지 않았습니다. 다른 세션의 출시 작업과 이번 개발 검증 후보를 구분합니다.

생성된 로드맵의 다음 실행 단위는 A-REFERENCE3-REVALIDATION입니다. 새 전송/저장소 소스와 동시 세션의 버전 변경으로 기존 후보 receipt가 무효화된 상태이며, 확인된 새 공통 회귀 실패를 의미하지 않습니다. 이번 생명주기 receipt만 현재 후보에 연결합니다.
