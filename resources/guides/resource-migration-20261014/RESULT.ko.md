# TASTEGEO 자료 경로 정리 — 2026-10-14

제품 전용 자료의 기준 위치는 `D:\works\projects\GXSOFT\TASTEDEV\sources\v1.0\tastedev-geo\resources`이다. 이동 전후 파일 SHA-256, 크기, 디렉터리와 링크 대상을 `migration.json` 및 개별 manifest에 기록한다. 목적지가 있으면 덮어쓰지 않는다. 실행 중인 SSO 환경은 종료 후 이동한다.

대상: TASTEGEO 브랜드 원본과 생성 스크립트, 102 시험 서버 안내, 제품 사용자 안내 두 묶음의 geo 하위 자료, 로그인 화면 캡처, 제품 installer 이미지, 이전 Admin 검증 의존성, DEV-01 TASTEGEO 검증 작업들. 공유 부모 폴더와 다른 제품 파일은 그대로 둔다.

브랜드 생성기의 출력은 스크립트 옆 제품 branding 폴더를 사용한다. 공용 TASTEDEV family 원본 참조는 workspace resources에 유지한다. 기존 앱의 assets 및 Admin public 사본은 경로·바이트를 변경하지 않는다. 제품 상태 문서의 검증 링크는 새 위치로 갱신한다. 검증 당시 로그·체크포인트·fixture 스크립트의 경로 문자열과 해시는 역사적 원본으로 보존하고 manifest로 연결한다. 이전 환경 재실행 시 fixture 스크립트의 당시 절대 경로는 새 위치로 치환해야 한다.

삭제한 파일은 없다. 중복처럼 보이는 snapshot, DB fixture, ZIP, JDK, IdP, 설치 이미지와 체크포인트도 보존한다. 제품 verification/runtime와 임시 경로는 Git 제외 대상으로 두며 원본 branding과 guides는 제품 자료로 유지한다. 컴파일 포함 자산의 바이트가 달라지지 않아 경로 정리 때문에 앱을 다시 빌드하지 않는다. 커밋·푸시·배포·서명·운영 변경은 수행하지 않는다.

최종 결과: 제품 전용 폴더 8개와 종료한 IdP 임시 폴더를 이동했다. 검증 작업 묶음의 파일 86,739개는 이동 전후 SHA-256이 모두 같았다. `Move-Item`이 junction을 따라가며 원래 Admin 의존성 디렉터리를 옮긴 차이가 발견되어, 남아 있는 dependency 트리를 원래 비어 있는 `apps/admin/node_modules`로 같은 볼륨의 디렉터리 이름 변경으로 복구했다. 비어 있는 임시 container만 정리하고 기존 8개 junction을 원래 대상으로 복구·검증했다. 실제 dependency 파일은 삭제·재설치하지 않았다. `verification-differences.json`은 이 최초 link 실패 기록이고 `restored-links.json`, `final-verification.json`은 해소된 최종 결과다. 성공한 파일 hash 비교는 재사용하고 link 검사만 재개했다.

향후 이동 스크립트는 사전에 확인한 절대 경로로 `Directory.Move`를 사용해 junction을 보존한다. 브랜드 생성기 구문과 공용 wordmark 참조 존재, 안내 manifest의 각 chapter 경로, 문서의 제품 검증 링크와 줄 끝 공백을 검사한다. 실제 덮어쓰기 충돌과 미해결 항목은 없다. 이전 검증용 launcher의 절대 경로는 당시 원본으로 보존하며 재실행 전에 migration manifest에 맞춰 치환한다. 공용 UI 원본·도구·다른 제품 자료는 이동하지 않았다.

현재 SSO의 `start-idp.ps1`는 script-relative 작업 루트를 유지하고 Java TEMP/TMP도 제품 `resources/tmp/sso-idp-1014`로 갱신했다. 당시 launcher는 `start-idp-before-relocation.ps1`로 보존했다. 새 임시 경로에서 Java Selector·loopback probe PASS, launcher/migration PowerShell 구문 PASS다. workspace 공용 branding README의 TASTEGEO 링크만 새 제품 위치로 수정했으며 다른 제품 항목은 보존했다. 이러한 경로·문서 수정으로 Admin/Rust 테스트와 빌드를 반복하지 않았다.
