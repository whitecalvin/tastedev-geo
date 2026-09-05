# ADR 0065: Read-only shadow and canary rollout gate

## 상태

승인 — deterministic local decision boundary

## 결정

- rollout observation은 safe-read scope, semantic compatibility, candidate outcome와 security outcome을 명시적 enum으로 기록한다. URL, header, parameter, payload, identity 또는 credential은 입력과 보고서에 포함하지 않는다.
- policy는 최소 sample 수와 mismatch/candidate-error 최대치를 0–10000 basis point 정수로 지정한다. 부동소수 반올림이나 threshold 완화를 허용하지 않는다.
- unsafe scope 또는 security regression은 sample 수와 무관하게 즉시 rollback이다. 최소 sample 미달은 hold, candidate error/mismatch 임계 초과는 rollback, shadow/canary 통과는 advance, full 통과는 stable hold다.
- `rollout-gate` binary는 schema-versioned JSON을 읽고 aggregate decision report를 출력한다. exit 0/2/3은 각각 advance/rollback/hold이며 invalid input은 결정을 만들지 않고 실패한다.
- 도구는 외부 traffic이나 deployment를 변경하지 않는다. 실제 controller만 승인된 immutable revision으로 advance/rollback을 수행할 수 있다.

## 검증

minimum-sample hold, clean shadow advance, candidate-error rollback, unsafe-scope immediate rollback, invalid policy rejection과 full-stage hold를 단위 회귀로 검증한다. CLI는 strict input schema와 stable aggregate output을 사용한다.

## 제한

실제 load balancer/orchestrator traffic shift, signed decision artifact, immutable image rollback, graceful drain 후 probe와 external database rollback은 환경별 rehearsal이 필요하다. 현재 Docker/orchestrator가 없는 호스트에서는 이 운영 게이트를 완료로 표시하지 않는다.
