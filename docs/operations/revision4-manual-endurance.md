# Revision 4 수동 24시간 내구시험

## 목적과 현재 상태

이 절차는 운영자가 revision 4 zero-state 시험을 직접 실행하고 결과를 판정하기 위한 runbook이다.
Codex 또는 다른 자동화는 이 작업을 시작하거나 실패 뒤 재실행하지 않는다.

2026-09-08 현재 source `bcc16f250544236ac8d7a84e46e843674f7e8fad`의 Ubuntu x86_64
preview Attempt 2가 정확히 한 번 실행되어 86,400초 summary와 306,396 pairs, 양쪽 오류 0,
readiness/memory 보존을 충족했다. 완료된 Attempt 2는 다시 시작·resume·복제하지 않는다. 결과는
`docs/evidence/revision4-linux-preview-bcc16f2-attempt2.json`과 ADR 0565에 고정했으며
`release_evidence=false`다. 아래 절차는 새 release profile에 대해 별도 실행이 명시적으로 필요한
경우에만 사용하는 일반 운영 절차다.

기존 실패 checkpoint와 분류 파일은 진단 증거다. 서로 다른 실행을 이어 붙이거나 합치지 않으며,
`ResumeFromCheckpoint`를 사용하지 않는다. 메모리 하한, 오류 예산 또는 응답 판정을 낮춘 실행은 최종
릴리스 증거가 아니다.

현재 검증 기준 source는 exact-main `bcc16f250544236ac8d7a84e46e843674f7e8fad`다. 다른 source의 Candidate, hosted artifact 또는
qualification manifest로 새 실행을 시작하지 않는다. 실행 호스트에서 full 40-character HEAD가 exact-main과
일치하고, Candidate binary와 newest qualification manifest가 그 HEAD에 결합됐는지 release-binding
preflight로 검증한다. HEAD가 이후 변경되면 이 문서의 짧은 식별자를 신뢰하지 말고 새 exact-main과
동일 source의 hosted/reference qualification을 다시 확보한다.

## 고정 계약

- 예약 작업 이름: `TasteGeo-Revision4-86400`
- 실행 시간: `86,400`초
- workload revision: `4`
- reference/candidate 오류 예산: 각각 `0`
- Candidate 시작 횟수: `1`
- 시작 가용 메모리 하한: `16,384` MiB
- 실행 중 가용 메모리 하한: `4,096` MiB
- 시작 방식: zero-state, `SkipBuild`, no-resume
- 예약 정책: `IgnoreNew`, 자동 재시작 `0`, 미래 자동 trigger 없음

`16,384` MiB는 기계적 최소값이지 성공 보장값이 아니다. 이미 더 높은 시작 여유에서도 호스트의
다른 프로세스가 메모리를 장시간 소비해 실패했으므로, 가능하면 `20,480` MiB 이상을 확보하고 불필요한
브라우저·개발 도구를 종료한다. GeoServer와 PostGIS가 의존하는 JVM, WSL 또는 컨테이너는 종료하지 않는다.

## 1. 시작 전 동결

시험이 끝날 때까지 다음 항목을 변경하지 않는다.

- Rust source HEAD와 Candidate 실행 파일
- 기준 GeoServer 설정, 확장 JAR과 image-processing worker 수
- 기준 data directory와 PostGIS fixture
- 환경변수, 인증 identity와 네트워크 경로
- Rust build 산출물과 qualification artifact

관리자 PowerShell에서 프로젝트 루트로 이동한다. 명령행, 화면 캡처 또는 기록 파일에 환경변수 실제
값, URL, 호스트, 비밀번호, 토큰이나 연결 문자열을 넣지 않는다.

## 1.1 다른 Windows PC로 이전

revision 4는 기준 GeoServer와 같은 PC에서 실행할 필요가 없다. 다른 Windows PC를 전용 Candidate
내구시험 호스트로 사용할 수 있으며, 기준 GeoServer와 PostGIS는 네트워크로 접근 가능한 별도 호스트에
남겨도 된다. 다음 조건을 모두 만족해야 한다.

- PowerShell 7, Git과 프로젝트가 고정한 Rust toolchain이 설치되어 있다.
- 이 저장소의 `tools/`, `tests/`, `docs/`와 Rust 저장소를 포함한 전체 orchestration root를 복사한다.
  `.env`, 기존 `target/endurance`, `.runtime`, 로그와 credential 파일은 복사하지 않는다.
