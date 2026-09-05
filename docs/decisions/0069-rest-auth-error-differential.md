# ADR 0069: REST authentication-error differential semantics

## 상태

승인 — live differential evaluator implemented

## 결정

- request contract가 `success-or-auth-error`이고 reference와 candidate가 모두 401 또는 403인 경우, response body는 servlet/container HTML의 exact hash가 아니라 exact status로 의미 비교한다.
- 401과 403은 서로 같다고 취급하지 않는다. 기존 `status_equal`이 반드시 참이어야 body semantic equality도 참이다.
- Content-Type은 독립 비교를 유지한다. 따라서 Jetty HTML과 Rust plain text의 표현 차이는 계속 보고되며 숨겨지지 않는다.
- 성공 REST 응답과 일반 오류에는 이 예외를 적용하지 않는다. XML/JSON 또는 exact body comparator 계약을 그대로 사용한다.

## 근거

기준 401 body에는 Jetty version, servlet 이름과 deployment URI가 포함돼 GeoServer REST 인증 계약이 아니라 container 생성 표현이다. 이를 exact hash로 요구하면 container 교체만으로 호환성 결과가 변하고, 인증 상태 의미를 측정하지 못한다.

## 검증

최신 14개 live capture에서 REST row는 status exact, `auth-status` body semantic equal, Content-Type unequal로 분리됐다. 전체 body semantic equality는 5/14에서 6/14로 증가했지만 표현 차이 때문에 전체 differential은 계속 실패한다.
