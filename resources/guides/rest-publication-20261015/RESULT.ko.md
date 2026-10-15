# REST 레이어 발행 — 개발 검증 결과

2026-10-15, 시작 `bf3714b` / 0.2.7, 현재 미커밋 소스 해시 기준 **DEV_VERIFIED_REST_PUBLICATION**. 설치/운영/배포 합격 또는 제품 전체 완료를 의미하지 않습니다.

## 구현·수정

- Admin 도움말 → REST API 문서에 새 워크스페이스, PostGIS 저장소, 피처 타입/레이어, SLD 스타일, 조건부 스타일 적용, WFS/PNG 확인의 6단계를 추가했습니다. 단계별 요청/본문·상태·명시적 변경 확인·현재 기록 조회와 재개를 제공합니다.
- 계정/issuer/선택 연결에 묶인 진행 기록을 Admin 상태 경로에 저장합니다. 의도 기록 → 쓰기 성공 기록 → 상세 조회 완료 순서이며, 파일 배타 잠금과 기록 버전으로 두 브라우저/worker 동시 실행을 거부합니다. 같은 계정 재로그인 후 기록을 선택해 이어갑니다. 다른 계정/연결 기록은 404, 오래된 계정/연결은 409, 조회 전용 쓰기는 403, 만료는 401입니다.
- Native 레이어 GET의 ETag와 PUT의 If-Match 검사/갱신을 동일한 카탈로그 변경 잠금 안에서 처리합니다. 두 조건부 갱신에서 하나는 200, 다른 하나는 412이며 기존 변경이 유지됩니다. Admin에서는 내용 확인·명시적 기준 갱신 후 다시 적용합니다. 헤더 없는 기존 PUT 동작은 유지합니다.
- **확인된 숨겨진 저장소 변경 결함 수정**: 연결 설정이 완전히 가려진 JSON 본문은 스키마 변경 전후 동일했습니다. 본문 해시만 비교한 최초 실행은 변경을 놓쳤습니다. Native 저장소의 실제 설정에서 계산한 불투명 ETag를 발행 기록에 저장하고 이후 단계 전에 비교하도록 수정했습니다. 수정 후 본문이 동일하고 ETag만 달라지는 실제 변경에서 409 및 피처 타입 미생성을 확인했습니다. 비밀 값/연결 문자열은 응답/기록에 저장하지 않습니다.
- **지도 확인 실패 상태 수정**: WFS 성공 후 지도 실패가 `applied`로 남던 부분을 `failed`·상태·메시지로 저장합니다. 관련 회귀에서 실패 후 확인 단계만 재실행하고 카탈로그 쓰기는 반복하지 않음을 확인했습니다.
- 알림 컴포넌트 필수 tone과 환경 인자 타입 오류를 수정했습니다. Next의 한국어 code-frame 출력 자체가 패닉해 별도 타입 진단으로 원래 오류를 찾아 수정했고 최종 타입/빌드를 통과했습니다. Next가 추가한 격리 빌드 include/서식만 복원했으며 compilerOptions/exclude는 동일합니다.

## 실제 격리 검증

새 loopback PostgreSQL **18.0 / PostGIS 3.6**, 5565 전용 클러스터, 소유한 카탈로그/상태/합성 계정, Native 6865와 production Admin 3265를 사용했습니다. 최종 Native와 Admin은 **0.2.7 새 개발 산출물**이며 0.2.4 실행 파일을 재사용한 검증이 아닙니다.

[13개 실제 브라우저 시나리오](browser-results.json)가 모두 통과했습니다. 각 사례에 실제 Native/Admin 바이트 해시를 기록했습니다. 초기 10개 성공을 보존하고 마지막 3개는 최종 산출물에서 실제 UI 6단계/지도, 숨겨진 저장소 수정 차단, 계정 전환 후 기록 숨김을 확인했습니다. 레이어·인증·UI 입력이 그대로인 경계는 재사용하고 추가 저장소 경계를 재검증했습니다.

- 조회 전용 UI/직접 쓰기 거부, 타 계정/연결 격리, 확인/이름/8KiB 요청 제한.
- 두 독립 Chromium 프로세스의 같은 기록 경쟁: 200/409, 한 단계만 증가.
- Native 레이어 동시 조건부 수정: 200/412, 외부 변경을 보존한 Admin 409와 명시적 해결.
- 실제 PostGIS 원본 1피처 조회, SLD 적용 및 PNG 지도(실제 점 확인).
- 기존 동명 리소스 비채택, 중간 스타일 충돌 후 앞선 단계 보존/명시적 fixture 수리/재개.
- 누락 DB 테이블은 카탈로그 등록과 실제 조회가 다름을 확인: WFS 실패 시 완료로 승격하지 않음. 소유 DB에 테이블을 만든 뒤 동일 레이어 설정 PUT으로 관계 발견을 갱신하고 확인 단계만 재개.
- 실제 300초 이상 경과한 원본 로그인 쿠키의 서버 쓰기 거부 401, 같은 계정 재로그인 후 기록/버전 유지와 UI 다음 단계 실행.
- 완료된 저장소의 실제 schema 수정 전후 동일한 redacted 본문 + 다른 ETag, 409 및 다음 리소스 미생성.
- 실제 쿠키 계정 전환: 오래된 페이지 409, 다른 계정으로 이전 기록 조회 404, focus 확인 후 이전 화면/기록 숨김.
- 어두움/밝음과 390px 폭(문서 scrollWidth=390), 원본 `qa_publish.points`의 id/name/geometry 및 1행 보존.

