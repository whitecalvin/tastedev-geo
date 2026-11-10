> 현재 진행: **B-WFS-FID-LITERAL-MATCHING**. 실제 반환 FID 앞에 타입 네임스페이스를 덧붙인 ID가 기존 Native에서 원래 행을 조회·수정·삭제하는 것을 확인했다. 고정 GeoServer는 같은 ID에 일치하는 행을 찾지 않는다. 세 버전 KVP/XML 조회14쌍과 새 시험 행의 수정·삭제6쌍을 실제 비교했고 원래 행 SHA를 보존했다. Namespace 힌트4쌍도 별도 차이로 기록했다.
>
> 공통 읽기·잠금·변경 필터의 자동 QName 접두사 제거를 없애고, 고정 저장 쿼리의 FID 타입 접두사를 XML/KVP Namespace 힌트로 바꾸지 않도록 구현했다. 키 안의 콜론·점 등은 그대로 보존한다. 최신 엄격 Clippy 및 WFS Debug143 통과, Server Debug·관련 Release·새 개발 빌드 진행 중이다(runner53931). 이전 오류 전용 빌드47ddc000은 보존했지만 실행·인수하지 않았다. 실행 Native628931a0과 새 소스는 다르다.
>
> 정본 재개는 checkpoint.json/literalFidMatching20261106이다. qualified-fid-{baseline,write-baseline}-628931a0.json, get-feature-by-id-namespace-resumed-628931a0.json, stored-query-prototype-{before-literal-match,gate-bindings}.json을 보존한다. 실제 새 후보의 조회·쓰기 재검증은 아직 미완료다. 패키지·설치·운영 배포·버전 변경·커푸는 없다. 아래 기록은 이전 handle 단위의 당시 후보 범위다.

# B-POSTGIS-COMPOSITE-FIDS 현재 실행 — 2026-11-06

## 이번 구현: 저장 응답의 작업 식별과 안전한 롤백

현재 Native는 **628931a071fe022ead6f0415cef253b938d484324ef98a4c4c25b28875ba2653** / 0.2.35이며, 저장소 기준 커밋은 52be56b7이다. 현재 Rust 입력과 별도 보존 실행 파일·실제 실행 후보가 일치한다. Admin116gQLJfD4cUtxOR1GEHT는 이 단위에서 변경·재빌드하지 않았다. 고정 기준은 GeoServer3.1.0-SNAPSHOT 소스43aad8a / 런타임fbf8bbc9다.

Rust WFS·Server에 삽입 작업 handle 및 WFS1.0 요청 handle 보존을 구현했다. 연속 삽입은 기준 서버처럼 첫 작업의 handle을 공유하며, 생성 방식 변경과 비삽입 작업은 묶음을 나눈다. 레거시 빈 삽입 결과의 none 식별자는 실제 삽입 건수를 바꾸지 않는다. XML 특수문자·속성 공백을 보존하고, 성공 응답이 크기 한도를 넘으면 DB 변경·결과 기록을 커밋하기 전에 롤백한다. 새 handle 메타데이터는 기존 멱등성 결과와 같은 트랜잭션에 저장하며, 이전 JSON은 읽기·재직렬화 호환성을 유지한다.

## 실제 확인한 업무

- 새 Native와 고정 기준의 일반6·특수문자4, 총10조건에서 handle 구조·HTTP·허용/거부·반환 ID 건수·실제 시험 행 건수가 일치했다. 생성 nonce는 값 자체의 일치 대상으로 삼지 않았다. 기준의 기존 일반 원시 응답은 해시 확인 후 재사용했고, 특수문자 네 조건만 새로 측정했다.
- 실제 결과 조회와 동일 키 재시도는 같은 응답을 반환하고 추가 행을 만들지 않았다. 다른 소유자는404, 실제 조회 전용 계정은403이었다. 새 결과를 남긴 상태에서 소유 Native 프로세스를 재시작한 뒤 원래 키의 조회·재시도도 동일했다. 시험 행을 삭제한 뒤 재시도해도 재생성되지 않았다. Native HTTP는32요청이다.
- 최소 권한 PostGIS에서 WFS1.0·1.1·2.0 각각 실제 INSERT 뒤 응답 한도 초과 시 원래 행을 유지하는 것을 Debug/Release 각1검사(내부 세 버전)로 확인했다.
- 원래 다섯 테이블의4·2·2·13·2행 SHA와 다른 세 표0행, 인증·복구 설정 SHA와 세대/normal 상태를 대조했다. 이전 완료 키는 완료 결과를 유지했고, 미확정 키는 미확정 상태와 Admin 원래 요청을 유지했다. 감사 도구가 미확정 키에도 완료 DB 결과가 있어야 한다고 잘못 기대한 부분은 도구만 수정했다. 기존 저장 결과와 두 새 검증 키는 보존했다.

## 개발 게이트와 제한

Server Debug307/9 ignored, WFS Debug138·Release138, Server 관련 Release44/2 ignored, 영향 범위 엄격 Clippy·Native Release 개발 빌드를 확인했다. 소켓 제한 실패·대기는 정확한 소유 테스트 실행 파일의 미완료 검사만 재개했고 이미 통과한 검사·소스·캐시는 보존했다. 게이트별 실패·재개 원본은 남아 있다.

정본은 **HANDLE-QUALIFICATION-20261106.json**이다. 원시 응답과 재시작 기록은 transaction-handles-qualified-628931a0.json, transaction-handle-special-qualified-628931a0.json, handle-receipt-628931a0.json, handle-restart-628931a0.json에 연결한다. Native23의 전체 Debug/Release1245 및 GML93·canonical-wire78/차이0은 당시 후보/생산 입력 범위로 보존하며 새 후보 전체 회귀 합격으로 합산하지 않는다. 기존 두 브라우저·충돌·중단 복구 근거는 b-evidence-audit-20261106.json과 b-producer-scope-audit-20261106.json을 따른다.

기준 WFS1.0이 특수문자 handle을 잘못된 XML로 출력하는 사례는 복제하지 않는다. Native는 유효한 이스케이프 XML을 반환한다. 생성 방식별 묶음 경계는 추가 단위 회귀로 확인했으며 전부를 실제 기준 요청으로 비교한 것은 아니다. 명시적 이력의 응답 한도 근접 요청은 가장 긴 버전 카운터를 예약하므로 보수적으로 거부할 수 있다.

## 다음 실제 구현 지점

**B-WFS-LEGACY-PAYLOAD-PARITY의 고정 GetFeatureById 미발견 오류 계약**: 점이 있는 ID에서 Native400/Missing TYPENAMES와 기준404/NotFound가 다르다. 권한 경계와 다른 행 접근 방지를 유지하면서 오류 계약을 수정한다. 더 넓은 스키마·기하·출력 형식, 자연 SSO 만료·물리적 복원·외부 인수는 별도다. B 전체와 제품 전체는 미완료이며 관련 없는 A 공통 재검증부터 반복하지 않는다.

운영 데이터·원본 구성·샘플·초안·복구 키·기존 변경·캐시·과거 근거를 보존했다. 패키지·설치·운영 배포·버전/태그 변경·커푸는 수행하지 않았다.
