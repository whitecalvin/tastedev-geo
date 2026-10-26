# 재개·재현 안내

판정 기준은 `checkpoint.json`, 소스·전체 번들 기준은 `input-manifest.json`입니다. `artifacts.json`은 공유 근거의 파일 해시입니다. 현재 HEAD와 소스 해시를 먼저 대조하고 변경되지 않은 통과 게이트를 재사용합니다.

- 원시 환경: 제품 `resources/verification/connection-versions-20261026`. `state/fixture.json`은 해당 격리 계정 전용이며 공개·운영 설정에 복사하지 않습니다.
- 실행 스크립트 `runtime.mjs`는 기존 격리 데이터와 기존 실행 파일을 사용합니다. 로컬 지정 포트의 사용 여부를 검사하고 실행합니다. 새 환경을 자동으로 운영 설정에서 가져오지 않습니다.
- 원격 참조는 개발 장비의 `/mnt/data/build/tastegeo-connection-versions-20261026`에 보존되어 있고 현재 종료 상태입니다. 재시작 전 입력 해시·프로세스 소유권·포트를 확인합니다. 임시 경로는 이 디렉터리 아래로 지정합니다.
- 브라우저 스크립트는 독립된 두 검증 세션의 CDP 파일이 필요합니다. 해당 주소와 실제 fixture는 공유 근거에 포함하지 않았습니다. 0.39.1 도구를 사용하고 세션 생성과 주소 조회 시 같은 `--idle-timeout 0` 옵션을 유지해야 합니다.
- `browser.mjs --resume`, `browser-extras.mjs --resume`, `browser-permissions.mjs --resume`는 `browser.json`의 통과 사례를 보존하고 실패한 사례부터 계속합니다. 환경이 달라졌다면 기존 결과에 합치지 말고 새로운 실행 기록을 만듭니다.
- `body-reverify.mjs`는 실제 지도 바이트를 일부만 전달한 뒤 연결을 바꾸어 EOF 격리를 확인합니다. 시험용 중계기는 요청의 조건부 저장 헤더와 응답 ETag를 보존합니다.
- 패키지·설치·운영 배포는 실행하지 않습니다. 시험 종료는 `stop` 파일과 소유 브라우저 close, 원격 PID의 명령행 소유권 검사 후 종료로 수행합니다. 폴더·데이터·실행 파일·캐시를 삭제하지 않습니다.

단위 검사는 `apps/admin`에서 `npm test`, 린트는 `npm run lint`입니다. 이 변경에는 Native 재컴파일이 필요하지 않습니다. 프로덕션 검증은 `TASTEGEO_DIST_DIR=.runtime/connection-versions-20261026`에서 Next build로 수행했으며 설치 패키지는 만들지 않았습니다. 생성된 tsconfig include만 의미 비교 후 원래 바이트로 복원했습니다.
