# WMS 범례 동등성 검증 재현

제품 0.2.25, 시작 main `9ad7aa4`, Rust 1.99.1, Next 16.2.6, Node 24.11.1, GeoServer 2.27.1 / Java 21 기준입니다. 제품 소스와 샘플, 기준 JAR의 최종 SHA는 input-manifest.json 및 input-audit.json에서 확인합니다.

## 격리 경계

- 실행용 파일은 이 문서 폴더에서 제품 `resources/verification/legend-parity-20261024`로 복사하여 사용합니다. 실행 상태·키·데이터 복사본을 근거 문서 폴더에 생성하지 않습니다.
- Native는 원본 `packaging/sample-data`의 별도 복사본, 별도 상태 파일과 임의 인증 값을 사용합니다. TCP 18972 / Admin 3344는 루프백으로만 엽니다.
- 기준 GeoServer는 개발 장비의 `/mnt/data/build/tastegeo-legend-parity-20261024/reference-data` 복사본과 18973 루프백을 사용합니다. 해당 장비의 기존 서비스와 운영 서버에는 접근하지 않습니다. TMPDIR와 Java 임시 폴더도 해당 build 루트 아래에 둡니다.
- 원본 샘플 242개와 기준 GeoServer JAR 288개를 먼저 대조합니다. 범례 다중 규칙 fixture는 격리 복사본에만 추가합니다.
- 실행 전 해당 포트가 비어 있어야 합니다. 기존 프로세스를 종료하거나 운영 연결을 덮어쓰지 않습니다.

## 단계

1. runtime.mjs / setup-reference.py와 style-fixtures.json으로 소유 격리 환경을 준비합니다. 기준 Java 명령과 PID를 보관하고 로컬 터널을 엽니다. 실제 임의 자격 정보는 raw state 폴더에만 둡니다.
2. extend-cases.py의 다중 규칙 SLD를 두 격리 데이터에 추가합니다. Native 최종 시작 시 새 상태 파일로 가져옵니다. 원본 샘플 파일은 수정하지 않습니다.
3. `cargo +1.99.1 run -p tastegeo-wms --example legend-probe --target-dir target/release-gate -- <isolated-data> <extended.json> <output>`으로 오프라인 진단을 실행합니다. compare-probe.py는 보조 진단이며 최종 HTTP 검증을 대신하지 않습니다.
4. 최종 Server Release 실행 파일과 격리 production Admin을 시작합니다. capture-final.py는 고정 요청을 실제 Native HTTP로 보내고, 동일 입력으로 보존된 기준 응답과 크기·원본 RGB·알파를 비교합니다. final-legends.json에 요청과 양쪽 응답을 저장합니다. 미등록 스타일 XML 예외는 상태와 코드로 비교합니다.
5. matrix/analyze-matrix는 기존 스타일 해석 계약48을 대조합니다. preserve-251.mjs / analyze.py는 기존 성공251 요청과 의미 비교를 그대로 보존합니다. `--product-strict --preservation-strict`를 사용하며, 투영 거부·환경 대조·숨은 투명 RGB는 기존 분류를 유지합니다.
6. 전용 브라우저에서 로그인하고 connections.json에 두 격리 연결 식별자를 기록합니다. legend-browser.mjs는 SLD 편집기의 실제 기본·접두사 원본·편집 스타일, 레이어/연결 응답 역전과 오류 후 재시도를 확인합니다. 유효 PNG를 route.fetch로 받은 후 보류하여 역전을 만듭니다. 미등록 스타일은 실제 서버 XML 응답, PNG decode 오류만 통제된 손상 응답을 사용합니다. 새 임시 스타일의 GET을 보류한 연결 전환도 확인하며, 시작 연결에 고정한 이전 작업이 새 연결로 POST/PUT을 이어 보내지 않아야 합니다. 전용 프로필의 복원 초안이 남아 있으면 본문을 저장 원문으로 돌린 뒤 해당 입력 조건만 이어갑니다. 자격 정보는 캡처 결과에 포함하지 않습니다.
7. 동일 입력의 기존 성공을 재사용할 때 reuse-audit.json의 원본 근거 SHA와 지도 관련 소스 SHA를 확인합니다. 완료 후 소유 stop marker와 PID/명령 확인으로 소유 Native/Admin/터널/기준 Java/브라우저만 종료합니다. 데이터 복사본·캐시·근거는 보존합니다.

설치 패키지 생성, 설치·업그레이드·롤백 시험, 운영 배포, 독립 QA는 이 절차에 포함하지 않습니다. 모든 WMS 옵션·모든 폰트·플랫폼의 범례 동등성을 이 샘플 계약으로 일반화하지 않습니다.