## 개발 게이트·재사용

- Admin 최종 **244개 고유 사례**: 최초 전체 root 240 PASS + server 2 PASS 이후 두 회귀가 추가됐습니다. 최종 대상 publication 8 + 기존 REST 도움말 5 = 13 PASS, 그대로인 229개와 server 2개는 재사용합니다. 전체 ESLint 및 변경 모듈 ESLint 모두 PASS, 최종 운영 webpack/TypeScript 빌드 PASS.
- Native Debug/Release 각각 **250 PASS, 8 ignored** 범위입니다. Debug 최초 lib 230 PASS/3 socket 권한 실패/8 ignored에서 권한 실패 3개만 재개했고 미실행 bins 17개를 실행했습니다. Release lib 233 + bins 17 PASS, 8 ignored. 이후 datastore GET ETag 변경에 영향받는 JSON/XML 2개를 Debug/Release에서 다시 통과했고 그대로인 248개는 재사용합니다. 최종 전체 해당 컴포넌트 Clippy, fmt, Native Release 빌드 PASS. 무관한 workspace 전체 재검증은 실행하지 않았습니다.
- Node에는 별도 의미 있는 Debug/Release unit 설정이 없습니다. 하나의 native unit gate와 실제 최적화 산출물 브라우저 검증을 구분했습니다.
- 첫 빌드 EPERM, 원래 타입 오류/한국어 출력 패닉, 테스트 socket 권한 실패, 빈 PGSERVICE 검증 도구 오류, 수정 전 저장소 변경 누락 등 원본 실패 근거를 보존했습니다. 실패/무효화 게이트에서만 재개했습니다. 성공 빌드와 fixture를 삭제하지 않았습니다.
- [checkpoint](checkpoint.json), [source hashes](source-inputs.json), [artifact hashes](artifact-manifest.json), [정확한 원본 로그](gate-records.json), [무결성 재확인](record-verification.json)에 실행 범위/해시/재사용 내역이 있습니다. 쿠키가 든 scenario-state는 격리 runtime 안에만 있고 이 요약에 포함하지 않습니다.
- `original-rows-after.log` 문서용 사본은 줄 끝 공백과 마지막 빈 줄만 정리했습니다. 정확한 원본 바이트와 SHA-256은 runtime 및 `gate-records.json`에 그대로 보존했습니다.

## 보존·범위

[종료 근거](shutdown.json): PID/포트/실행 파일/Admin entry/DB data directory를 확인해 격리 Server/Admin/PostGIS만 종료했습니다. 3265/6865/5565 닫힘, DB/catalog/기록/실패 fixture/원래·최종 산출물 보존. 운영 데이터/IdP/서비스·기존 변경은 사용하거나 삭제하지 않았습니다. 스타일 충돌 수리에서는 검증 도구가 명시적으로 만든 미참조 테스트 스타일 한 개만 삭제했습니다.

실제 backend/render 검증은 EPSG:4326 점 테이블입니다. 선/면 SLD 구조, 다른 CRS/DB/대규모 데이터, process-crash/power-loss, 전체 접근성, multi-node 및 직접 SQL/파일/환경 변경은 별도 범위입니다. 저장소/완료 리소스 검사는 단계 전 비교이며 여러 REST 요청 전체가 하나의 원자적 트랜잭션이라고 주장하지 않습니다. 응답 불명확한 생성과 중단된 lease는 운영자 확인이 필요하고 자동 채택/삭제/잠금 탈취를 하지 않습니다.

설치 패키지 생성·설치 시험은 사용자 담당으로 유지했습니다. 버전·태그·설치·서명·출시·배포·커밋·푸시는 실행하지 않았습니다. [사용 안내](../../../apps/admin/docs/REST_PUBLICATION.ko.md), 재현/재개 도구 `environment.mjs`, `gates.mjs`, `browser.mjs`, 소유권 검사 종료 도구 `stop-app.ps1`, `stop.ps1`를 이 폴더에 보존합니다. 이미 존재하는 runtime 초기화/실행 명령은 보호 검사로 중단하므로 기존 fixture에 처음부터 재실행하지 않습니다.
