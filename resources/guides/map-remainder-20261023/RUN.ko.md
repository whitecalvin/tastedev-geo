# 남은 지도 차이 회귀 검사 재현

1. `RESULT.ko.md`, `checkpoint.json`, `input-manifest.json`을 먼저 읽습니다. 원본 샘플, 이전 성공 234건의 요청 SHA, 도구·소스·실행 파일의 유효성을 확인합니다. 소스가 달라진 성공 로그를 그대로 합격 처리하지 않습니다.
2. 기존 `resources/guides/map-interaction-20261023/setup-reference.py`로 준비한 개발 102의 공개 GeoServer 2.27.1·Java 21·샘플 보존본을 재사용합니다. `reference-jar-audit.json`과 `sample-audit.json`에 대조한 입력만 유효합니다. 다른 서비스가 사용 중인 포트를 재사용하거나 운영 서비스를 종료하지 않습니다. 원격 임시 경로와 TMPDIR는 `/mnt/data/build` 아래입니다.
3. Server만 실행할 때 `runtime.mjs --native-only`를 사용합니다. 이 스크립트는 이전 검증의 격리 `resources/verification/map-interaction-20261023/native-data`와 `state-final/fixture.json`을 요구합니다. fixture를 잃었다면 기존 guide의 environment 준비 절차에서 새 격리 자격 증명과 샘플 복사본을 먼저 만듭니다. 원래 environment.mjs는 Admin도 실행하므로 Server 전용 재검증에 이를 불필요하게 실행하지 않습니다. fixture의 비밀 값은 출력·압축·문서화하지 않습니다.
4. Native 루프백 18942와 개발 102 GeoServer 루프백 18943을 사용합니다. 18943은 자신의 SSH 터널로만 연결합니다. 준비를 확인한 뒤 `node resources/guides/map-remainder-20261023/matrix.mjs --refresh-native`를 실행합니다. 참조 응답은 동일 요청 SHA·288 JAR SHA·샘플 SHA가 확인된 캐시를 재사용합니다. 기준 입력이 바뀌면 캐시를 합격 근거로 재사용하지 않습니다.
5. `python resources/guides/map-remainder-20261023/analyze.py --product-strict --preservation-strict`로 제품 동등성과 기존 234건 보존을 각각 확인합니다. 판정은 보이는 원본 RGB와 알파의 정확한 비교입니다. 두 이미지 모두 알파 0인 픽셀의 숨은 RGB는 별도 `fullRGBAPixels`로 보존합니다. GetFeatureInfo는 요청 시각과 좌표 허용 오차를 명시한 semantic.py 계약으로 비교합니다. 투영 예외 8건과 환경 대조 33건을 정상 조회·제품 합격 수에 섞지 않습니다.
6. 변경 범위의 Debug/Release·Clippy·빌드 게이트를 입력 SHA와 연결합니다. Rust 1.99.1, 기존 `target/release-gate` 캐시를 사용합니다. Style의 입력 불변 성공 결과와 기존 Admin 관찰을 재사용하더라도 이번 실제 실행과 분리해 기록합니다. 새 fixture는 현재 실제 GeoServer 마스크이며 과거 잘못 닫힌 별 fixture는 덮어쓰지 않습니다.
7. 완료 후 작업 전용 `resources/verification/map-remainder-20261023/stop` 파일을 만들어 자신이 실행한 Native 자식만 종료합니다. 소유 GeoServer PID의 명령줄에서 전용 reference-data와 start.jar를 확인한 뒤 종료하며, 터널도 확인한 소유 PID만 종료합니다. 패키지·설치 시험·운영 배포를 실행하지 않습니다.

원문 복구 시 `responses.json.gz`를 프로젝트 내부 `resources/verification/map-remainder-20261023/responses.json`에 풉니다. analyzer/semantic/preserved-green-cases 파일은 가이드 폴더에서 실행할 수 있습니다. matrix는 `plan.json`의 요청 SHA와 기존 per-case 응답을 확인하며 없는 원문은 다시 요청합니다. `verification-logs.zip`은 성공·실패·재개 로그를 함께 보존합니다. 원본 diagnostic 파일과 폐기한 후보는 ignored raw 폴더에 그대로 남겨 두었습니다.

Java 진단 컴파일·실행은 명시적인 `/usr/lib/jvm/java-21-openjdk-amd64/bin/javac` 및 java를 사용합니다. 시스템 javac 25로 내부 ASM을 찾지 못한 진단 실패는 실제 GeoServer나 제품의 실패로 집계하지 않습니다. 진단 에이전트는 전용 JVM에만 부착했고 원본 배포 JAR는 변경하지 않았습니다. 실제 JAR 바이트코드·마스크를 기준으로 판단하며 공개 GeoTools 소스 태그와 바이너리의 동일성은 주장하지 않습니다.
