# 차등 비교 실행

`compat-tests`는 기준 fixture와 Rust 구현 결과를 의미 비교하는 Phase 0 도구다.

```text
cargo run -p tastegeo-compat-tests -- --kind xml --reference <reference> --candidate <candidate>
cargo run -p tastegeo-compat-tests -- --kind capabilities --reference <reference> --candidate <candidate>
cargo run -p tastegeo-compat-tests -- --kind json --reference <reference> --candidate <candidate> --numeric-tolerance 0.000001
cargo run -p tastegeo-compat-tests -- --kind geojson --reference <reference> --candidate <candidate> --numeric-tolerance 0.000001
cargo run -p tastegeo-compat-tests -- --kind image --reference <reference> --candidate <candidate>
cargo run -p tastegeo-compat-tests -- --kind image --reference <reference> --candidate <candidate> --max-changed-fraction 0.001 --max-mean-absolute-error 0.5 --min-ssim 0.995
cargo run -p tastegeo-compat-tests -- --kind metadata --reference <reference> --candidate <candidate>
cargo run -p tastegeo-compat-tests -- --kind ogc-exception --reference <reference> --candidate <candidate> --markdown-report <report.md>
```

현재 비교 정책은 다음과 같다.

- XML: namespace URI와 local name을 사용하고 prefix, 속성 순서, 서식 공백과 주석을 무시한다.
- Capabilities: WMS/WFS/WMTS/WCS service와 negotiated response version, published resource identifier set을 exact 비교하고 service별 core required operation을 강제한다. candidate-only operation은 거부하며 reference-only optional/write operation만 첫 core profile의 명시적 subset으로 허용한다. provider text, endpoint authority, schema location과 vendor metadata는 이 판정에 포함하지 않는다.
- JSON: 객체 키 순서를 무시하고 명시된 숫자 허용오차를 적용한다.
- GeoJSON: feature ID 순으로 정규화하고 스키마·속성·기하 구조와 좌표 허용오차를 비교한다.
- 이미지: 크기, 변경 픽셀 비율, 채널 평균 절대 오차와 SSIM을 계산한다. 기본은 exact이며 허용오차는 세 지표를 모두 만족해야 통과한다.
- HTTP fixture: 상태, Content-Type과 body kind를 비교하고 실행 시간·해시는 별도 증거로 취급한다.
- OGC 오류: exception code, locator와 안정된 메시지 범주를 비교한다.

WMS 기준 이미지 fixture는 binary-safe 캡처 후 다음 명령으로 signature, hash, decode 및 exact golden 보존을 검증한다.

```powershell
.\tools\test-wms-image-fixtures.ps1
```

`tests/fixtures/reference-images`는 기준 GeoServer 관측값이다. 동일 데이터·스타일을 사용하는 Rust 서비스 candidate와의 서비스 차등 승인은 아직 별도 게이트이며, 기준 이미지 자기 일치 시험을 Rust 호환성 완료 증거로 해석하지 않는다.

실제 configured data_dir를 사용하는 bounded live candidate 캡처와 비교는 다음 명령으로 재현한다. 스크립트는 환경변수 값을 출력하거나 report에 저장하지 않는다.

```powershell
pwsh -NoProfile -File tools/capture-candidate.ps1
pwsh -NoProfile -File tools/compare-live-captures.ps1
```

WFS 오류 검증 순서와 namespace/paging/output/filter 의미를 고정한 비파괴 경계 프로파일은 별도 target 캡처로 실행한다. 실제 응답은 fixture로 자동 승격하지 않으며 report에는 값이나 URL을 기록하지 않는다.

```powershell
pwsh -NoProfile -File tools/capture-reference.ps1 -RequestManifest tests/fixtures/requests/wfs-boundary.json -OutputRoot target/live-differential/wfs-boundary-reference
pwsh -NoProfile -File tools/capture-candidate.ps1 -RequestManifest tests/fixtures/requests/wfs-boundary.json -OutputRoot target/live-differential/wfs-boundary-candidate -Port 18082
pwsh -NoProfile -File tools/compare-live-captures.ps1 -RequestManifest tests/fixtures/requests/wfs-boundary.json -ReferenceRoot target/live-differential/wfs-boundary-reference -CandidateRoot target/live-differential/wfs-boundary-candidate -ReportPath target/live-differential/wfs-boundary-report.json
```

보고서는 `target/live-differential/report.json`에 status, base Content-Type, 선택된 semantic comparator의 pass/fail만 기록한다. candidate 원문은 빌드 target 아래에만 저장되며 fixture 승격 전 별도의 비식별 검토가 필요하다.

source/active catalog의 이름 없는 집계는 다음 명령으로 생성한다.

```powershell
pwsh -NoProfile -File tools/analyze-active-catalog.ps1
```

결과 JSON은 build target 아래에 저장되며 count와 stable issue code만 포함한다.

비교 결과는 JSON으로 출력하며 선택적으로 Markdown 보고서를 생성한다. 현재 Phase 0 정책은 정확 비교를 기본으로 하고 숫자 허용오차만 명시적 CLI 인자로 허용한다. 서비스별 승인 허용오차는 실제 골든 시험이 추가될 때 버전 관리되는 정책으로 분리한다.

전체 matrix 실행 전 새 PowerShell 프로세스의 하위 스크립트 상태 판정을 다음 회귀로 확인한다.

```powershell
pwsh -NoProfile -File tools/test-differential-matrix.ps1 -SelfTest
```

하위 `.ps1` 성공은 terminating error 부재와 exact PASS marker로 판정한다. native command 전용인
`$LASTEXITCODE`가 비어 있거나 이전 명령의 값을 가진 상태를 하위 PowerShell 스크립트 결과로
사용하지 않는다. 이 self-test는 live 요청이나 release evidence를 생성하지 않는다. 현재 고정
release 바이너리의 17개 live case와 72개 요청, 별도 reference-backed PostGIS parity는 모두
통과했지만 서명된 clean-source component가 아니므로 릴리스 호환성 상태는 계속 HOLD다.
Authenticated role runner의 현재 계약은 reader/admin 각각의 WMS/WFS/WMTS/WCS
GetCapabilities 성공 응답에 이 구조 판정을 적용하고 정확히 8건을 요구한다. REST authorization을
합친 전체 decision 10건이 모두 일치할 때만 aggregate PASS를 출력하므로 전체 matrix는 76개
요청이다. 기존 WMS/WFS 보존 캡처의 자기 검증은 개발 증거일 뿐이며 새 clean immutable source
live qualification을 대신하지 않는다.
