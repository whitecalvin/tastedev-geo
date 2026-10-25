# 격리 검증 재현

브라우저 스크립트는 소유 Chromium의 CDP와 raw/state/fixture.json을 읽습니다. fixture는 랜덤 로컬 테스트 비밀번호·세션 비밀이며 정본에 포함하지 않습니다. 운영 설정을 대신 사용하지 마세요. 기존 runtime.mjs를 격리 데이터/포트로만 실행하고 브라우저를 로그인시킨 뒤 browser.mjs를 실행합니다. 두 연결의 실제 HTTP 응답을 Playwright route.fetch로 확보한 후 지연합니다. 응답 내용을 모의 생성하지 않습니다. 만료는 같은 격리 세션 키로 유효한 만료 암호문을 만들어 서버의 만료 검사를 확인합니다.

Admin 변경 검증: npm run test, npm run lint, TASTEGEO_DIST_DIR=.runtime/tab-connections-20261026 npx next build. Node 테스트에 별도 Debug/Release 모드는 없으므로 단위 테스트와 최적화된 Next production 빌드를 구분합니다. 기존 통과 입력이 같으면 재실행하지 않고 checkpoint/hash를 확인합니다. 소유 standalone을 먼저 종료해야 Windows 빌드 EBUSY를 피할 수 있습니다. 패키징·설치·배포 절차는 포함하지 않습니다.
