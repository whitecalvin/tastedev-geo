# 재개·검증 안내

판정은 `checkpoint.json`, 소스·기본/검증 실행 파일·번들 지문은 `input-manifest.json`, 공유 파일 지문은 `artifacts.json`을 기준으로 확인합니다. 로그는 `logs.zip`, 행렬·브라우저·UI fixture의 공개 포인터는 gzip JSON, 발행 키/상태는 `publication-records.json`에 있습니다.

- 실행 cwd는 제품 루트, 원시 작업은 `resources/verification/publication-persistence-20261029`입니다. 실제 비밀과 CDP 파일은 공유 근거에 포함하지 않았습니다.
- 기존 `target/release-gate` 구성 캐시를 재사용했습니다. `cargo test -p tastegeo-server --target-dir target/release-gate`, 같은 명령의 `--release`, `cargo clippy -p tastegeo-server --all-targets --target-dir target/release-gate -- -D warnings`, 기본 Release 빌드를 통과했습니다.
- 기본 제품 파일/심볼을 artifacts/build 아래 product에 보존한 뒤 명시적 `--features persistence-faults`의 lint/build를 수행해 fault에 보존했습니다. feature가 없는 제품 코드는 제어 파일을 읽지 않습니다. 기본 제품과 검증용 바이너리를 혼용하지 않습니다.
- `runtime.mjs`는 소유 포트가 비었는지 검사하고 새 카탈로그·상태·격리 DB만 사용합니다. `matrix.mjs`는 주 파일/백업의 지점을 특정하고 marker를 관찰한 뒤, pause를 해제하기 **전에** 소유 자식 프로세스를 종료합니다. 통과 사례와 trial의 prepared/armed/restarted/reconciled/done을 보존하여 첫 실패 단계부터 재개합니다.
- 최초 잘못된 pause 순서의 trial은 invalidatedTrials에 남겨 두었습니다. 해당 입력/키를 지우거나36개 성공에 합치지 않습니다.
- `prepare-ui.mjs`는 원래 키를 저장한 실제 실패 작업과 정확한 주 파일 복원본을 만든 뒤 시험 파일만 손상시킵니다. `browser.mjs`는 두 소유 세션에서 상태·계정 차단·복원·재시작·같은 키 재개를 검증합니다. 기록된 PASS는 같은 입력일 때 재사용하고 환경이 다르면 새 기록을 만듭니다.
- agent-browser0.39.1을 사용하고 모든 세션 호출/주소 조회에 같은 `--idle-timeout 0`을 유지합니다. 현재 CLI의 skills 자료 부재는 기존 help/typed API 문서로 보완했습니다. 사용자 데스크톱/운영 브라우저는 제어하지 않았습니다.
- `postgis.mjs` 최초 생성은 기존 클러스터를 거부합니다. 기존 클러스터를 재개할 때 initdb를 반복하지 말고 데이터 디렉터리·포트·역할을 먼저 확인합니다. 종료는 `stop` 파일, 소유 세션 close, 실제 DB 데이터 경로를 확인하는 `postgis.mjs stop` 순서입니다. 원시 자료·DB·키·캐시는 삭제하지 않습니다.

Admin은 `npm test`, `npm run lint`, 기존 격리 distDir의 Next build를 통과했습니다. 단독 typecheck에서 기존 테스트 fixture의 NODE_ENV 누락을 수정한 후 `npm run typecheck`와 connection-versions7건·해당 파일 lint만 갱신했습니다. 제품 런타임 코드/산출물은 그대로여서 반복 빌드하지 않았습니다. Node 별도 Debug/Release 시험 구성은 없습니다. 생성 tsconfig include는 HEAD 설정과 의미 비교 후 원래 바이트로 복원했습니다.

운영 배포·패키지·설치 시험·버전/태그 변경은 이 재개 절차에 포함하지 않습니다.
