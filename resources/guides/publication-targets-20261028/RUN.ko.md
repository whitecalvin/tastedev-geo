# 검증 재개 안내

판정은 `checkpoint.json`, 소스·전체 번들 입력은 `input-manifest.json`, 공유 파일의 해시는 `artifacts.json`을 기준으로 확인합니다. `http.json.gz`와 `browser.json.gz`에 통과 사례와 작업 ID가 있습니다. 발행 원래 키·단계 스냅샷은 인증 비밀을 제외한 `publication-records.json`에 보존했습니다.

- 원시 작업 경로: 제품 `resources/verification/publication-targets-20261028`. 실행 시 cwd는 제품 루트입니다.
- Node24와 기존 `apps/admin/node_modules`, 기존 Native 실행 파일, 기존 PostgreSQL/PostGIS 도구를 사용합니다. 새 의존성·패키지를 설치하지 않았습니다.
- `postgis.mjs` 최초 생성은 이미 존재하는 클러스터를 거부합니다. 재개 시 initdb를 재실행하지 말고 실제 데이터 경로·포트·권한·기존 테이블을 확인한 후 기존 클러스터를 사용합니다. fixture 생성 오류는 이미 생성된 객체를 보존하고 실패한 권한 단계부터 복구했습니다.
- `runtime.mjs`는 포트3358/19012/19014/19016의 사용 여부를 확인한 뒤 소유 자식만 실행합니다. `arm.json`, `held.json`, `release.json`은 실제 Native 요청의 전달 전 또는 실제 응답 후에 ACK를 보류/유실시킵니다. JSON/PNG 결과를 가짜로 만들지 않습니다. 임의 운영 호스트로 대상 주소를 바꾸지 않습니다.
- `http.mjs`는 기록된 통과 사례를 건너뛰고 실패 단계부터 계속합니다. 환경·입력이 바뀌었다면 새 기록에서 실행하며 이전 후보 결과와 합쳐 합격시키지 않습니다.
- 브라우저는 agent-browser0.39.1의 독립 세션2개를 사용했습니다. 모든 세션 조작과 CDP 주소 조회에서 같은 `--idle-timeout 0` 옵션을 유지합니다. 주소와 fixture 비밀은 공개 근거에 포함하지 않았습니다.
- `browser-phase1.mjs` → 실제 A세션 close/open → 새 CDP주소 → `browser-phase2.mjs` → `browser-final-loss.mjs` → 최종 후보의 `browser-key-preservation.mjs` 순서입니다. 재시작 후 로컬 포인터 확인 전에 세션 저장소를 주입하지 않습니다.
- `stop` 파일로 소유 런타임을 종료합니다. PostGIS는 `postgis.mjs stop`이 실제 데이터 디렉터리 소유권을 확인한 뒤 전용 클러스터만 종료합니다. 자료·카탈로그·DB·실행 파일·캐시는 삭제하지 않습니다.

Admin 검사는 `apps/admin`에서 `npm test`, `npm run lint`, 격리 `TASTEGEO_DIST_DIR=.runtime/connection-versions-20261026`의 `npx next build`로 수행했습니다. 최종 단위339·린트·production/TypeScript가 통과했습니다. 생성된 tsconfig include는 HEAD 설정과 의미 비교 후 원래 바이트로 복원했습니다. 설치 패키지 생성·설치 시험·운영 배포는 실행하지 않습니다.
