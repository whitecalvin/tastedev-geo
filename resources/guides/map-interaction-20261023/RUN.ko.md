# 격리 회귀 검사 재개

1. RESULT.ko.md와 checkpoint.json의 실패 사례를 먼저 읽습니다. input-manifest.json의 소스·실행 파일 SHA 및 sample-audit.json의 입력을 현재 상태와 대조합니다. 입력이 바뀐 성공 결과는 재사용하지 않습니다.
2. 개발 장비의 `/mnt/data/build/tastegeo-map-interaction-20261023`에 공개 GeoServer 2.27.1과 프로젝트 샘플 보존본을 준비합니다. 운영 런타임·자격 증명은 복사하지 않습니다. 임시 경로는 이 작업 폴더 아래로 고정합니다. setup-reference.py는 이 준비가 끝난 장비에서만 실행하며, 18943이 사용 중이면 중단합니다.
3. 프로젝트 루트에서 남은 작업 전용 `resources/verification/map-interaction-20261023/stop` 표식을 제거한 뒤 `node resources/guides/map-interaction-20261023/environment.mjs`를 별도 터미널에서 실행합니다. 기존 fixture·복사본·캐시를 지우지 않습니다. 이 스크립트는 전용 포트 18942/18943/3338이 비어 있어야 시작됩니다. Native 빌드와 재사용 Admin standalone 경로는 스크립트 및 입력 명세를 확인합니다.
4. 요청 변경 여부를 확인하고 `node resources/guides/map-interaction-20261023/matrix.mjs --refresh-native-map` 또는 `--refresh-native-info`로 영향받은 응답만 갱신합니다. 기준 설정을 바꾼 경우에는 해당 기준 응답도 갱신합니다. 요청 SHA가 다른 캐시는 자동으로 재사용되지 않습니다.
5. `python resources/guides/map-interaction-20261023/analyze.py --product-strict`로 판정합니다. 현재는 지도 실패 17개 때문에 종료 코드 1이 정상적인 기록입니다. 보고서 생성과 제품 동등성 합격을 분리합니다. `--strict`는 환경 대조와 예외 원문까지 포함하므로 별도 범위입니다.
6. 실제 Admin은 전용 agent-browser 세션으로 `http://localhost:3338`을 열고 CDP 주소를 얻어 browser.mjs의 첫 인수로 전달합니다. `--layer=ne:boundary_lines --output-prefix=browser-boundary`, `--layer=nurc:Arc_Sample --output-prefix=browser-arc`로 사례를 분리합니다. analyze-browser.py는 실제 요청·조작 성공·영상 차이·조회 차이를 각각 기록합니다. 비밀번호는 fixture에서 읽으며 출력하지 않습니다.
7. 완료 후 작업 전용 stop 표식을 만들고, 확인된 소유 PID의 GeoServer 및 전용 브라우저만 종료합니다. source/sample-audit·실행 파일·원문·로그·실패 후보를 보존합니다. 패키지 생성·설치 시험·운영 배포는 범위에 없습니다.

원문 폴더를 복구해야 하면 responses.json.gz와 browser-*-results.json.gz를 같은 이름의 JSON으로 프로젝트 내부 resources/verification/map-interaction-20261023에 풉니다. verification-logs.zip 및 browser-screenshots.zip은 원래 프로젝트 상대 경로를 포함합니다. 압축본에 fixture 자격 증명이나 운영 설정은 들어 있지 않습니다.

기존 성공 234개만 보존됐는지는 `python resources/guides/map-interaction-20261023/analyze.py --preservation-strict`로 별도 확인합니다. 이 검사는 남은 17개 차이에 대한 전체 합격을 뜻하지 않습니다. `preserved-green-cases.json`의 요청 SHA를 임의로 갱신해 실패를 지우지 않습니다. 특정 레이어만 변경했다면 `--refresh-native-name=레이어명`을 반복해 해당 레이어·그룹의 실제 요청만 갱신할 수 있습니다.

공개 Java 진단은 실제 2.27.1 JAR classpath와 Java 21을 사용합니다. CoverageProbe/ReaderProbe는 개발 102의 작업 루트에 컴파일해 두었으며 `raster-probe.py 5-zoom-in 6-zoom-in 6-pan-wide 7-zoom-in`으로 읽기 범위·Warp를 관찰합니다. 실행에 앞서 해당 소스를 명시적으로 `javac -proc:none -cp <격리 runtime>/webapps/geoserver/WEB-INF/lib/* -d <작업 루트>`로 컴파일하고 TMPDIR·java.io.tmpdir를 작업 폴더 아래로 고정합니다. LabelProbe/QueryRenderProbe는 소스의 package 경로에 맞게 같은 루트 아래 컴파일합니다. 진단은 제품 검증·운영 배포나 소스/바이너리 동일성 인증을 대신하지 않습니다.
