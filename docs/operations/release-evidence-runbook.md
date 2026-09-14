# Release performance, endurance and fault evidence runbook

## 목적과 안전 경계

이 절차는 측정 도구의 원시 관측을 deterministic release gate로 판정한다. 운영 credential, 요청 URL, header, payload, 연결 문자열, 환경변수 값과 실제 파일 경로를 evidence JSON에 기록하지 않는다. 쓰기·장애 시험은 승인된 격리 환경에서만 실행한다.

## 측정

1. candidate와 기준 GeoServer를 동일한 CPU·memory limit, data snapshot, font, cache warm-up 및 요청 mix로 실행한다.
2. 각 성공·오류 요청의 elapsed microseconds만 수집한다. 실행 시간, 오류 수와 프로세스 RSS 시작/종료 byte를 함께 기록한다.
3. 최소한 프로세스 재시작, backend 연결 단절, durable state 손상 또는 cache 손상 중 승인된 시나리오를 독립 실행한다. 각 시나리오는 복구 여부, readiness 회복, 데이터 무결성 보존과 복구 milliseconds만 기록한다.
4. 측정 원본과 실행 도구 revision, immutable image digest, 비민감 workload ID를 외부 evidence store에 보존한다. 저장소에는 운영 측정값이나 식별 가능한 원본을 커밋하지 않는다.

schema 3 provenance에는 source revision, toolchain ID, candidate image SHA-256, fixture manifest
revision, policy revision, SBOM SHA-256, hosted build attestation, controlled measurement environment,
distributed run manifest SHA-256과 2–256 independent node count를 모두 넣는다. gate는 형식만 검증하고
보고서에는 값을 다시 출력하지 않는다. 서명·attestation 검증, 공통 source/image binding, node와 resource
control의 실제 독립성은 별도 증거로 연결한다. schema 2는 누락 필드를 추측하지 않고 거부한다.

단일 safe-read endpoint의 순차 latency baseline은 다음 sampler로 수집할 수 있다. 실제 endpoint 값이 shell history 또는 CI command log에 남지 않도록 승인된 secret/file injection을 사용하며 stdout을 evidence store로 직접 전달한다.

```text
cargo run -p tastegeo-compat-tests --bin http-load-sampler -- --endpoint <safe-read-url> --requests <count>
```

sampler는 redirect를 따르지 않고 response body를 저장하지 않는다. 동시 부하, RSS와 fault evidence는 별도 승인된 측정기에서 수집한다.

## 판정

승인된 policy와 evidence를 schema version 3 JSON으로 묶는다. policy에는 최소 workload 수와 허용
candidate process start 수를 포함하고 evidence에는 bounded workload ID별 request/error manifest와
실제 관측값을 기록한다. manifest 합계는 raw latency/error cardinality와 같아야 한다. uninterrupted 24시간
프로파일은 일반적으로 최대 process start를 1로 둔다. 다음을 실행한다.

reference와 candidate raw latency vector는 같은 요청 수를 가져야 하며 workload별 양쪽 request 수도
같아야 한다. policy에는 candidate absolute p95/p99 외에 reference 대비 허용 p95/p99 regression basis
points를 승인값으로 기록한다. gate가 계산한 양쪽 percentile과 regression을 보고서에서 검토한다.

양쪽 TTFB vector도 latency vector와 정확히 같은 cardinality여야 하며 각 TTFB는 같은 요청의 total
latency를 넘을 수 없다. policy에는 TTFB absolute p95/p99와 reference 대비 regression basis points를
기록한다. 양쪽의 non-zero sample duration과 aggregate response bytes로 request/sec milli-units와
bytes/sec를 계산하며 candidate의 두 throughput ratio가 승인 basis-point floor보다 낮으면 FAIL이다.
동일 host 제한, workload mix, concurrency, warm-up과 관측 window가 증명되지 않은 수치는 release
판정에 사용하지 않는다.

reference와 candidate 각각에 대해 non-zero start/end/peak RSS를 같은 workload window에서 수집한다.
peak가 start 또는 end보다 작으면 evidence가 invalid다. policy의 candidate absolute peak ceiling,
reference 대비 peak regression basis points와 candidate end-minus-start growth ceiling을 모두 적용한다.
두 프로세스가 동일한 cgroup/job CPU·memory limit과 OS accounting 아래에 있지 않거나 process ownership을
확정할 수 없으면 paired RSS release evidence로 조립하지 않는다.

같은 sample window에서 양쪽 process CPU time과 logical processor count를 수집한다. CPU time은 양수이고
`duration × logical processors`를 넘을 수 없다. gate는 `CPU time / (duration × processors)`를 integer
basis points로 정규화해 candidate absolute utilization ceiling과 reference-relative regression ceiling을
적용한다. 실제 CPU quota가 다르거나 child/process accounting 범위가 다르면 evidence로 사용하지 않는다.

reference와 candidate의 process start부터 동일 readiness 조건까지 positive startup microseconds를
측정하고 absolute candidate/relative regression policy를 적용한다. reload는 양쪽에서 동일 횟수의
positive raw microsecond sample을 수집하고 p95/p99 absolute/relative ceiling을 적용한다. immutable state,
catalog 규모, cold/warm 조건, 동시 load와 generation publication 완료 의미가 다르면 paired evidence로
조립하지 않는다. 관리 권한 없는 reference에 대해 값을 추측하거나 candidate smoke를 복제하지 않는다.