- Rust 저장소는 remote `main`의 exact release revision을 fetch한 뒤 detached checkout하고 tracked dirt가
  없어야 한다. branch 이름이 아니라 full HEAD로 검증한다.
- 다른 PC에서 `.env`를 새로 만들고 변수 이름만 동일하게 구성한다. 실제 endpoint, 인증정보와 연결
  문자열은 파일 밖으로 출력하지 않는다.
- `GEOSERVER_DATA_DIR`은 시험 동안 변경되지 않는 동일 snapshot을 가리키며, 기준 GeoServer와 PostGIS는
  다른 PC에서 24시간 동안 안정적으로 접근 가능해야 한다.
- `SkipBuild`로 실행할 `rust/target/debug/tastegeo-server.exe`와 newest
  `target/reference-raster-cache-qualification/final-*` 디렉터리는 같은 exact source에서 만들어진 bytes를
  함께 이전한다. qualification 디렉터리의 manifest와 다섯 artifact를 부분 복사하지 않는다.
- Candidate binary를 다른 PC에서 다시 build했다면 이전 manifest를 재사용하지 않는다. WMS 10,000,
  WCS 10,000, mixed 4,000 및 paired 300초 qualification을 그 binary와 source로 다시 완료한 후 새
  `final-*` manifest를 생성한다. 다만 manifest 생성기는 기준 GeoServer의 배포 library와 data_dir을
  로컬 파일로 검사하므로, 기준 서버가 원격이면 아래 qualification-host 방식을 사용한다.

Rust source 준비 예시는 다음과 같다. `<EXACT_MAIN_FULL_SHA>`에는 승인된 full SHA만 넣고 환경값이나
credential을 넣지 않는다.

```powershell
git -C rust fetch origin main
git -C rust checkout --detach <EXACT_MAIN_FULL_SHA>
git -C rust status --porcelain=v1
git -C rust rev-parse HEAD
```

두 번째 명령의 출력은 비어 있어야 하고 HEAD는 승인된 full SHA와 같아야 한다. source PC의 `.env`를
복사하지 말고 다른 PC에서 다음 이름을 새로 구성한다.

```text
GEOSERVER_SOURCE
RUST_PROJECT
TARGET_VERSION
REFERENCE_URL
GEOSERVER_DATA_DIR
POSTGIS_URL
REFERENCE_READER_AUTHORIZATION
REFERENCE_ADMIN_AUTHORIZATION
TASTEGEO_DIFF_READER_TOKEN
TASTEGEO_DIFF_ADMIN_TOKEN
```

새 PC에 예약 작업이 없다면 Windows 작업 스케줄러에서 정확히 하나를 만든다.

- 이름: `TasteGeo-Revision4-86400`
- 프로그램: 설치된 `pwsh.exe`
- 시작 위치: 새 PC의 프로젝트 루트
- 인수는 작업 스케줄러의 한 줄 입력란에 다음 내용을 넣는다.

```text
-NoProfile -ExecutionPolicy Bypass -File "<PROJECT_ROOT>\tools\test-endurance.ps1" -DurationSeconds 86400 -PacingMilliseconds 250 -CheckpointSeconds 60 -Port 18105 -StartupTimeoutSeconds 120 -MaxConsecutiveReferenceFailures 3 -MaximumReferenceErrors 0 -MaximumCandidateErrors 0 -MinimumStartFreeMemoryMiB 16384 -MinimumFreeMemoryMiB 4096 -SkipBuild
```

- single action, single disabled 또는 이미 지난 one-time trigger, `IgnoreNew`, restart `0`, 미래 trigger 없음
- 사용자가 로그온하지 않아도 실행할 계정을 선택하되 비밀번호는 Windows credential prompt에만 입력

`<PROJECT_ROOT>`는 새 PC의 실제 절대 경로로 교체하지만 그 경로를 공유 evidence에 기록하지 않는다.
작업 생성 후 아래 audit가 PASS하기 전에는 시작하지 않는다. 기존 PC와 새 PC 중 한 곳에서만 revision 4를
실행하며, 두 예약 작업을 동시에 시작하지 않는다.

## 1.2 qualification host와 정확한 생성 순서

