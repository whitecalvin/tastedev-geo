# 래스터 색상표 동등성 재현 — 2026-10-24

이 기록은 main d70855b 이후의 개발 검증이다. 패키지 생성·설치·운영 배포를 포함하지 않는다.

1. Rust 1.99.1 / Cargo.lock / target/release-gate를 사용한다. 입력·실행 파일 SHA와 checkpoint를 먼저 확인하고, 바뀌지 않은 성공 게이트를 반복하지 않는다.
2. packaging/sample-data를 전용 resources/verification/raster-colormap-20261024/native-data에 복사한다. 기존 복사본·소스·운영 데이터는 덮어쓰지 않는다. setup-reference.py는 개발 Linux 장비의 /mnt/data/build/tastegeo-raster-colormap-20261024 아래에 별도 GeoServer 데이터를 준비한다. Java 임시 경로와 TMPDIR도 이 경로 아래에 둔다.
3. fixtures/contract.json의 Float32 경계값과 8종 SLD를 사용한다. 원본 TIFF 16×4(EPSG:4326, NoData=-9999) 및 NaN TIFF 2×4를 별도 저장소로 발행한다. publish-fixtures.py는 이 격리 복사본에만 실행한다. 실제 GeoServer가 생성한 레이어/coverage XML을 Native 복사본에 옮긴다.
4. 전용 Native18982, GeoServer18983(SSH 터널), Admin3346을 loopback으로만 실행한다. 런타임은 매번 별도 임의 자격 증명을 state에 만들며, 해당 state·CDP 주소·일반 서버 로그는 공개 근거 묶음에 포함하지 않는다. 동일한 기존 Admin standalone 빌드와 소스601개 SHA를 확인해 재사용한다.
5. matrix.py baseline으로 기준 응답을 확보한다. 이후 동일 입력의 기준 응답은 재사용하고 Native만 갱신한다. 지도35·범례24·조회134와 추가 범위 밖 지도24를 RGB(투명 픽셀 포함)·알파·JSON 의미로 각각 비교한다. 지도는 WMS1.1.1/EPSG:4326의 동일 BBOX·크기·스타일, 값 조회는 각 원본 셀의 동일 X/Y를 사용한다.
6. Native 변경 후 preserve-251.mjs/analyze.py와 refresh-preserved.py로 기존 지도·조회251, 스타일48, 범례29 및 예외2를 대조한다. 기존 투명 픽셀 RGB 등의 분류는 유지하고 이전 성공의 의미를 확대하지 않는다. 원본 응답·분석을 함께 보관한다.
7. 전용 브라우저에서 colormap-browser.mjs를 실행한다. 양 연결의 원본 SLD → ramp/intervals/values 수정 → 임시 스타일 미리보기와 범례를 확인하고 실제 지도 미리보기에서 원본 값을 조회한다. 실제 upstream PNG를 받은 뒤 이전 지도·범례 응답을 보류하여 새 응답 이후 전달하고 화면의 Blob SHA·canvas SHA가 유지되는지 확인한다. 두 연결의 동일 화면 캡처도 보존한다.
8. 최종 소스에서 전체 Native Debug/Release, Clippy all-targets, Release build를 확인한다. Windows 링크 권한 때문에 중단된 경우 통과한 이름을 --skip으로 제외하고 실패·미실행 검사부터 재개한다. 실패 로그도 보존한다. 별도 설치 시험으로 확대하지 않는다.
9. 결과 JSON·원문 압축·검증 로그·스크린샷과 입력·산출물 SHA를 guides에 정리한다. state, 비밀 값, CDP 연결 주소, 실행 바이너리나 target 캐시는 이 근거 묶음에 넣지 않는다.
10. 종료 시 기록된 소유 PID와 명령줄을 확인한다. 로컬 컨트롤러 stop marker로 해당 자식만 종료하고, 원격 Java는 전용 reference-data 경로와 start.jar가 일치할 때만 종료한다. 브라우저 전용 세션만 닫고 전용 포트 해제를 확인한다. 데이터·캐시·이전 근거는 보존한다.

이 테스트는 고정된 입력과 폰트의 샘플 계약이다. 모든 WMS 옵션, 모든 SLD, 폰트·플랫폼, 독립 QA 및 설치·운영 적합성의 포괄적 합격을 뜻하지 않는다.
