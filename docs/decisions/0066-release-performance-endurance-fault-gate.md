# ADR 0066: Release performance, endurance and fault evidence gate

## 상태

승인 — deterministic evidence evaluator implemented; production rehearsal pending

## 결정

- 부하 발생기와 출시 판정을 분리한다. 판정기는 schema-versioned 입력의 요청별 latency, 오류 수, 실행 시간, workload 수, candidate process start 수, 시작/종료 RSS와 장애 복구 관측만 처리한다.
- latency percentile은 보고된 집계값을 신뢰하지 않고 raw integer microsecond sample에서 nearest-rank p95/p99를 계산한다. 오류율은 0–10000 basis point 정수 비교를 사용한다.
- readiness 미복구, 데이터 무결성 훼손, 복구 실패 또는 복구 시간 초과는 표본 수와 무관하게 실패다. latency, 오류율과 RSS 증가 임계 초과도 실패다.
- 회귀가 없더라도 최소 요청 수·실행 시간·workload 수가 부족하거나 policy가 이름으로 요구한 fault scenario가 하나라도 없으면 통과가 아니라 hold다. fault ID는 bounded unique 값이며 중복으로 개수를 채울 수 없다.
- schema 3에서 evidence는 schema 2의 paired workload/request/error 계약에 더해 hosted build attestation, controlled measurement environment와 distributed run manifest SHA-256, independent node 2–256개를 provenance로 요구한다. 최소 workload 수 미달은 hold이며 policy가 허용한 수보다 candidate process start가 많으면 fail이다. 이전 schema는 누락 증거를 추측하지 않고 거부한다.
- `release-evidence-gate`는 pass/fail/hold를 exit 0/2/3으로 반환하고 aggregate 수치만 출력한다. 요청 URL, payload, identity, header, connection 정보와 환경변수 값은 입력·출력에 포함하지 않는다.
- `http-load-sampler`는 명시적인 단일 safe GET endpoint를 순차 측정한다. request/timeout/response byte 상한, redirect 거부, credential/fragment/non-HTTP URL 거부를 적용하고 endpoint나 response body 없이 latency sample, duration과 error count만 출력한다.

## 검증

정상 통과와 percentile 계산, 요청/workload/장애 증거 미달 hold, process restart/latency/integrity 회귀 fail, schema 1 및 잘못된 policy/evidence 거부를 단위·CLI 회귀로 검증한다. 모든 입력 구조는 unknown field를 거부한다. sampler의 URL 및 자원 상한 거부도 별도 회귀로 검증한다.

## 제한

sampler는 재현 가능한 순차 HTTP 측정 도구이며 동시 부하 발생기, 프로세스 RSS 수집기 또는 장애 주입기가 아니다. 기준 GeoServer와 동일 호스트·데이터·요청 조건의 측정, 장시간 soak, 프로세스/DB/network 장애 주입 및 운영 SLO 승인은 환경별 실행 증거가 생길 때까지 미완료다.