권장 구성은 기준 GeoServer가 설치된 기존 PC를 qualification host로 사용하고, 24시간 실행만 다른 PC로
옮기는 것이다. qualification host에서 exact-main source로 Candidate를 build한 뒤 그 exact binary를
다른 PC에 복사한다. 다른 PC에서 binary를 다시 build하지 않는다.

qualification host에는 다음 파일이 먼저 존재해야 한다.

- 기준 GeoServer에 실제 배포된 `concurrent-tile-cache-0.9.2.jar`
- 같은 bytes의 재현 build artifact
- `tileThreads=7`인 동결된 기준 data_dir
- 보존된 `revision4-seq249` 및 `revision4-wcs-serialized-seq53` 실패 checkpoint
- exact-main에서 build한 `rust/target/debug/tastegeo-server.exe`

기존 실패 checkpoint는 수정하거나 다음 실행에 resume하지 않는다. 새 PC에 전체 orchestration root를
처음부터 복사할 때는 `target/endurance`를 제외하되, 위 두
`target/endurance-failures/<id>/checkpoint.json` 진단 파일은 qualification host에 그대로 보존한다.

qualification host의 관리자 PowerShell에서 다음 순서로 실행한다. 각 명령이 실패하면 뒤 명령을 실행하지
않으며, 성공한 서로 다른 실행을 합치지 않는다.

```powershell
pwsh -NoProfile -File tools/check-environment.ps1
cargo build --manifest-path rust/Cargo.toml -p tastegeo-server
pwsh -NoProfile -File tools/test-reference-wcs-qualification.ps1 -Mode WmsOnly -Iterations 10000
pwsh -NoProfile -File tools/test-reference-wcs-qualification.ps1 -Mode WcsOnly -Iterations 10000
pwsh -NoProfile -File tools/test-reference-wcs-qualification.ps1 -Mode Mixed -Iterations 1000
pwsh -NoProfile -File tools/test-endurance.ps1 -DurationSeconds 300 -PacingMilliseconds 250 -CheckpointSeconds 60 -Port 18115 -StartupTimeoutSeconds 120 -MaxConsecutiveReferenceFailures 3 -MaximumReferenceErrors 0 -MaximumCandidateErrors 0 -MinimumStartFreeMemoryMiB 16384 -MinimumFreeMemoryMiB 4096 -SkipBuild
```

`Mixed`는 네 workload를 iteration마다 한 번씩 실행하므로 `-Iterations 1000`이 정확히 4,000 requests다.
`-Iterations 4000`은 16,000 requests가 되어 manifest 계약과 일치하지 않는다. paired 300초 실행은 기존
`target/endurance` 결과를 zero-state로 교체하므로, 보존이 필요한 과거 실패 evidence를 먼저 별도
failure 디렉터리에 옮긴다.

모든 요청과 paired 실행의 오류가 0일 때만 manifest를 생성한다. 다음 명령의 두 path 인수는 qualification
host의 실제 로컬 디렉터리이며, 명령 출력이나 전달 문서에 그 값을 기록하지 않는다.

```powershell
pwsh -NoProfile -File tools/capture-reference-raster-cache-qualification.ps1 -LibraryDirectory "<GEOSERVER_WEBAPP_LIB>" -DataDirectory "<GEOSERVER_DATA_DIR>"
pwsh -NoProfile -File tools/test-endurance-release-binding-preflight.ps1 -Port 18114
```

첫 명령은 WMS 10,000, WCS 10,000, mixed 4,000, paired 300초, source HEAD, Candidate binary, ImageN patch와
다섯 artifact를 새 `final-*` manifest에 결합한다. 두 번째 명령은 의도적으로 불가능한 시작 메모리에서
중단하지만 `ENDURANCE_RELEASE_BINDING_PREFLIGHT_GATE=PASS`를 반환해야 한다. checkpoint/summary와
listener를 변경하지 않아야 한다.

그 뒤 다음 생성기를 사용해 새 전달 디렉터리를 만든다. 기존 디렉터리를 덮어쓰지 않으며, 출력에는
경로나 digest를 표시하지 않는다.

```powershell
pwsh -NoProfile -File tools/prepare-revision4-remote-host-bundle.ps1 -OutputDirectory "<NEW_TRANSFER_DIRECTORY>"
```

