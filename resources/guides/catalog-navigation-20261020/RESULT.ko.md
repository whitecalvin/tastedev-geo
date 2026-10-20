# 반복 로딩·연결 관리 탭 수정

기준: main72b0a39 / Admin0.2.14 + 기존 연결 전환 작업의 미커밋 소스를 보존했습니다. 이 결과는 설치본/운영 서비스에 배포한 결과가 아닙니다.

## 원인과 수정

- **반복 로딩:** useTabState가 아직 저장되지 않은 객체/배열 초기값을 매 렌더마다 그대로 반환했습니다. ResourceManager의 기본 scope={}가 새 객체가 되면서 load의 참조가 바뀌고 effect→fetch→render가 반복됐습니다. 기존 운영 빌드의 전용3320에서 1.2초483회 요청으로 재현했습니다. 별도 관찰에서도1081회를 기록했습니다.
- useState 지연 초기화로 공통 fallback과 setter를 안정화했습니다. 새 React DOM 회귀 검사는 객체·배열의 참조, setter, no-op 업데이트, 저장 값 복원을 직접 확인합니다. 같은 훅을 쓰는 다른 페이지에도 적용됩니다.
- ResourceManager load는 resource/workspace/store/scopeReady 값에만 의존합니다. effect 정리에서 AbortController로 이전 조회를 취소하고 요청 번호로 늦은 결과와 loading/error 덮어쓰기를 막습니다. 사용자가 누르는 새로고침·저장 후 조회는 유지합니다. 범위가 없는 목록의 불필요한 워크스페이스 조회를 없애고 범위 목록의 보조 조회도 취소 가능하게 했습니다.
- **연결 관리 탭 이동 실패:** 앱 전체 화면이 서버별 키로 저장됐고 오래된 삭제 ID의 탭도 서버 선택 API를 거쳐404로 막혔습니다. 연결 관리/비교/마이그레이션은 서버 ID가 없는 공통 탭으로 만들고 기존 탭의 활성·고정·dirty를 보존하며 중복을 합칩니다. 서버 요약과 카탈로그는 원래 연결 소유를 유지합니다. 공통 탭 클릭에는 서버 선택 요청을 보내지 않습니다.

## 검증

- 전체 Node/tsx root280 + server2 = **282 PASS**, 실패0. 신규 회귀3은 공통 fallback1과 앱 탭 소유·이전 중복 탭 마이그레이션2입니다. JS 검사에는 별도 Debug/Release 모드가 없어 가짜 이중 구성을 만들지 않았습니다.
- 전체 ESLint 오류0. 기존 불필요한 eslint-disable 주석 경고1을 제거하고 해당 파일 재검사에서 경고0. 이 후속 변경은 주석만이라 이미 통과한 운영 빌드·타입 검사를 재사용합니다.
- 격리 production build/Next TypeScript PASS. 이전 빌드의 소스 입력을 확인해 재현에만 재사용하고 기능 수정으로 새 빌드를 만들었습니다. 기존 NFT 광범위 추적 경고는 남으며 설치 품질 합격은 아닙니다.
- 공통 ResourceManager11종: workspaces/namespaces/datastores/feature-types/layers/styles/global-styles/layer-groups/global-layer-groups/coverage-stores/coverages. 모두 최초 조회1회 후 두 차례 관찰 동안 요청 수 불변, 로딩 문구 종료를 확인했습니다.
- 목록·탭18사례: 위11, 익명 인증, 이전 중복/삭제 ID 탭의 병합·선택 API 없는 이동, 빈 목록, 오류 후 자동 재시도 없음/명시적 재시도, 필터 왕복 보존, 동시 새로고침의 늦은 결과 배제, 밝게/어둡게·390px/런타임 오류 없음.
- 기존 연결 전환20사례도 새 운영 빌드에서 통과했습니다. A→B→A, 쿠키/선택 일치, 유실/복구 실패, 삭제, 만료/재로그인, 탭/뒤로가기/키보드, 늦은 목록/지연 화면 후속 실패 범위를 포함합니다. 두 그룹의 익명 인증1개를 제외해 총 고유37사례입니다.
- 첫 최종 브라우저 실행은 목록11종 통과 후 하네스가 실제 제목 「연결 관리」를 「서버 연결」로 기다려 실패했습니다. 새 빌드 없이 제목만 바로잡고 해당 구간부터 재개했습니다. 재현 단계의 저장 시점/UTF-8 하네스 실패도 원본 로그에 남겼습니다.

## 근거와 한계

checkpoint/source-inputs/artifact-manifest, gate별 JSON/로그, 재현 JSON, catalogue/selection 사례 목록, 양 테마·모바일 캡처를 이 폴더에 보관했습니다. 원본 실행 스크립트/실패 로그/격리 상태는 `../../verification/catalog-navigation-20261020`에 있습니다. 추적 스크립트는 원본 복사본이며 원래 verification 위치에서 실행해야 상대 경로가 맞습니다.

실제 Admin 인증·세션·선택 API·쿠키·파일 저장·Next 운영 UI를 사용했습니다. 카탈로그와 상태 응답만 브라우저 fixture입니다. tree upstream은 의도적으로 사용 불가한 전용 주소라 캡처의 트리 오류/오프라인은 fixture 한계이며 운영 연결 장애 진단이 아닙니다. 실제 Native/PostGIS의 조회·쓰기, 설치본·공개도메인·운영 배포는 검사하지 않았고 변경하지 않았습니다. 다중 브라우저 탭의 동시 선택 중재도 범위 밖입니다.

이전 검증 파일은 수정하지 않았습니다. 이전 입력 대비 직접 수정4개와 새 빌드 type 경로의 generated next-env.d.ts만 달라졌습니다. 로그 추적 복사본은 줄 끝 공백/CRLF를 정리하되 원본을 바이트 그대로 보존하고 rawSha256/rawSourceLog로 연결했습니다. 소유 서버·headless Chromium 종료와3320 listener 없음을 확인했습니다. 커밋·푸시하지 않았습니다.
