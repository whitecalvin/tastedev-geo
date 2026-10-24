# 재현과 실패 지점 재개

1. RESULT.ko.md·checkpoint.json·input-manifest.json에서 정확한 소스/의존성/컴파일러·산출물·샘플·참조 JAR 해시를 확인합니다. 0.2.25 메타데이터는 다른 세션이 올린 것이며 작업 중 버전을 다시 올리지 않았습니다.
2. 실행은 제품 `resources/verification/style-scope-20261024` 같은 작업 전용 폴더에서 합니다. 정본 guide에서 직접 실행해 인증 파일이나 샘플 사본을 만들지 않습니다. 스크립트와 style-fixtures.json을 복사하고 원문 gzip을 작업 폴더에 풉니다. state·bin·샘플 사본은 정본 자료에 포함하지 않습니다.
3. setup-reference.py는 개발102의 `/mnt/data/build` 아래 사본과 Java 임시 경로를 사용합니다. 공식2.27.1 배포본의 기존 runtime을 읽으며 먼저 288 JAR·Java21·환경 계약을 확인합니다. 운영 runtime을 복사하거나 기본 포트에서 시작하지 않습니다.
4. runtime.mjs는 전용 loopback 18962/18963/3342만 사용합니다. 새 Native 사본에는 원본 샘플을 복사한 뒤 경로를 검증해 style-fixtures.json의 파일을 추가합니다. baseline은 이전의 검증된 Admin distDir, `--final`은 `.runtime/style-scope-20261024`를 사용합니다. 각각의 빌드 ID를 대조합니다. 기본 Native는 target/release-gate/release 산출물이며 이전 후보는 STYLE_SCOPE_NATIVE_EXE로 명시합니다.
5. Rust는 고정1.99.1·기존 target/release-gate를 사용합니다. 이 작업은 공유 카탈로그 필드 변경으로 전체 Debug/Release를 수행했습니다. 이후 Catalog 검증 함수 정리와 그룹 회귀 수정은 해당 Catalog 또는 WMS·Server 범위만 갱신했습니다. 성공한 범위를 다시 전부 실행하지 않습니다. 전체 Clippy·fmt와 최종 Native build 로그를 확인합니다.
6. matrix.mjs의 동일 요청을 Native와 GeoServer에 보냅니다. analyze-matrix.py는 지도 RGB/알파, GeoJSON 의미, 범례 주 색상·예외를 구분합니다. **범례 `pass`는 픽셀 배치 동일성을 뜻하지 않습니다.** default/global 동명 충돌, 명시 이름, 고유 다른 작업 공간 fallback, 미등록 이름, 그룹의 저장된 전역 스타일 참조를 확인합니다.
7. preserve-251.mjs는 이전 참조 응답을 유지하고 현재 Native의 259개 응답만 갱신합니다. analyze.py의 작업 폴더와 251개 보존 목록을 확인한 뒤 `--product-strict --preservation-strict`로 분석합니다. 이전 정본을 수정하지 않습니다.
8. 전용 agent-browser를 열고 그 세션의 CDP URL만 cdp.txt에 저장합니다. raster-browser.mjs는 실제 두 연결에서 범위 이동·DEM/RGB 표시·값 조회를 수행하고 compare-raster.py로 원문을 비교합니다. final-browser.mjs와 parity-browser.mjs는 실제 응답을 보류·재전달하고 이전 결과 혼입과 두 탭의 연결 전환을 검사합니다. 일반 서버 응답을 가짜 데이터로 교체하지 않으며 전송 오류 사례만 장애를 주입합니다.
9. audit-inputs.py로 원본/Native 242파일·참조288 JAR를 확인합니다. 종료 시 자기 stop 표식으로 런타임을 닫고 원격 PID의 명령줄에 자기 reference-data가 있는지 확인한 뒤 종료합니다. 전용 브라우저와 포트 해제도 확인합니다. 다른 세션·캐시·이전 근거는 종료하거나 삭제하지 않습니다.
10. 설치 패키지·설치/업그레이드/롤백 시험·운영 배포·게시·커밋/푸시는 이 검증에 포함하지 않습니다. 다음 검사에서 범례 배치까지 다룰 경우 현재의 스타일 계약과 구분해 별도 기준을 추가합니다.
