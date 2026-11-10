> 2026-11-06 현재: 실행 Native470e5d32의 전역 레이어 REST 수정·삭제는 한정 DEV_VERIFIED다. Source Server Debug314/9 ignored·관련 Release6+4·엄격 Clippy·개발 빌드와 실제 Native86/고정 기준36요청·2회 재시작/옛토큰 차단·삭제 보존을 확인했고 원래5표/처리결과/미확정 Admin 요청/인증·복구 세대를 보존했다. 넓은 기본 네임스페이스·모호 대상 기준 비교/그룹 재귀 계약은 미검증으로 남긴다. 이어 B-POSTGIS-UNICODE-IDENTIFIERS의 실제 제품 소스를 수정 중이다. 고정 기준 한글 기본키2행 조회 성공과 Native 등록201 후 조회실패·동일 스키마 ASCII 대조 성공을 확인해, 기존 길이/SQL 안전 한계를 유지한 Unicode 식별자 허용과 실제DB 회귀를 추가했다. 현재 소스는 실행470과 다르며 새 단위 검증/실행 전 완료가 아니다. 전역 REST/기존 Admin 근거는 당시 생산 입력 범위로 보존한다. 패키지/설치/배포/버전/커푸 없음. 정본 resources/verification/postgis-composite-fids-20261102/checkpoint.json. 아래는 직전 후보의 기록이다.

# TASTEGEO 현재 실행 — 2026-11-06

## 이번에 해소한 실제 제품 결함

**B-WFS-FID-LITERAL-MATCHING · SCOPED_DEV_VERIFIED**. 현재 Native는 a02dbe983fc9a13cdc6d1a94525d081d1f6d2140ed8cfc60885d559b88460396 / 0.2.35, 저장소 기준 커밋52be56b7이다. 실제 실행 파일과 현재 Rust 입력이 일치한다. 고정 기준은 GeoServer3.1.0-SNAPSHOT 소스43aad8a / 런타임fbf8bbc9다.

이전 Native에서는 반환 FID assets.north.7에 네임스페이스를 덧붙인 qa:assets.north.7도 같은 행을 조회·수정·삭제했다. 실제 고정 기준은 같은 ID에 일치하는 행을 찾지 않는다. Rust 공유 필터가 전체 QName 접두사를 자동 제거하던 경로를 수정해 실제 출력되는 로컬 타입 접두사만 해석한다. 복합키 값 안의 문자·콜론·점은 보존하고, 정상 반환 ID의 편집은 유지한다. 같은 경로를 조회·잠금·변경 계획이 공유한다.

고정 GetFeatureById의 FID 타입 접두사는 문자열 식별자이므로 XML/KVP 네임스페이스 힌트로 다른 카탈로그 대상에 연결하지 않는다. 타입/ID 해석 실패의 요청 오류는 NotFound/GetFeature로 구분하고, 알려진 타입에서 없는 행의 JSON 빈 목록과 기본 GML의404/locator 없음은 기존처럼 유지한다. 권한 검사는 이 오류 처리보다 먼저 수행한다.

## 실제 후보에서 확인한 결과

- 조회31조건: 고정 저장 쿼리13·네임스페이스 힌트4·세 버전 KVP/XML 및 qualified FID14를 같은 요청으로 비교했다. HTTP·예외 코드/위치·피처 ID/속성/기하가 일치한다. 전체 XML 스키마나 모든 예외 문구의 동등성으로 확대하지 않는다.
- 수정·삭제12조건: 세 버전 각각 잘못된 qualified ID와 실제 반환 ID로 수정/삭제했다. qualified ID는0건, 실제 ID는 해당 시험 행만 변경했다. 기준의 기존 qualified 응답6개는 원래 입력·동일 시험 행·원시 해시를 확인해 재사용했고 정상 ID 대조6개만 기준에 새로 실행했다. Native43요청·기준 새6요청이다.
- fixture는 새 UUID 시험 행 하나로 제한했고 매 요청 뒤 원래 행 해시를 확인했다. 원래 다섯 표의4·2·2·13·2행과 다른 세 표0행, 기존 멱등성 결과 전체와 재시작 키 결과, 완료·미확정 Admin 요청, 인증·복구 설정과 세대/normal 상태가 유지된다.

직접 근거는 **LITERAL-FID-QUALIFICATION-20261106.json**이며 원천 입력·산출물·필수 게이트를 연결한 b-wfs-fid-literal-matching-receipt.json을 함께 보존한다. 새 후보의 실제 원시 기록은 fixed-stored-query-a02dbe98.json, fixed-query-namespaces-a02dbe98.json, qualified-fids-a02dbe98.json, literal-fid-writes-a02dbe98.json이다.

## 개발 게이트와 재사용 범위

현재 소스로 Server Debug308/9 ignored, WFS Debug143·Release143, Server 관련 Release45/2 ignored, 영향 범위 엄격 Clippy와 개발 실행 파일 빌드를 통과했다. 컴파일 캐시는 기존 target/release-gate를 재사용했다. 최종 포맷·공백·검증 도구 구문 검사도 통과했다.

literal-fid-producer-scope.json은 Native628 기준의14개 파일과19개 명명 함수 본문이 유지됨을 확인한다. 정상 로컬 FID의 키 나머지 처리, 출력 ID, SQL/트랜잭션/멱등성·복구 및 기존 Admin 생산 경로를 해당 범위로 재사용한다. 변경된 선택·오류 경로는 위 실제 요청으로 새로 검증했다. 이전 handle10조건·32요청·재시작/동일 키·owner404/reader403, GML93/canonical-wire78, 두 브라우저·충돌·중단 복구와 Native23 전체 D/R1245는 당시 후보/생산 입력의 근거로 남기며 새 후보 전체 회귀 합격으로 합산하지 않는다.

원래 Native628과 오류 전용 프로토타입47ddc000은 artifacts/build에 보존했다. 프로토타입은 실행·인수하지 않았다. GeoServer의 소유 검증 프로세스가 기존 제한 시간으로 종료됐을 때 실제 PID 부재와 종료 영수증을 확인하고 같은 데이터·인증·고정 라이브러리로 재개했다. 이미 끝난 Native 요청은 해시로 재사용해 실패한 기준 요청부터 이어갔다.

## 남은 범위와 다음 실행

B-POSTGIS-COMPOSITE-FIDS의 요구사항별 근거를 이번 수정과 연결해 남은 실제 구현 격차를 정리한다. 더 넓은 PostGIS 타입/정렬·문자 비교, 레거시 응답·스키마/기하/형식, 로컬 벡터·래스터와 extension/community·외부 인수는 별도다. 기존 구현을 미구현으로 되돌리거나 관련 없는 A 공통 재검증부터 반복하지 않는다. 이 단위는 서버 전용으로 Admin을 다시 빌드하지 않았다.

전체 B 계열과 전체 제품은 미완료다. 기존 변경·운영 데이터·원본 구성·샘플·초안·복구 키·캐시·과거 근거를 보존했다. 패키지·설치·운영 배포·버전/태그 변경·커푸는 수행하지 않았다.
