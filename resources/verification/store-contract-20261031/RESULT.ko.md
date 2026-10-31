# PostGIS 계약·기본키 탐색 구현 및 격리 검증

## PostGIS 공통 계약 대조·기본키 안전성 — 2026-10-31

**SCOPED_POSTGIS_PRIMARY_KEY_DEV_VERIFIED · ASSESS-STORE-001**. 기준 커밋 `57e1847`에서 STORE-001을15개 외부 계약으로 분해하고 Java ResourcePool·REST 두 Controller의 고정 객체와 GeoTools JDBC JAR 해시를 연결했습니다. 기준 GeoServer3.1.0-SNAPSHOT/43aad8a와 실행 WAR fbf8bbc9는 구분합니다. 전체 STORE-001/제품 완료가 아닙니다.

PostGIS 기본키 탐색이 INCLUDE payload 열을 복합키로 오인하던 문제와 자동 탐색이 복합키 일부를 피처 ID로 사용하던 문제를 수정했습니다. 실제 단일 기본키의 첫 키 열만 사용하며 복합키/키 없는 관계는 현재 프로파일에서 명시적으로 거부합니다. 최소권한 DB 역할에서 단일/카탈로그 조회, 값 변경 후 ID 유지,1행 수정·롤백과 거부를 검증했습니다. 영속 형식·운영 스키마·복구 키 변경은 없습니다.

PostGIS 구성 요소 Debug42·Release42·전체 해당 Clippy/Format·서버 개발 Release build를 확인했습니다. 초기 C 로캘의 Unicode 실패는 남기고 해당1건만 별도 ICU DB에서 재검증했습니다. Debug32건과 나머지 성공 게이트를 재실행하지 않았습니다. 정상 서버 빌드의 오래된 WFS 메타데이터로 발생한 E0425는 소스 바이트/캐시를 보존한 채 해당 의존성만 무효화해 빌드부터 재개했습니다. Native SHA256 `81747d8f998558492ee0cc10baeda8b70545fad60c9725c0b781e6df391da057`입니다. GeoServer WFS1.0/1.1/2.0 조회13건 중 Native의 지원 INCLUDE 경로6쌍이 ID·속성·기하 일치하며 익명 요청1건을 거부했습니다. 앞선5쌍은 재사용하고 마지막 ID 조회는 양쪽에 표준 RESOURCEID를 보냈습니다. WFS2 FEATUREID 별칭은 기준200/Native400으로 원문을 보존하고 B-OWS-DATA-MEDIA-PROFILES에 남겼습니다. 복합키의 원본 동작6건도 미구현 경계로 보존합니다.

Admin631 입력·3869 산출물과 기존380검사의 로그 해시가 같아 재사용했습니다. 새 브라우저 인수는 수행하지 않았습니다. 기존17개 통합 receipt는 이전 후보에 고정된 역사 근거로 보존하며, 새 소스 전체의 합격으로 재연결하지 않습니다. 새 기본키 계약만 현재 후보로 증명합니다. 생성된 로드맵은 이 재검증 필요 상태를 표시합니다. 다음에는 기존 공통 계약의 새 Native 재검증 경계와 A-POSTGIS-CONNECTION-LIFECYCLE을 먼저 해결하고 STORE-003/002로 이어갑니다. 복합 FID·로캘·확장 타입/뷰·다중 DB 복구는 분리된 후속 항목입니다.

근거: resources/verification/store-contract-20261031/RESULT.ko.md 및 ASSESSMENT.ko.md. 격리 Server·GeoServer·PostGIS만 실행·종료했고 기존 변경·원본·운영 데이터·유효한 근거를 보존했습니다. 패키지·설치 시험·운영 배포·버전/태그 변경·커밋/푸시는 수행하지 않았습니다.

변경은 기본키 조회 두 문장과 문서/회귀 검사입니다. 소스 롤백에 데이터 마이그레이션이 필요하지 않으며 기존 실행 파일과 근거는 보존했습니다. PostgreSQL INCLUDE 의미는 [공식 pg_index 계약](https://www.postgresql.org/docs/current/catalog-pg-index.html)에 따릅니다.
