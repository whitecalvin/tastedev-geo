# ASSESS-STORE-001 — PostGIS 외부 계약 대조

기준은 GeoServer3.1.0-SNAPSHOT 소스43aad8a입니다. 실행 WAR fbf8bbc9와 GeoTools36 JDBC JAR는 별도 해시로 고정했습니다. Java/GeoTools 내부 구현 전체가 같다고 가정하지 않습니다. 기존 조사 항목221개를 완성률로 사용하지 않습니다.

| 계약 | 범위 | 현재 판정 | 남은 실행 단위 |
|---|---|---|---|
|PG-CONNECT-001|연결 식별·비밀 참조·TLS|부분 구현|A-POSTGIS-CONNECTION-LIFECYCLE|
|PG-DISCOVERY-001|단일 기본키·INCLUDE|이번 범위 검증|이 범위 검증 근거 참조|
|PG-DISCOVERY-002|복합키·키 없는 관계|안전한 거부 검증|B-POSTGIS-COMPOSITE-FIDS|
|PG-SCHEMA-001|자료형·nullable·generated/default/identity|부분 구현|B-POSTGIS-TYPE-DISCOVERY-PROFILES|
|PG-QUERY-001|조회·projection·정렬·paging·stream|변경 관련 기존 단위/실DB 검사|B-OWS-DATA-MEDIA-PROFILES|
|PG-FILTER-001|공간·시간·함수 필터|부분 구현|B-POSTGIS-TYPE-DISCOVERY-PROFILES|
|PG-LOCALE-001|문자열 대소문자·콜레이션|C/ICU 전제 차이 관찰|B-POSTGIS-COLLATION-PARITY|
|PG-JOIN-001|동일 백엔드 조인|계획기 단위 범위|B-POSTGIS-TYPE-DISCOVERY-PROFILES|
|PG-WRITE-001|등록·수정·삭제·원자성|격리 편집 회귀 검증|이 범위 검증 근거 참조|
|PG-LOCK-001|잠금 소유권·해제|격리 편집 회귀 검증|D-MULTI-BACKEND-EDIT-RECOVERY|
|PG-CANCEL-001|timeout·취소·deadlock|관련 실제 DB 검사|A-POSTGIS-CONNECTION-LIFECYCLE|
|PG-RECOVERY-001|멱등성·세대·복구 세트|역사 근거 보존|D-MULTI-BACKEND-EDIT-RECOVERY|
|PG-VIEW-001|SQL view·VIEWPARAMS·preview|부분 구현|B-POSTGIS-TYPE-DISCOVERY-PROFILES|
|PG-PUBLISH-001|등록→발행→조회·Admin|Admin 입력/산출물 재사용|D-MULTI-BACKEND-EDIT-RECOVERY|
|PG-LIFECYCLE-001|폐기·설정 변경·중단·재시작|추가 검증 필요|A-POSTGIS-CONNECTION-LIFECYCLE|

각 행의 입력·오류·구현 위치·검증·후속 조건은 assess-store-001-review.json에 연결했습니다. 기본키 INCLUDE 열은 키에 참여하지 않는다는 PostgreSQL 계약은 https://www.postgresql.org/docs/current/catalog-pg-index.html 을 참고했습니다.

원본 GeoServer 구성, 이전 후보의 성공 기록·실행 파일, 샘플·초안·복구 키와 운영 데이터는 보존합니다. 이번 검증은 새 루프백 DB와 최소권한 store_app을 사용합니다. C 로캘 실패와 ICU 전제 재검증은 구분하며 허용오차나 원래 테스트를 완화하지 않았습니다.
