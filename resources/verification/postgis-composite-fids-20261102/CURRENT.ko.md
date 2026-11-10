# TASTEGEO 현재 구현·검증 — 2026-11-06

현재 Native는 **ebcc718d** / 0.2.35이며 저장소 기준 커밋은 52be56b7이다. 현재 Rust 소스와 실행 파일이 일치한다. 새 버전·태그·패키지·설치·운영 배포·커푸는 수행하지 않았다.

## 이번에 실제로 가능해진 업무

같은 PostGIS 비밀 참조를 사용하는 여러 스키마의 저장소를 하나의 실제 DB 트랜잭션으로 조립한다. 이전에는 별도 백엔드로 인식해 Admin 저장이 EDIT_TARGET으로 막혔다. 이 보호를 해제하지 않고 원인을 수정했다. 서로 다른 참조는 연결 문자열이 같아도 합치지 않는다.

명시적 스키마·테이블과 기본키 인덱스 순서를 유지한다. 동명 테이블은 내부 논리 이름으로 구분하며, 물리 테이블을 공유하는 별칭과 SQL 뷰·별칭별 기본키 표시 설정도 보존한다. 잘못된 테이블 정보가 섞이면 정상 저장소의 개별 조회를 유지하며, DB 중단 시 같은 연결의 제한 시간을 저장소 수만큼 반복하지 않는다.

## 실제 Admin·DB 결과

- 새 브라우저 로그인과 연결 확인 후 본인의 서버 저장 기록에서 원래 요청을 복원했다. 로컬 포인터를 사용하지 않았고, 키·세대·변경·수정 전 피처가 최초 요청과 정확히 일치했다.
- 원래 키로 UI 재시도200: 한 행만 수정, 저장 대기 해제. 본인 결과 조회200/completed.
- 실제 브라우저 HTTP로 원래 POST를 그대로 중복 재시도200: 이전 결과 반환. DB 행의 xmin·값과 처리 결과1건이 그대로여서 중복 변경이 없었다.
- 독립 브라우저의 오래된 수정409/FEATURE_CONFLICT, 최신 기준의 삭제200/1건, 이미 삭제된 행에 대한 다른 브라우저의 삭제409/FEATURE_CONFLICT.
- 원래 행·기존 처리 결과·인증·외부/DB 복구 세대와 normal 상태를 보존했다. 성공한 시험 키2개만 추가됐고 충돌 키에는 DB 결과가 없다. 이 시험의 새 초안·행·임시 등록·스타일만 정리했으며 기존 키와 근거는 삭제하지 않았다.

직접 근거: **SHARED-POSTGIS-SCHEMAS-QUALIFICATION-20261106.json**. 원시 브라우저 요청·결과, 충돌 화면, DB 보존·xmin 대조와 소스·로그 해시를 연결한다.

## 검증 범위와 재사용

변경 컴포넌트 엄격 Clippy, Store Debug/Release41씩, 실제 최소권한 DB의 다중 스키마 CRUD/롤백 D/R, Server 전체 Debug320/10 ignored, 실제 Server 조립 D/R와 개발용 Release 실행 빌드가 통과했다. 필수 제목이 빠진 SQL 뷰 시험 입력은 제품 검증 규칙을 유지해 교정했고, 미실행 ignored 시험의 제목만 바뀐 범위에 한해 기존 성공을 재사용했다. 과거 실패 기록은 보존했다.

기존 단일키·복합키·기본키 숨김 별칭의 세 WFS 버전54요청을 교체 전 Native와 대조했다. 추가로 현재 Native의 한글 복합키 전체/FID/스키마9조건을 고정3.x의 해시 검증된 원시 응답과 대조했다. 기준 HTTP는 새로 호출하지 않았다. Native54요청 보존을 새로운 GeoServer 전체 호환 합격으로 계산하지 않는다.

고정 기준은 GeoServer3.1.0-SNAPSHOT 소스43aad8a / 런타임fbf8bbc9 / WAR41089c57이다. 기존 실제 쓰기·URI·GML·잠금·중단·계정 격리 근거는 원래 후보와 생산 범위로 유지한다. shared-postgis-producer-reuse.json은 직전 d24f713f의 기존 자유 함수 중 조립2개만 변경됐고, Store 조회/트랜잭션 구현4개와 영속 결과·잠금·복구·현재 WFS 생산 모듈이 그대로임을 확인한다. 생성자 확장과 조립 변경은 새 실제 DB/Native 근거로 검증했다.

Admin은 기존 116gQLJfD4cUtxOR1GEHT 빌드를 재사용했다. 현재 입력632개와 관련 출력 해시, 실제 두 브라우저 동작을 확인했다. 출력59852개 전체를 이번에 다시 해시한 것으로 주장하지 않는다. 사용자용 next.md는 확인된 수정만25언어에 반영했다.

## 남은 단계

B-POSTGIS-COMPOSITE-FIDS는 선언된 지원 계약 안에서 개발 통합 인수를 완료했다. 현재 소스 workspace 엄격 린트와 전체 Debug/Release 각각1279/41 ignored가 통과했다. 최종 근거는 B-POSTGIS-COMPOSITE-FIDS-ACCEPTANCE-ebcc718d.json 및 composite-final-evidence-resolution-ebcc718d.json이다. 전체 STORE-001·제품·사용자 설치 인수 완료는 아니다. 다음 실제 구현은 B-LOCAL-VECTOR-QUERY-PROFILES의 Shapefile 정렬이며 resources/verification/local-vector-query-20261106에서 이어간다. 새 제품 코드 변경 후 ebcc718d는 이전 승인 후보로 보존하며 새 코드 포함을 주장하지 않는다.

현재 체크포인트는 checkpoint.json이다. 직전 CURRENT의 원문은 CURRENT-before-shared-schemas-qualification-20261106.ko.md에 보존했다. 다른 후보의 통과 사례를 합쳐 현재 전체 합격으로 계산하지 않는다.
