# 일반 WFS와 명시적 버전 이력의 ID 계약

## 확인한 제품 결함

Native06757efc의 단일 기본키·INCLUDE 회귀에서 WFS1.0/1.1의 조회·쓰기·DB 오류 롤백·익명/읽기 권한은 통과했다. 이어진 WFS2 삽입은 실제 행 single_baseline.9를 저장하고도 single_baseline.9-v3를 반환했다. 원본 single-key-06757efc.json 및 응답63을 보존했다. 이때 남은 행은 격리 DB 경로·표식·행 내용 확인 후 WFS1.1로만 삭제했고 원래2행 해시를 복원했다(single-key-failed-insert-cleanup.json).

WfsOwsHandler::new가 모든 트랜잭션 저장소에 메모리 FeatureVersionManager를 암묵적으로 붙인 것이 원인이다. 이 관리자는 물리 ID가 재사용돼도 기존 이력의 후속 버전을 생성한다. 결과 XML만 교정하면 저장된 멱등성 결과와 실제 응답이 달라질 수 있으므로 직렬화 후 치환으로 처리하지 않았다.

## 실제 제품 변경

- 일반 WFS 핸들러의 기본 이력 관리자를 없애 실제 저장소 ID 계약을 사용한다. Capabilities의 두 버전 이력 기능도 설정에 맞춰 FALSE다.
- with_version_manager 및 GEOSERVER_RS_FEATURE_HISTORY_PATH를 통한 명시적 이력 설정은 유지한다. 스냅샷·전후 버전·retired 탐색, 영속 파일·재시작 연결과 보존 정책은 삭제하지 않았다.
- 기존 명시적 버전 이력 HTTP 테스트3개는 설정을 명확히 하도록 바꿨다. 별도 실제 DB ResourceId 프로필은 이미 명시적 관리자를 사용한다.
- 기본 프로필에는 같은 키 삭제/재삽입3회, 반환 ID, 현재 GML/JSON 내용, Capabilities를 묶은 HTTP 회귀를 추가했다.
- 변경 생산 입력은 Server lib.rs 하나다(core-profile-source-delta.json). PostGIS·공유 키/영수증·Admin 입력은 그대로이며 대응 성공 근거를 보존한다.

## 검증과 재개 경계

기존 전체 Debug1231/37 ignored는 수정 전 소스의 기록이다. 실행 중이던 부분 Release는 소스 편집 전에 소유 프로세스 트리만 중지하고 로그·캐시를 남겼다(composite-phase-core-profile-invalidation.json).

현재 서버 Debug 전체 검사는1회 진행했다. 소켓/IdP 실행 권한으로 실패한3개는 같은 SHA 바이너리에서 정확히 해당3개만 허용된 격리 환경으로 재실행해 통과했다(server-debug-permission-retry.json). 나머지 결과와 소스 입력이 확인되기 전에는 전체 통과로 표시하지 않는다.

core-profile-pipeline.py는 검증된 Debug 범위를 재사용하고 Server Release·엄격 Clippy·개발 실행 파일 빌드를 순서대로 진행한다. 새 Native 캡처 후 single-key-preservation.py --version 2.0.0으로 원래 실패 조건과 기준 GeoServer의 해당 미실행 부분만 재개한다. 이전 두 레거시 버전 원본 기록은 덮어쓰지 않는다.

아직 새 실행 후보·단계 통합 인수 결과가 없으므로 B 전체 또는 제품 전체 완료가 아니다. 패키지·설치·운영 배포·버전·태그 변경은 하지 않는다.

현재 Debug 범위는 server-debug-qualified.json으로 통과했다. 전체 lib285 성공, 권한 재개3, 신규 회귀 fixture 수정 후1, 나머지 바이너리17이며 ignored9는 실행 성공으로 세지 않는다. Native06757efc의 전체 Server 원본도 정확한 해시로 재구성해 기본 이력 초기화 외 생산 코드가 동일함을 확인했다(core-profile-production-delta.json). Release runner33049 및 단계 다른 컴포넌트 Release runner62205가 남아 있다.