생성기는 다음 항목을 하나의 묶음으로 복사하고 `transfer-manifest.json`에 source commit, 상대 경로,
크기와 SHA-256을 결합한다.

- exact `rust/target/debug/tastegeo-server.exe`
- 방금 생성한 complete `target/reference-raster-cache-qualification/final-*` 디렉터리
- exact-main checkout 식별자와 파일별 SHA-256만 포함한 비민감 전달 manifest

다른 PC에서는 exact-main source를 checkout한 뒤, 아직 원래 전달 디렉터리 안에 있는 bytes를 먼저
검증한다.

```powershell
pwsh -NoProfile -File tools/verify-revision4-remote-host-bundle.ps1 -BundleDirectory "<TRANSFER_DIRECTORY>"
```

검증기는 정확히 8개 파일만 허용하고 파일·디렉터리 link, 예상 밖/누락 파일, 크기·digest 변조,
source/binary/qualification 불일치를 거부한다. PASS 후 전달한 `server.exe`와 `qualification` 디렉터리의
내용을 각각 `rust/target/debug/tastegeo-server.exe`와 새
`target/reference-raster-cache-qualification/final-*`에 배치한다. 이어 release-binding preflight를 다시
PASS시킨다. source, binary 또는 artifact digest가 다르면 전송 오류를 고치거나 qualification을 처음부터
다시 수행하며 어느 manifest도 편집하지 않는다.

## 2. 읽기 전용 preflight

다음 세 명령이 모두 성공해야 한다.

```powershell
pwsh -NoProfile -File tools/check-environment.ps1
pwsh -NoProfile -File tools/update-endurance-scheduled-task.ps1
pwsh -NoProfile -File tools/test-endurance-release-binding-preflight.ps1
```

기대 결과는 다음과 같다.

- 필수 환경변수 이름이 모두 `PRESENT`
- reference와 candidate reader/admin identity가 각각 `DISTINCT=True`
- 세 경로가 접근 가능하고 Rust 경로가 쓰기 가능
- 기준 GeoServer와 PostGIS가 `REACHABLE`
- 예약 작업 audit가 `ENDURANCE_SCHEDULED_TASK_AUDIT=PASS`
- release binding preflight가 `ENDURANCE_RELEASE_BINDING_PREFLIGHT=PASS`

예약 작업 audit가 `UPDATE_REQUIRED`이면 실행하지 않는다. 먼저 대화형 관리자 PowerShell에서 다음을
한 번 실행하고 기존 예약 작업 계정의 자격증명을 Windows prompt에 입력한다. 비밀번호를 명령행에
넣지 않는다.

```powershell
pwsh -NoProfile -File tools/update-endurance-scheduled-task.ps1 -Apply
```

가용 메모리와 idle 상태를 확인한다.

```powershell
$os = Get-CimInstance Win32_OperatingSystem
$freeMiB = [math]::Floor($os.FreePhysicalMemory / 1024)
$task = Get-ScheduledTask -TaskName 'TasteGeo-Revision4-86400'
$info = $task | Get-ScheduledTaskInfo
[pscustomobject]@{
    FreeMemoryMiB = $freeMiB
    StartMinimumMiB = 16384
    PreferredMiB = 20480
    TaskState = [string]$task.State
    LastTaskResult = $info.LastTaskResult
}
```

`FreeMemoryMiB`가 `16,384` 미만이거나 `TaskState`가 `Ready`가 아니면 시작하지 않는다. 관련 runner,
Candidate 또는 같은 포트 listener가 하나라도 있으면 중복 여부를 먼저 해결한다.

## 3. 정확히 한 번 시작

모든 preflight가 통과한 같은 관리자 PowerShell에서 다음 명령을 한 번만 실행한다.

```powershell
Start-ScheduledTask -TaskName 'TasteGeo-Revision4-86400'
```

즉시 상태를 한 번 확인한다.

```powershell
Get-ScheduledTask -TaskName 'TasteGeo-Revision4-86400' |
    Select-Object TaskName, State
```

`Running`이면 다시 `Start-ScheduledTask`를 호출하지 않는다. `tools/start-endurance-background.ps1`은
이 release-intent 절차에서 사용하지 않는다.

## 4. 비간섭 모니터링

시험 중에는 checkpoint만 읽는다. 기준 서버에 별도 qualification, 차등, 성능 또는 브라우저 요청을
추가하지 않고 build, 재시작, 설정 변경도 하지 않는다.

