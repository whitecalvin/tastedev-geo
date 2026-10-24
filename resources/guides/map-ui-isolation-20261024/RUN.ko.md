# 재현·실패 지점 재개

1. RESULT.ko.md·checkpoint.json·input-manifest.json에서 소스/의존성/실행 파일·샘플·참조 라이브러리 SHA와 성공 게이트를 확인합니다. 원본·기존 근거를 덮지 않습니다.
2. 실행은 제품 `resources/verification` 아래 작업 전용 폴더에서 합니다. 정본 guide에서 runtime을 직접 실행하지 않습니다. 스크립트를 복사하고 `responses.json.gz`를 작업 폴더에 풉니다. 운영 환경 변수는 제거하고 loopback·샘플 사본·자체 인증 저장소만 사용합니다. state/fixture.json 등 임시 인증 파일을 로그나 커밋 자료에 넣지 않습니다.
3. setup-reference.py는 개발 102의 전용 reference-data와 `/mnt/data/build` 임시 경로를 사용합니다. 기존 원격 runtime을 재사용하기 전에 JAR·Java·폰트·환경 계약을 확인합니다. 운영 서버 또는 기본 포트에서 시작하지 않습니다.
4. runtime.mjs의 baseline은 기존 `.next`를 읽습니다. final은 `TASTEGEO_DIST_DIR=.runtime/map-ui-isolation-20261024`의 production 빌드를 사용합니다. 빌드 전에 그 산출물로 실행 중인 자신의 Admin을 정상 종료합니다. 기존 `.next`/다른 세션 런타임은 건드리지 않습니다. Node 24.11.1, Next 16.2.6을 사용했습니다.
5. 전용 agent-browser 세션의 CDP URL을 cdp.txt에 저장합니다. baseline-browser.mjs는 실제 응답 역전 결함을 기록합니다. final-browser.mjs는 수정 후 8개 시나리오, parity-browser.mjs는 두 연결 조작·PNG 원문·두 탭 쿠키 변경·이미지 역전·전송 실패를 확인합니다. 각 스크립트는 실제 선택·입력·서버 응답을 사용합니다. 세션이 만료되면 검증 계정으로 재로그인하고 실패한 지점만 재개합니다.
6. resume-browser.mjs는 스타일과 작은 화면 조회의 보완 기록입니다. compare-browser.py는 이전 원문 중 입력이 그대로인 조작과 보완된 요청 종류만 결합하며 파일 출처를 유지합니다. 실제 PNG를 decode해 보이는 RGB와 알파를 비교하고 semantic.py로 GeoJSON을 비교합니다. 빈 래스터 비교를 양성 콘텐츠 근거로 세지 않습니다.
7. preserve-251.mjs는 기존 참조 원문을 유지하며 현재 Native의 259개 HTTP 응답만 갱신합니다. analyze.py `--product-strict --preservation-strict` 및 251개 보존 목록을 사용합니다. audit-inputs.py는 242개 샘플·288개 참조 라이브러리를 읽기 전용으로 확인합니다.
8. 종료는 작업 전용 stop 표식을 사용하고 원격 PID 명령줄에 자기 reference-data가 있는지 확인한 뒤 해당 프로세스만 종료합니다. 전용 브라우저를 닫고 포트 해제를 확인합니다. 전체 캐시 삭제·패키지 생성·설치 시험·운영 배포는 이 검증에 포함하지 않습니다.