동일 database snapshot, server connection limit, isolation, cache state와 request/filter manifest 아래에서
양쪽의 positive DB query duration vector를 동일 cardinality로 수집한다. peak connection은 양수여야 하고,
filter pushdown은 eligible count와 실제 pushed count만 기록하며 pushed가 eligible을 넘으면 invalid다. gate는
query p95/p99 absolute/relative, peak connection absolute/relative, candidate minimum pushdown ratio와 reference
대비 최대 basis-point loss를 판정한다. SQL, bind 값, relation, endpoint와 connection 정보는 기록하지 않는다.

tile cache는 양쪽 lookup count를 같게 하고 각 hit+miss+error가 lookup과 정확히 일치하게 수집한다. positive
hit/miss raw latency 수는 해당 outcome count와 같아야 하며 write는 양수, eviction≤write, peak occupancy는
양수여야 한다. gate는 hit/miss p95/p99 absolute/relative, error rate, candidate hit ratio floor/reference loss,
eviction/write ratio와 증가량, peak occupancy absolute/relative를 판정한다. 동일 warm-up, lookup manifest,
quota, eviction policy, storage class와 lifecycle이 아니면 조립하지 않으며 root/key/layer/digest/payload는 금지한다.
lookup error와 write error는 분리하고, write error ratio는 `failed / (successful + failed)`로 양쪽에 같은
policy를 적용한다. quota exhaustion rehearsal의 process-local counter를 paired reference 값으로 복제하지 않는다.

policy의 `required_fault_scenarios`에는 승인 범위의 process restart, database/network interruption,
cache corruption, durable-state corruption 등 실제 필수 ID를 모두 열거한다. evidence fault ID는 중복할
수 없고 각 required ID가 없으면 HOLD다. 로컬 smoke에 ID만 붙여 release evidence로 승격하지 않는다.

```text
cargo run -p tastegeo-compat-tests --bin release-evidence-gate -- --input <evidence.json> --output <report.json>
```

exit 0은 해당 evidence의 통과, 2는 회귀 실패, 3은 최소 증거 미달 hold다. invalid schema/policy/evidence는 판정 없이 command failure다. 실패 시 임계치를 완화하지 않고 구현 결함, 환경 차이 또는 승인 필요 차이로 분류한다.

최종 인수 입력 schema 2는 digest 문자열만으로는 판정하지 않는다. immutable artifact root 아래의
상대 경로 목록을 함께 제공하고 SBOM/provenance/node/component evidence, signature verification,
verifier binary, policy와 trust root의 모든 실제 regular-file byte를 다시 SHA-256으로 계산한다.
절대·상위 경로, symlink component, 빈 파일, 512 MiB 초과, 누락·추가·중복 binding, digest 불일치는
판정 전에 거부한다. 출력은 artifact root나 입력을 덮어쓸 수 없고 경로·digest를 보고하지 않는다.
실제 byte 결합은 signature trust와 독립 infrastructure 증명을 대체하지 않는다.

## 출시 증거

candidate와 기준의 개별 보고서, 비교 요약, workload revision, SLO 승인, 장애 주입 로그의 비식별 checksum을 연결한다. 장시간 실행 중 checkpoint를 남기되 최종 duration과 최소 sample을 충족하기 전에는 완료로 표시하지 않는다.

`tools/test-endurance.ps1 -DurationSeconds 86400`은 WMS/WFS/WMTS/WCS 쌍을 순환하고 원시 latency,
오류, 응답 byte 합계와 candidate RSS를 비민감 checkpoint에 원자 저장한다. 정상 pause 후 재개는
`candidate_process_starts`를 증가시키므로 누적 관측 시간일 뿐 단일 프로세스 24시간 증거로 판정하지
않는다. 최종 summary의 `release_evidence`는 계속 false이며 승인 SLO·필수 장애 evidence와 조립한 뒤
`release-evidence-gate`로 별도 판정한다.

workload revision 4는 각 side/workload의 status, media type, transport 오류 합이 해당 total error와
매 checkpoint 정확히 같아야 한다. 오류 종류 상태는 요청 반복마다 초기화하고 latest HTTP failure에는
numeric status, bounded base media type과 body SHA-256만 남기며 transport response field는 null이다.
기본 reference/candidate cumulative error budget은 0이므로 첫 실패 pair를 원자 기록한 뒤 즉시 종료한다.
instrumentation만 명시적으로 1건 복구 또는 3연속 outage budget을 사용한다. 불변식 실패나 오류 발생
실행은 incomplete로 격리하고 새 zero-state run으로 다시 시작한다.

unattended local 실행은 `tools/start-endurance-background.ps1`을 사용한다. launcher는 출력
handle을 공유하지 않는 hidden worker를 시작하고 즉시 종료하며, worker는 console 출력을 버리고
atomic checkpoint/summary만 남긴다. 먼저 짧은 duration으로 launcher 종료 뒤 worker 생존,
zero-error completed summary와 worker 자체 종료를 확인한다. 이 방식은 monitoring shell 수명 결합만
제거하며 host reboot, user session, service manager, hosted/OCI 또는 distributed durability 증거가 아니다.