```powershell
$checkpoint = Get-Content -Raw target/endurance/checkpoint.json | ConvertFrom-Json
[pscustomobject]@{
    Revision = $checkpoint.workload_revision
    Sequence = $checkpoint.checkpoint_sequence
    Completed = $checkpoint.completed
    ElapsedSeconds = $checkpoint.completed_duration_seconds
    PairCount = $checkpoint.pair_count
    CandidateStarts = $checkpoint.candidate_process_starts
    ReferenceErrors = $checkpoint.reference.error_count
    CandidateErrors = $checkpoint.candidate.error_count
    ReadinessPreserved = $checkpoint.candidate.readiness_preserved
    FreeMemoryCurrentMiB = $checkpoint.host_memory.free_memory_current_mib
    FreeMemoryMinimumMiB = $checkpoint.host_memory.free_memory_minimum_mib
    MemoryPreserved = $checkpoint.host_memory.requirement_preserved
    QualificationArtifacts = $checkpoint.source_binding.qualification_artifact_count
}
```

정상 진행 조건은 revision `4`, Candidate 시작 `1`, 양쪽 오류 `0`, readiness/memory `True`,
qualification artifact `5`, 증가하는 sequence/elapsed/pair count다. 하나라도 깨지거나 task가 예기치 않게
`Ready`로 돌아오면 실패로 판정하고 자동 재실행하지 않는다.

## 5. 완료 판정

작업이 `Ready`로 돌아온 뒤 `LastTaskResult`가 `0`이고 `target/endurance/summary.json`이 존재해야 한다.
summary에서 다음을 모두 확인한다.

- `completed=true`
- `workload_revision=4`
- `requested_duration_seconds=86400`
- `completed_duration_seconds=86400`
- `candidate_process_starts=1`
- reference/candidate `error_count=0`
- Candidate `readiness_preserved=true`
- host memory `requirement_preserved=true`
- workload 수 `4`, workload별 pair 합계와 전체 `pair_count` 일치
- reference/candidate request count와 전체 `pair_count` 일치
- source binding 존재, qualification artifact 수 `5`
- source, Candidate binary, qualification manifest와 ImageN patch digest가 시작 전 binding과 동일

이 조건을 모두 만족한 summary만 후속 signed component evidence와 immutable final bundle 입력으로
사용한다. checkpoint만 있거나 일부 시간만 성공한 실행은 완료 증거가 아니다.

## 6. 실패 처리

실패하면 현재 checkpoint와 관련 비민감 로그를 새로운 timestamp 디렉터리에 복사해 보존한다. 기존
실패 디렉터리를 덮어쓰지 않는다. 최소 분류에는 workload revision, sequence, elapsed, pair count,
양쪽 오류 수, readiness, 메모리 시작/최소/현재 값, task result와 `completed=false`를 기록한다.

그 후 다음을 지킨다.

- `summary.json`이 없으면 생성하거나 합성하지 않는다.
- checkpoint를 수정하거나 다음 실행에 resume하지 않는다.
- 오류 예산, 메모리 하한 또는 허용오차를 낮추지 않는다.
- 원인을 해결하고 qualification/source/binary binding을 다시 검증하기 전에는 새 실행을 시작하지 않는다.
- 새 실행은 새로운 명시적 운영자 결정으로 zero-state에서 정확히 한 번 시작한다.

## 7. 후속 전달

성공 시 summary와 source binding의 비민감 필드만 전달한다. 실패 시 보존 디렉터리 이름과 분류만
전달한다. 두 경우 모두 환경변수 실제 값, URL, 호스트, 비밀번호, 토큰 및 연결 문자열은 공유하지 않는다.

다른 PC에서 성공 evidence를 회수할 때는 `target/endurance/summary.json`, 같은 실행의
`checkpoint.json`, 사용한 complete `final-*` qualification directory 및 exact Candidate binary를 하나의
새 read-only 전달 디렉터리에 함께 복사한다. 파일별 SHA-256을 별도 manifest에 기록하고 원본은 유지한다.
검증 PC는 summary의 source/binary/qualification binding을 이전 bytes에서 다시 확인한다. 일부 파일만
전달하거나 서로 다른 실행·호스트의 checkpoint/summary를 조합하지 않는다.
