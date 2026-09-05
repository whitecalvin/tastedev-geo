# 알려진 차이

현재 승인된 호환성 차이는 없다.

릴리스 판정의 기계 판독형 정본은 Rust 저장소의
`docs/known-differences-policy.json`이다. 승인·대기·해소 항목은 이 문서와 정본 manifest를 함께
갱신해야 하며, 대기 항목 또는 만료된 승인은 release evidence에서 fail-closed 처리한다.

차이를 추가할 때는 기능 ID, 기준/후보 동작, 사용자 영향, 보안 영향, 승인자, 근거, 만료 조건과 제거 계획을 기록한다. 단순한 테스트 실패나 미구현 기능은 승인된 차이로 등록하지 않는다.

## 승인 대기 차이

없음.

## 해소된 차이

- 기능 ID: DIFF-009 / WFS-004
- 범위: WFS 2.0 `GetFeatureWithLock` + fixed `GetFeatureById` StoredQuery
- 해소 증거: 변경하지 않은 기준 서버에 동일한 bounded feature identity로 KVP와 XML POST를 실행한 결과 모두 HTTP 400, `InvalidParameterValue`, locator `STOREDQUERY_ID`를 반환했고 lock은 생성되지 않았다. 후보는 datastore 또는 lease 작업 전에 같은 두 요청을 동일 의미로 거부하며 live differential 2건이 PASS했다.
- 판정: bare-feature 응답이라는 소스 추정은 실행 관찰로 기각했다. 승인이나 waiver 없이 exact operation boundary로 해소했으며, 일반 `GetFeature`의 fixed GetFeatureById와 Query 기반 `GetFeatureWithLock`은 계속 지원한다.

- 기능 ID: DIFF-016 / WFS-003
- 범위: PostGIS WFS query가 결과 stream 생성 전에 lock wait 중일 때 HTTP peer disconnect 전달
- 해소 증거: GeoServer 3.0.0/GeoTools 35.0 exact API의 검증 전용 extension이 decorated JDBC store를 unwrap하고 active Statement를 Jetty connection lifecycle에 연결한다. 최종 JAR을 통상 재시작으로 로드한 뒤 reference/candidate 양쪽에서 lock wait, raw transport disconnect cancellation과 follow-up recovery를 두 번 연속 PASS했다.
- 판정: 승인이나 waiver 없이 exact parity로 해소했다. DIFF-016은 기계 판독형 matrix의 4-request `automated-live` case이며, 고정 query timeout으로 대체하지 않는다.
