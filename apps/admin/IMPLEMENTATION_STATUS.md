# TasteGeo Admin Implementation Status

## Catalog/security common contracts — 2026-10-30

**DEV_VERIFIED_SCOPED_COMMON_CONTRACTS** · ASSESS-CAT-001·ASSESS-SEC-001 공통 경계를 검토하고 4개 실제 결함을 수정했습니다. 중복 dryRun 옵션을 통한 편집자의 실제 복원, 조회자의 비밀번호 해시 포함 백업 조회, 공유 upstream 관리자 인증을 이용한 편집자의 보안 API 실행을 차단했습니다. 저장된 관리자 자격 증명 파일이 손상·읽기 실패 상태이면 초기 비밀번호로 돌아가지 않고 인증을 거부하며 파일을 보존합니다.

Admin 고유349 검사(초기 로컬 lease 1실패는 새 격리 fixture에서 해당 검사만 재개), 변경 후 인증·정책9 재검사, 전체 lint 및 후속 변경 파일 lint, 격리 production/TypeScript, 실제 HTTP36, 로드맵15 PASS입니다. strict i18n의 기존 언어별188 누락은 미해결입니다. 공통 리뷰는 해시로 연결된 부분 검토이며 CAT/SEC 전체 동등성이나 A단계 완료가 아닙니다. 다음 공통 격차는 HIDE/MIXED 카탈로그 공개 모드와 스트림 입력 자원 제한, 이후 OWS 계약 검토입니다.

작업 중 다른 출시 세션의 main73c9f8b/0.2.29 메타데이터 변경을 보존했습니다. 이번 Admin production은 현재 소스로 검증했습니다. Native는 해시가 일치하는 기존0.2.28 실행 파일을 제한된 프로토콜 fixture로 재사용했습니다. Native155 입력 동일·Cargo2 파일은 버전 문자열만 변경됨을 확인했으며 현재0.2.29 Native 실행 인수로 계산하지 않습니다. 샘플242와 이전 근거를 보존했습니다. 운영 데이터·운영 서버는 변경하지 않았으며 실제 브라우저·PostGIS·새 GeoServer 차등·패키지·설치·운영 배포·커푸는 수행하지 않았습니다.

[근거·제한](../../resources/guides/catalog-security-20261030/RESULT.ko.md) · [공통 계약](../../resources/guides/catalog-security-20261030/contract-review.json) · [재개 지점](../../resources/guides/catalog-security-20261030/checkpoint.json). 아래 내용은 당시 후보의 역사적 기록입니다.


## Current publication persistence boundary recovery — 2026-10-29

**DEV_VERIFIED_PUBLICATION_PERSISTENCE_BOUNDARIES** · 0.2.28 · main `168f652` + 미커밋 Native/Admin 수정. 기존 실행 파일에서 읽기 불가 처리 결과가404가 되는 결함을 실제 재현했습니다. 검증된 현재 주 파일만 결과 부재를 증명하도록 수정하고, 백업만 존재/읽기 실패/실행 상태보다 새 주 파일은503으로 조회·재실행을 차단합니다. 교체 후 실패는 실행 리비전을 유지하며 동기화 신호를 보내고 재시작/기존 동기화 후 원래 키로 결과를 확인합니다. Admin에 복구 상태·후속 조치와 확인 불가/충돌의 실행 차단을 추가했습니다.

실제 전용 Server·Admin·최소 권한 PostGIS에서 저장 경계36 PASS(장애34·기준전체발행1·기본제품제어무시1), 두 브라우저4 PASS/pageerror0입니다. 쓰기/파일동기화/교체/디렉터리동기화 전후, 쓰기5단계, 백업 교체, 프로세스 중단18·실패반환16에서 카탈로그/결과는 이전 또는 새 상태의 쌍이었으며 원래 키로 WFS1피처/PNG까지 복구했습니다. 확인 불가 상태의 재실행 거부·타 계정404/이전계정409·주파일복구 후 원래 키 재개·재시작 후 반영확인과 추가 POST 없음도 확인했습니다.

Server 패키지 전체 Debug269/Release269 PASS·각8 ignored, 기본/비기본 검증 기능 all-targets 엄격 Clippy·Release build·변경 Rust 포맷 PASS. Admin342(340+2)·전체 ESLint·production/TypeScript PASS. 기존 NODE_ENV fixture 누락은 최소 수정 후 단독 typecheck·관련7·파일 lint만 갱신했습니다(중복 합산/재빌드 없음). 기존 외부 freetype/NFT 경고는 로그에 보존했습니다. 이전 근거144·샘플242·변경 없는 이전 Rust120 해시 보존. Native 기존소스2파일 수정/새2파일이며 실행 파일과 심볼은 artifacts/build의 product/fault로 분리했습니다.

Windows 프로세스 중단·저장 API 실패 검증이며 Windows 디렉터리 동기화 함수의 전후는 논리 경계입니다. 전원 손실/OS충돌·Linux/macOS fsync·다중 장비 장애·독립 QA·패키지·설치·운영 배포·커밋/푸시는 수행하지 않았습니다. 기본 제품에는 검증 제어 모듈이 컴파일되지 않습니다. 실제 DB경로/원본1행/SELECT전용역할을 확인하고 소유 브라우저·프로세스·전용DB만 종료했으며 데이터·복구 키·캐시를 보존했습니다.

[결과·범위](../../resources/guides/publication-persistence-20261029/RESULT.ko.md), [입력·게이트](../../resources/guides/publication-persistence-20261029/input-manifest.json), [타입 수정·출시 후보 인계](../../resources/guides/publication-persistence-20261029/RELEASE_HANDOFF.ko.md). 아래는 당시 소스와 범위의 역사적 기록입니다.

## Current full PostGIS publication target recovery — 2026-10-28

**DEV_VERIFIED_FULL_PUBLICATION_TARGET_RECOVERY** · 소스0.2.28 · main `5e0a7ad` + 미커밋 Admin 변경. 발행 작업 결과 조회의404가502로 바뀌어 같은 키 재시도를 막던 결함을 수정했습니다. 본인 서버 기록 목록에서 이전 대상도 조회 전용으로 찾고, 새 브라우저에서 서버의 실제 입력·원래 작업 키·기록 대상 버전을 복원합니다. 서버에 도달하지 않은 로컬 create 의도도 다른 기록 선택 전 이력으로 보관합니다.

실제 격리 Server A/B·Admin·최소 권한 PostGIS에서 전체6단계/WFS1피처/PNG 완료, 단계별 연결 변경6건·쓰기5단계 응답 유실·미도달404 같은 키 재시도·동시 재개/연결 변경409·Admin 중단 잠금 복구·Native 재시작을 포함한 HTTP16 PASS입니다. 두 실제 Chromium 브라우저8사례 PASS/pageerror0이며 브라우저를 실제 종료한 빈 포인터 상태에서 본인 서버 기록 선택→발행 완료,200/409 동시 재개, 이전 대상 읽기 전용, 계정/연결404·조회 전용 쓰기403, 최종 확인ACK 유실 복구, 서버 미도달 로컬 키 보관을 확인했습니다.

최종 Admin 단위339(337+2)·ESLint 경고0·production/TypeScript PASS. Node 별도 Debug/Release 시험 구성은 없으며 optimized 빌드는 별도 검증했습니다. 처음 후보 HTTP16/브라우저7은 최종 UI 키 보관 분기와 독립한 통과 근거로 보존하고 추가 브라우저1건을 최종 후보에서 실행했습니다. 사례별 빌드 ID·최종 전체 번들 해시를 기록했습니다. Native Rust122·과거 근거123파일 해시 동일, 원본 샘플242파일 변경 없음. 전용 PostGIS 원본1행 보존과 SELECT 전용 역할을 확인했습니다.

기존 Native 실행 파일을 재사용했으며 소스0.2.28 Native 재빌드를 주장하지 않습니다. Native 처리 결과 기록 후 중단/재시작을 검증했으며 Native 파일 커밋 도중 종료·다중 장비·외부DB대상교체·IdP·패키지·설치·운영 배포·독립 QA는 수행하지 않았습니다. 서버에 기록되지 않은 입력의 브라우저 데이터 자체 유실은 서버 복구 대상이 아닙니다. 소유 격리 브라우저/프로세스/DB만 종료하고 데이터·키·캐시를 보존했습니다.

[결과·제한](../../resources/guides/publication-targets-20261028/RESULT.ko.md), [입력·게이트](../../resources/guides/publication-targets-20261028/input-manifest.json). 아래 기록은 당시 소스·버전·검증 범위로 보존합니다.

## Current connection target versions and recovery protection — 2026-10-26

**DEV_VERIFIED_CONNECTION_TARGET_VERSIONS** · 0.2.27 · main `1d93db9` + 미커밋 Admin 수정. 작업 중 다른 출시 세션의 소스·버전 변경을 보존했습니다. 연결 설정 CAS와 실행 대상 세대를 분리하고 탭·요청·초안에 대상 버전을 고정합니다. 대상 변경 시 이전 요청/저장/발행을 거부하고 초안 보존·공개 연결 재확인·현재 데이터 비교/명시적 기준 갱신 후 진행합니다. 기존 기본 연결·계정/연결 키·발행 멱등성 기록을 보존하며 이전 발행 완료 단계는 조회 전용 이력으로 남깁니다.

실제 격리 Server A/B·Admin·GeoServer와 두 Chromium 브라우저 17사례 PASS/pageerror0, 실제 지연 PNG3,891바이트의 EOF 이후 이전 응답409 차단 PASS입니다. 동시 연결 수정409·저장 ACK 대기 중 변경409, 복원 후 동시 수정412·삭제 거부, SLD 재기준, 재로그인·Admin/Native 재시작, A→B→A, 다른 계정 기록404·쓰기403, 조회 전용 단추 비활성화를 확인했습니다. 초기 조회가 복원 입력을 덮어쓰던 결함과 이전 발행 기록/새 준비가 막히던 결함도 수정했습니다.

Admin 단위336(334+2), ESLint, production/TypeScript PASS입니다. Node의 별도 Debug/Release 검사 구성은 없으며 optimized 빌드를 따로 실행했습니다. 사례별 빌드 ID와 재사용 범위·최종 전체 번들 해시를 기록했습니다. Native122 Rust·기존 탭 근거18/래스터 근거81 해시 동일, 원본 샘플242파일 HEAD 대비 변경 없음, GeoServer 복사본399파일 동일입니다. 기존217·251·스타일48·범례29는 당시 조건의 근거로 보존합니다.

발행 새 검증은 기록/키와 워크스페이스 생성 단계까지입니다. PostGIS 전체 발행·IdP·Native 재빌드·패키지·설치·운영 배포·독립 QA는 수행하지 않았습니다. 브라우저 세션 소실 후 이전 포인터 fixture 재구성은 브라우저 종료 후 자동 복원 근거가 아닙니다. 소유 격리 프로세스와 브라우저만 종료하고 데이터/캐시/기존 변경을 보존했습니다.

[결과·제한](../../resources/guides/connection-versions-20261026/RESULT.ko.md), [입력·게이트](../../resources/guides/connection-versions-20261026/input-manifest.json). 아래 기록은 당시 소스와 범위로 보존합니다.

## Current tab-bound connections and map restoration — 2026-10-26

**DEV_VERIFIED_TAB_CONNECTION_ISOLATION** · 0.2.26 · main `ffba948` + 미커밋 Admin 변경. 탭의 연결 ID를 URL·서버 렌더링·API 요청에 고정하고, 탭/트리 화면 이동에서는 기본 연결 쿠키 쓰기와 전역 전환 대기를 제거했습니다. 기존 기본 연결 명시 선택은 별도로 유지합니다. 지도 중심·배율·레이어·스타일·투명도·GetFeatureInfo는 계정·연결별로 복원합니다.

실제 격리 Native·GeoServer와 Chromium 브라우저 16개 시나리오 PASS/pageerror0입니다. 두 지도 탭의 실제 클릭, BBOX·캔버스 해시·조회 복원, 기본 연결 불변·전체 전환 문구 없음, 실제 지도/조회 응답 지연 후 혼입 방지, SSR 링크·새로고침·밝음/어둠, 조회 전용 쓰기403·이전 계정 요청409·계정별 복원, 유효한 암호문을 가진 만료 세션401·재로그인, 삭제/알 수 없는 연결409를 확인했습니다. 조회 API의 이전 계정 검사 누락과 초기 지도 이동이 저장 조회를 지우는 결함을 수정했습니다.

Admin 단위324 PASS, ESLint 경고0, production/TypeScript PASS입니다. Native 소스122·기존 근거81·샘플242개 해시를 재확인했습니다. 기존217·251·스타일48·범례29 결과는 당시 입력의 역사적 근거로 보존하며 이번 Admin 후보에서 전부 다시 실행했다는 의미가 아닙니다. 기존 0.2.26 Native 실행 파일을 재사용했고 이전 바이너리와 버전 메타데이터 차이를 기록했습니다. 패키지·설치 시험·운영 배포·Native 재빌드·독립 QA는 수행하지 않았습니다.

[결과·범위](../../resources/guides/tab-connections-20261026/RESULT.ko.md), [입력·게이트](../../resources/guides/tab-connections-20261026/input-manifest.json). 아래 기록은 당시 소스와 범위로 보존합니다.

## Historical Linux service transition and runtime diagnostics — 2026-10-21

**DEV_VERIFIED_LINUX_SERVICE_DIAGNOSTICS** · main16ae9d4 + 최종 서비스 helper/문서 보완. 현재 Admin0.2.20의 Linux production build/TypeScript와 실제 Native0.2.19 응답으로 검증했습니다. 동시 세션 변경과 아래 과거 검증의 당시 버전·범위를 보존합니다.

대시보드의 설치·실행 점검은 관리자·기본 loopback TASTEGEO 연결에만 제공됩니다. 설치/응답 버전 불일치, 구 서비스/교체된 실행파일/포트 점유 불일치, 샘플 파일 미확인·경로 미사용·일부 미등록·조회 불가를 구분하고 조치를 표시합니다. 조회는 자동 등록·종료·복원으로 바뀌지 않으며 원본 서버 오류·비밀 값·내부 경로를 노출하지 않습니다.

Admin 단위304개·lint·현재 Linux build/TypeScript PASS(유효 결과 재사용/실패 파일 재개). 실제 Linux 서비스11개, Chromium 업무10개와 밝음/어두움2개 PASS. 원본242개 파일 보존 및 소유 시험 환경 정리 확인. 운영 서버·제품 패키지 생성·설치 시험·신규 Rust/Native0.2.20 검증은 범위 밖입니다. [상세 근거](../../resources/guides/service-diagnostics-20261021/RESULT.ko.md).

## Current recovery actions — 2026-10-21

**DEV_VERIFIED_RECOVERY_ACTIONS** · main70614a3 + 미커밋 변경 / Admin0.2.19·Native0.2.15 실행. 피처/발행 복구 목록의 상태 조회(GET)와 후속 조치를 연결하고, 피처 결과 조회/명시적 동일 키 재시도를 분리했습니다. 발행 레이어 수정/삭제도 원래snapshot과 비교합니다. owner/연결·원래키·세대·완료단계를 보존합니다.

Admin301·전체/영향lint·최종 production build/TypeScript PASS. 실제 격리 Server/Admin/PostGIS·두 Chromium17종(초기빌드11·최종6, 입력/해시별 재사용) PASS: 모두 닫기·만료/재로그인·유실 후 GET/무중복·복원 후 수정/삭제409·발행 기준 갱신·계정/연결격리·양테마/390px·원본 checksum 보존. 소유4포트 종료, 운영/설치/실제IdP/독립QA/신규Rust컴파일러·Native0.2.19 합격은 별도. 커밋·푸시 없음. [결과·근거·재사용 범위](../../resources/guides/recovery-actions-20261021/RESULT.ko.md).

## Tree hierarchy alignment — 2026-10-21

DEV_VERIFIED · main41f518a + 미커밋 변경 / Admin0.2.18. 서버·분류·항목의 단계당20px, 화살표/아이콘/글자 칸을 통일하고 없음·로딩·오류를 자식 위치에 정렬했습니다. Admin296·전체lint·production build/TypeScript·실제 Chromium7 PASS. 트리/상태는 fixture이며 운영/Native/DB/설치/QA 합격이 아닙니다. 기존 스테이징 자료/변경 보존, 커밋·푸시 없음. [근거](../../resources/guides/tree-hierarchy-20261021/RESULT.ko.md).

## Current 0.2.17 workspace draft isolation

**DEV_VERIFIED_WORKSPACE_DRAFTS** · main ead4a0f + 미커밋 변경. 작업 탭/카탈로그 창 닫기와 초안 삭제를 분리하고 탭·선택 상태를 계정별로 저장합니다. 빈 작업 영역에서 본인·현재 연결의 카탈로그/SLD/피처/발행 초안을 원래 서버·주소·버전으로 복원합니다. 미확정 피처/발행 키는 목록에서 삭제하지 않습니다.

Admin 고유296 단위·전체/영향 lint·최종 production build/TypeScript PASS. 실제 격리 Native6980/Admin3350·두 Chromium 컨텍스트 고유18 PASS(성공응답 mock 없음): 모두 닫기·새로고침·계정/연결 전환·실제 만료401/재로그인·복원 후 수정412/삭제404·명시 비교 후200·초안 삭제/캐시 제거·SLD 이름 격리·양 테마/390px. 피처/발행 목록의 미확정 의도 보호는 단위 범위이며 전체 PostGIS/발행 업무를 재인증하지 않습니다. Native0.2.15 hash 재사용/Admin0.2.17 조합으로 운영/설치/독립QA/실제IdP 합격이 아닙니다. 기존 변경과 근거 보존, 소유2포트 종료, 커밋·푸시 없음. [상세 결과·범위·실패 재개](../../resources/guides/workspace-drafts-20261020/RESULT.ko.md).

## Related 0.2.17 empty workspace — 2026-10-20

DEV_VERIFIED · ead4a0f + 미커밋 변경. 마지막/모든 탭을 닫으면 빈 작업 영역을 유지하고 대시보드는 명시적으로 엽니다. Admin292·lint·production build/TypeScript·격리 실제 Chromium6 PASS. 연결/트리는 fixture이며 Native/DB/설치/QA 검증은 별도입니다. 기존 발행 변경 보존. [결과와 근거](../../resources/guides/empty-workspace-20261020/RESULT.ko.md).

## Related 0.2.17 publication wizard recovery — 2026-10-20

**DEV_VERIFIED_PUBLICATION_WIZARD_RECOVERY** · 초기f26f0bc + 현재ead4a0f/이번 미커밋 변경. 새 /admin/catalog/publish와 기존 REST 도움말에 계정·연결별 입력/선택기록/생성 의도 복구를 연결했습니다. 생성 응답 유실은 원래 ID로 조회하고 미확정 단계는 Native receipt GET 후 확정404일 때만 원래 키로 재시도합니다. 연결 지문·owner/서버 ID·revision/lease·완료 리소스/저장소ETag로 잘못된 대상·중복 실행·동시 변경을 차단합니다.

Admin고유292/전체+새파일lint/production build·TypeScript PASS. 실제 격리 Native6960·Admin3340·PostGIS5578·장애프록시6961·두 독립 Chromium22고유 PASS(성공응답mock 없음): 만료/재로그인·계정/연결·생성/커밋응답유실·Admin중단·중간실패/동시단계/수동레이어변경·readonly·양테마390px·원본checksum보존. 성공단계 재사용과 하네스/외부DB메타데이터 조건 수정 뒤 남은 검사 재개를 기록했습니다.

Admin0.2.17/Native0.2.15 실행 조합입니다. Rust 동작소스/의존성은 같고 제품버전 메타데이터만 달라 기존 실행파일/검증을 재사용했으며 Native0.2.17 산출물 합격이 아닙니다. 새 워크스페이스/단일PostGIS·EPSG:4326 기존테이블 계약이며 기존 파일/GeoServer 저장소 마법사 전체·외부 스키마 자동갱신·다중장비/실제IdP/운영/설치/QA/출시는 별도입니다. 별도 릴리스ead4a0f·운영데이터·기존근거 보존, 소유4포트 종료, 커밋·푸시 없음. [결과·계약·근거](../../resources/guides/publication-wizard-20261020/RESULT.ko.md).

## Historical SLD commit handoff — 2026-10-20

이번 커밋은 전용 SLD 편집기의 계정별 초안 복구·조건부 저장과 검증 근거를 함께 포함합니다. 아래 미커밋/커푸 미실행은 검증 당시 기록입니다. COMMIT_CONTEXT.json에 입력·산출물·로그 재대조와 Admin0.2.16/Native0.2.15 검증 조합을 기록했습니다. 기존 릴리스 준비0140712를 보존했으며 설치·패키징·배포는 실행하지 않았습니다.

## Related 0.2.16 dedicated SLD draft recovery — 2026-10-20

**DEV_VERIFIED_SLD_DRAFT_RECOVERY** · main0140712 + 이번 미커밋 변경. 전용 SLD 초안을 owner·서버·화면별로 분리하고 원래 baseline/version을 보관해 만료·재로그인 후 복원합니다. 현재 스타일 비교와 명시적 기준 갱신, 조건부 POST/PUT으로 동시 수정·삭제·재시작 전 요청을 차단합니다. 알려진 비밀 값 보관 제외/표시자 저장 차단, quota 실패 안내, 미리보기·주제도 선택의 계정 분리와 임시 이름 분리를 적용했습니다.

Admin고유288/전체+최종범위lint/최종production build·TypeScript PASS. 실제 격리 Native6940·Admin3330·두 Chromium 컨텍스트22고유 PASS(응답mock 없음):200/201·401·403·404·409·412·428/재로그인/계정·연결/삭제·재시작/양테마390px. Native 동작 소스/로그/실행파일 해시를 확인하고 제품 버전 메타데이터 차이를 기록해 D/R각1014·28ignored와 lint/fmt/build를 재사용했습니다. 이번 실행 조합은 Admin0.2.16·Native0.2.15이며 Native0.2.16 산출물 검증은 별도입니다. 실패·입력 수정 게이트만 재개했습니다.

전체 카탈로그 version이며 저장 성공 후 추가 편집은 현재 기준을 다시 확인합니다. sessionStorage 한도/계정감지 지연·미지원 연결/임시 정리 실패의 한계를 기록했습니다. 실제 지도·주제도 전체 흐름, 발행마법사/일괄·실제IdP·운영/설치/QA/출시는 별도 범위입니다. 기존 변경·근거·운영 데이터 보존, 소유 프로세스 종료, 커밋·푸시 없음. [결과와 근거](../../resources/guides/sld-drafts-20261020/RESULT.ko.md).

## Historical commit handoff — 2026-10-20

이번 커밋은 카탈로그 초안 복구와 트리 빈 상태 들여쓰기 소스·검증 근거를 함께 포함합니다. 아래 미커밋/커푸 미실행은 검증 당시 기록입니다. 입력·산출물·원본 로그를 다시 해시 대조했고 각 근거의 COMMIT_CONTEXT.json에 범위와 재사용을 기록했습니다. 설치·패키징·배포는 실행하지 않았습니다.

## Tree empty-state indentation — 2026-10-20

공통 트리의 없음 표시를 실제 자식 라벨과 같은 깊이로 수정했습니다. 네임스페이스·워크스페이스·중첩 폴더의 좌표(x91/x91/x105, 부모x77)와 양테마를 격리 production Admin/Chromium에서 확인했습니다(tree/status fixture). 변경파일lint/새build·TypeScript PASS, 입력 불변 Admin285 unit·Rust 성공근거 재사용. 앞선 초안 구현·근거 보존, 운영/설치/커푸 없음. [근거](../../resources/guides/tree-empty-indent-20261020/RESULT.ko.md).

## Related 0.2.15 account-bound catalogue drafts — 2026-10-20

**DEV_VERIFIED_CATALOG_DRAFT_RECOVERY** · main3197f3f + 이번 미커밋 소스. 공통 ResourceManager 편집창을 owner·연결·화면별 초안으로 전환하고 만료·재로그인 복원/타 계정 비노출/인식 가능한 비밀 값 보관 제외를 구현했습니다. 현재 데이터 비교와 명시적 기준 전환 후에도 Native mutation gate가 generation/incarnation을 원자적으로 검사해 동시 수정·삭제·재시작 전 요청을 차단합니다. 미지원 연결은 보호 저장428로 거부합니다.

Rust 전체 Debug/Release 고유각1014 PASS·28 ignored, 최종 범위Debug4/전체Clippy/fmt/Native Release build PASS. Admin285/전체+최종범위lint/최종production build·TypeScript PASS. 실제 격리 Native6920·Admin3322·두 Chromium 컨텍스트23고유사례 PASS(응답mock 없음): 세션401/owner409/readonly403/경합412/삭제404/미지원428·재로그인·비밀값·재시작·양테마390px. 성공 범위는 재사용하고 권한/하네스 선택자 실패만 재개했습니다.

전체 카탈로그 version으로 보수적으로 충돌합니다. 전용 SLD 편집기·발행 마법사·일괄 작업의 초안 UI 전환, 모든 리소스 실제CRUD, 즉각적인 다른 탭 소거, 실제IdP/DB/운영/QA/설치/출시는 별도 범위입니다. 기존 무조건 REST 연동은 호환성을 유지합니다. 기존 소스·운영 데이터·근거 보존, 소유 프로세스/포트 종료, 커밋·푸시·배포 없음. [결과·정확한 검증 범위](../../resources/guides/catalog-drafts-20261020/RESULT.ko.md).

## Historical source and evidence handoff — 2026-10-20

구현 소스는 다른 세션의 `106fb3a`(0.2.15)에 이미 커밋됐습니다. 아래0.2.14/미커밋/커푸 미실행 표기는 당시 검증 기록입니다. 현재 카탈로그 검증 입력407개 중 package/package-lock의 version 필드만 달라졌으며 나머지 입력은 해시가 일치합니다. 이번 인계 커밋은 두 검증 근거 폴더와 이 안내를 추적하며, 앱 재컴파일·설치·운영 검증을 추가로 주장하지 않습니다. 각 근거 폴더의 COMMIT_CONTEXT.json에서 연결을 확인할 수 있습니다.

## Related 0.2.14 catalog loading and application tabs — 2026-10-20

**DEV_VERIFIED_CATALOG_LOADING_AND_APP_TABS** · baseline `72b0a39` + 기존 연결 전환 미커밋 변경 보존. 기존 운영 빌드에서 네임스페이스 1.2초483회 반복 조회와 삭제된 서버 ID에 묶인 연결 관리 탭 이동 실패를 재현했습니다. 공통 useTabState의 객체/배열 초기값 참조를 고정하고 ResourceManager 조회를 범위 값에만 의존하도록 했으며 이전 요청 취소·늦은 결과 배제를 추가했습니다. 연결 관리/비교/마이그레이션 탭은 앱 소유로 통일하고 기존 중복 탭을 병합합니다.

Admin전체282PASS(새 회귀3 포함), 전체ESLint+불필요한 주석 제거 후 해당 파일lint PASS, 새production build/TypeScript PASS. 공통 목록11종은 최초1회 후 추가 요청 없이 안정됐고, 목록/공통탭18사례와 기존 연결 전환20사례를 같은 운영 빌드에서 검증했습니다(공통 익명 인증1개를 제외한 고유37). 첫 하네스의 제목 기대값 오류 후 통과한 목록11종은 재사용하고 나머지만 재개했습니다. 상태/카탈로그 응답은 브라우저 fixture이며 실제 Admin 인증·쿠키·라우팅·저장을 사용했습니다. Native/PostGIS/운영·설치 합격과 구분합니다. 소유3320종료, 기존 변경/근거/운영 데이터 보존, 커밋·푸시 미실행. [결과·정확한 범위](../../resources/guides/catalog-navigation-20261020/RESULT.ko.md).

## Related 0.2.14 server selection consistency — 2026-10-20

**DEV_VERIFIED_SERVER_SELECTION_CONSISTENCY** · baseline `72b0a39` + 현재 미커밋 입력. 연결 선택의 쿠키 쓰기를 탭 안에서 직렬화하고 대기를 마지막 요청으로 합칩니다. 최종 성공 후 노드·속성·본문을 확정하며 실패·응답 유실 시 이전 연결을 복구합니다. 복구 실패는 본문을 차단하고 재선택·로그인을 안내합니다. 오래된 목록 응답과 전환 중 잘못된 탭 등록을 막습니다.

push/refresh 동시 실행의 뒤로가기 결함과 화면 로딩 중 후속 선택 실패 시 이전 본문 노출을 실제 재현·수정했습니다. Admin고유279(새 큐8 포함)·전체+변경범위ESLint·최종production build/TypeScript PASS. 전용3318 최종브라우저20고유사례 PASS. 실패한 임시파일 권한 게이트만 경로·권한을 바로잡아 재개했고, 이후 import가 바뀐8개만 재검사했습니다. Node/tsx에는 별도 Debug/Release 모드가 없어 중복 구성을 만들지 않았으며 운영 빌드 브라우저 검사를 구분했습니다.

상태 probe는 fixture이며 Native/PostGIS/실제IdP/다중탭 동시선택/운영·설치·배포 합격은 아닙니다. 기존 auth 관련12입력은 현재 기준커밋과 비교해 보존했습니다. 과거0.2.13 기록과 패키지 메타데이터 차이는 별도로 기록했으며 과거 빌드 재사용을 주장하지 않습니다. 운영 데이터·기존 근거 보존, 커밋·푸시 미실행. [결과·근거](../../resources/guides/server-selection-20261020/RESULT.ko.md).

## Related 0.2.13 server connection summary — 2026-10-19

**DEV_VERIFIED_SERVER_CONNECTION_SUMMARY** · baseline23e63c0 + 앞선 auth/tree와 현재 미커밋 입력. 서버 노드→연결별 요약, 하위 대시보드 별도 이동, URL/선택/탭 연결 ID 일치를 구현했습니다. 기본 연결의 UI/API 수정·되돌리기는 차단하며 기존 override를 보존하고 공개 필드/hasSecret만 전달합니다. 일반 연결 수정 시 override 누락과 편집 창 remount 소멸도 수정했습니다.

Admin고유271·전체/변경범위lint·최종production build/TypeScript PASS. 전용3316의 실제 브라우저12개로 두 서버 선택/본문전환·기본 PUT/DELETE403/파일불변·API/RSC/DOM 비밀값비노출·일반수정/조회권한·양테마390px를 검증했습니다. 상태 probe만 fixture이며 Native/DB 합격은 아닙니다. 이전 auth12입력해시 보존, 기존 변경/근거 보존, 소유runtime종료. 운영/설치본/배포/패키징/커푸 미실행. [결과·정확한 범위](../../resources/guides/server-summary-20261019/RESULT.ko.md).

## Related 0.2.13 same-route tree selection — 2026-10-19

**DEV_VERIFIED_TREE_SAME_ROUTE_SELECTION** · 서버 노드를 선택한 뒤 이미 열린 대시보드를 다시 눌러도 선택이 바뀌도록 수정했습니다. URL effect에만 의존하던 연결 선택을 노드/검색 활성화에서 해제하고 aria-selected를 맞췄습니다. 이전 빌드 실제 재현과 최종 클릭/Enter/Space/검색·양 테마 브라우저 확인, 전체lint/production build/TypeScript PASS. 변경 없는 Admin270 unit은 입력·로그 확인 후 재사용했습니다. 앞선 로그인 수정 보존, 운영/설치본/배포/커밋 미실행입니다. [결과](../../resources/guides/tree-selection-20261019/RESULT.ko.md).

## Related 0.2.13 public-origin authentication redirect — 2026-10-19

**DEV_VERIFIED_AUTH_PUBLIC_ORIGIN** · baseline23e63c0 + 현재 미커밋 입력. request.url의 내부 localhost 주소가 로그인 후 Location에 반영되는 결함을 공통 상대경로303 응답으로 수정했습니다. 로그인 성공/실패·로그아웃·SSO 내부 반환에 적용하고 CSRF/외부returnTo거부/cookie/IdP 설정 계약을 유지했습니다.

Admin고유270·전체ESLint·production build/TypeScript, 전용3312에서 공개origin/내부Host localhost:6740 조건의 실제HTTP7흐름 PASS. Rust/DB는 무영향이라 실행하지 않았습니다. 운영 서비스·실제 IdP/공개 로그인·설치/패키징·출시·Git게시 미실행입니다. [결과와 정확한 범위](../../resources/guides/auth-public-origin-20261019/RESULT.ko.md).

아래 미커밋/버전 표기는 이전 검증 당시 기록이며 현재 설치/출시 상태를 대신하지 않습니다.

## Historical 0.2.11 recovery set management — 2026-10-17

**DEV_VERIFIED_RECOVERY_SET** · baseline main `86e8ada` + 현재 미커밋 입력. 실제 백업 SHA·version3 명세 원문 SHA·카탈로그/대상/DB 식별자를 세트로 묶고 DB 밖 Native anchor로 신뢰를 고정합니다. 복원 확인/CAS/audit를 같은 트랜잭션에 기록하며 확인 없는 전환·잘못된 조합·복원 환경 재capture·검증 후 anchor 변경의 재개를 차단합니다. Admin 단계 안내·로컬 파일 해시·진행 재조회와 운영자 migration을 추가했습니다.

Rust Debug/Release 고유각1010 PASS·28 ignored, 최종 범위27 재검증/전체 Clippy/fmt/Native Release build PASS. Admin고유268·전체 lint/production build/TypeScript PASS. 실제 전용 Server/Admin/PostGIS·두 브라우저에서 일관/데이터·결과·카탈로그 불일치 SQL 복원·응답 유실·COMMIT 전 프로세스 종료·동시 재개·옛 요청·anchor 변경·양 테마/390px 포함 고유12 PASS. 성공 범위 재사용과 실패 재개는 정본에 기록합니다.

[결과와 제한](../../resources/guides/recovery-set-20261017/RESULT.ko.md), [운영 계약](../../resources/guides/recovery-set-20261017/PROTOCOL.ko.md), [checkpoint](../../resources/guides/recovery-set-20261017/checkpoint.json)가 현재 근거입니다. 단일 Native/명시 연결·외부 신뢰 기준·전체 작성자 중단 계약이며 Server가 외부 복원 실행을 자동 증명하지 않습니다. 기존 근거·원본 fixture/실제 백업·운영 데이터를 보존하고 소유 runtime4개를 종료했습니다. 미커밋 DEV 입력이며 독립 QA/설치/출시 합격이 아닙니다. 설치 패키지는 사용자 담당입니다.

이전 coverage 구현은 `dae43ee`, 근거는 `86e8ada`에 포함됐습니다. 아래 당시 미커밋 표현은 검증 시점의 기록입니다.

## Historical 0.2.11 recovery target coverage — 2026-10-17

**DEV_VERIFIED_RECOVERY_TARGET_COVERAGE** · 기준 main `6dd4e05` + 현재 미커밋 입력. WFS 피처 리소스와 등록 대상 대조, version3 카탈로그/연결 지문, 공유 async gate/HTTP 단절 후 COMMIT 임대로 누락·연결·점검 후 카탈로그 변경의 재개를 차단합니다. Admin에 원인·조치·대상 매핑을 표시합니다. 지도 Layer가 없어도 WFS에 남는 피처를 보호합니다.

Rust 고유 Debug/Release각1008 PASS·28 ignored, 전체/범위별 Clippy·최종 Native build/fmt PASS. lint-only 함수 분리 뒤 최종 Debug복구7개와 실제 최종산출물12사례로 갱신했습니다. Admin고유266·전체lint·production build/TypeScript PASS/재사용. 최소 역할·타 계정·누락/별칭·카탈로그/연결 변경·두 브라우저 재개200/409·실제SQL대기 중 발행/HTTPabort·한글/명세export/양테마390px를 검증했습니다.

[결과·정확한 재사용](../../resources/guides/recovery-coverage-20261017/RESULT.ko.md), [계약](../../resources/guides/recovery-coverage-20261017/PROTOCOL.ko.md), [checkpoint](../../resources/guides/recovery-coverage-20261017/checkpoint.json)가 정본입니다. Native `ce655bad6857…` · Admin `HBtQtgHZw214P9_0xloK3`. 원본피처1/결과0·활성잠금0·소유4개포트 종료, 기존6831산출물/266원본근거 보존. version2의 기존 결과를 version3 카탈로그 보호의 합격으로 바꾸지 않습니다.

단일 Native·명시 PostGIS 연결 계약입니다. 복수 연결/미지원 backend·직접 SQL·동기 임베딩API/다중노드·대형/물리/PITR·고객IdP·전체언어/접근성·독립QA/설치/출시를 인증하지 않습니다. 새 소스는 미커밋이며 설치 패키지는 사용자 담당입니다. 아래 0.2.10의 미커밋/버전 유지 표기는 검증 당시 기록입니다. 그 구현은 e4c7c18, 근거는6dd4e05에 커밋됐으며 현재 설치 자산의 합격으로 확대하지 않습니다.

## Historical 0.2.10 restore consistency — 2026-10-17

기준 main `2c40677` + 현재 미커밋 입력은 **DEV_VERIFIED_RESTORE_CONSISTENCY**입니다. 버전0.2.10 유지. version2 레코드 텍스트 지문으로 M 측정값도 보존하는 등록 대상·스키마·전체 행/결과·소유 시퀀스 명세와 외부 SHA256을 비교하고 verify/resume 때 다시 검사합니다. 불일치면 needs_verification으로 닫고 Admin에 원인·대상·조치를 표시합니다. 운영자 migration/대상 등록과 모든 작성자 중단이 필수이며 런타임 DDL은 없습니다.

Rust Debug/Release 고유1003각·ignored28각, 전체 Clippy와 변경 PostGIS 최종 D/R28/Clippy·Native build PASS. Admin265·전체/변경 lint·최종 운영 build/TypeScript PASS. 최소 권한 실제 Server/Admin/PostGIS·독립 Chromium2개로 업무15+UI2 PASS: 일관/불일치/M만 변경한 실제 복원·중단·동시 재개200/409·응답 유실·권한 취소/복구·재개 직전 변경 재검사·한도·한글 안내/양테마/390px/키보드. Native `2526c26e…`, Admin `AAuZewU8N5ouOaYkn_AvI`와 전체 파일 manifest에 연결합니다.

[정확한 결과·실패·제한](../../resources/guides/restore-consistency-20261017/RESULT.ko.md), [계약](../../resources/guides/restore-consistency-20261017/PROTOCOL.ko.md), [checkpoint](../../resources/guides/restore-consistency-20261017/checkpoint.json)가 현재 정본입니다. 이전7445산출물/129원본 근거 보존·소유4포트 종료. 초기 자체 Admin 출력 EBUSY 정리로 불완전한 초기 권한 근거는 역사 자료로 남기고 최종 산출물에서 재검증했습니다. 이전 지문의 M 누락을 확인해 그 단계의16사례는 역사 자료로 보존하고 새 exact 클러스터·백업에서 최종17사례를 확보했습니다. Admin 빌드와 영향 없는 자동 검증은 해시/소스 차이로 재사용했습니다.

등록 최대32테이블·각100000행/16MiB·명세256KiB의 논리 점검입니다. 미등록 객체·큰 DB·트리거/함수 구현·물리/PITR/다중 노드·고객 IdP·전체 접근성·독립 QA/설치/출시를 인증하지 않습니다. 미커밋 소스는 READY_FOR_QA가 아닙니다. 아래0.1.3/0.2.9 등의 당시 소스/산출물 기록을 현재 릴리스의 합격으로 해석하지 않습니다. 운영 데이터·기존 변경·설치 자산을 보존했고 설치 패키지는 사용자 담당입니다.

## Historical 0.2.9 recovery maintenance — 2026-10-16

기준 main `d7c415ff6fa8c65ef6ac704d13e003b4350a5275` + 이번 미커밋 소스는 **DEV_VERIFIED_RECOVERY_MAINTENANCE**입니다. 당시 검증 판 번호는 0.2.9입니다. 구현은 4ec179c에 커밋되었으며 아래 미커밋 표기는 검증 당시 기록입니다. 이전 0.2.8 표기는 당시 검증 입력을 뜻하며 구현은 `3115940`, 기존 근거는 `d7c415f`에 포함됐습니다. 과거 블록의 당시 미커밋/버전 유지 표현을 현재 배포 상태로 해석하지 않습니다.

PostGIS 영속 유지보수 상태·공유/배타 행 잠금·revision CAS로 진행 중 저장의 완료/롤백 뒤 쓰기를 차단하고 세대 전환 → 외부 설정 재시작 → 점검 → 명시적 재개를 연결했습니다. 상태/감사 기록은 같은 트랜잭션이며 실패 요청의 자동 재실행은 없습니다. Admin 제어는 관리자와 계정/전체 연결/레이어/revision의 서명 binding을 요구합니다. 차단된 본인 초안의 원본·요청·현재 값을 비교하고, 선택한 변경만 이전 의도를 보존한 새 요청으로 준비합니다. 재검토 후의 동시 수정은 기존 WFS 잠금/비교로 충돌 처리합니다.

Rust Debug/Release 각각 고유1,001 PASS·28 ignored(유효한 나머지720 + 최종 PostGIS26/Server255), 전체 all-targets/all-features Clippy/fmt·Native Release build PASS. Admin 고유263 PASS·전체/변경 lint·최종 production build/TypeScript PASS. 실제 전용 Server/Admin/PostGIS·독립 Chromium 2개·관리자2계정/편집자/조회 계정으로 업무12+추가UI2 사례 PASS. 처음13개는 이전 전체 Admin, 표시만 바꾼 마지막1개는 최종 Admin에 연결하고 역변환 해시로 기존 요청 로직의 재사용을 확인합니다.

[현재 결과/정확한 범위](../../resources/guides/recovery-maintenance-20261016/RESULT.ko.md), [복구 절차](../../resources/guides/recovery-maintenance-20261016/PROTOCOL.ko.md), [checkpoint](../../resources/guides/recovery-maintenance-20261016/checkpoint.json)가 이번 개발 검증의 정본입니다. 전용 DB 원본 id1 유지·4행/결과2개·활성 잠금0·소유4포트 종료, 과거 산출물/근거 보존을 확인했습니다. 모든 작성자/Native 중단과 새 외부 세대 설정은 운영 절차로 남으며 점검을 백업 무결성 인증으로 보지 않습니다. 같은 옛 외부 설정까지 함께 복원한 상황의 자동 탐지·다중 DB/노드·PITR/손상·고객 IdP·최소권한 DB 역할 수용·독립 QA·설치/출시 합격으로 확대하지 않습니다. 기존 변경·운영 데이터·버전/태그·설치 자산을 보존하며 설치 패키지 작업은 사용자 담당입니다.

## Historical 0.2.8 feature restore guard — 2026-10-16

당시 기준 main 360257a + 당시 미커밋 입력의 검증 상태는 DEV_VERIFIED_FEATURE_RESTORE_GUARD입니다. 외부 Native 설정·PostGIS·Admin/브라우저 의도에 복구 세대를 고정하고 옛/불일치 요청을 차단합니다. Admin의 본인 작업 목록과 읽기 전용 상태/결과 조회를 추가했으며, 실제 PG crash 후 durable WFS 잠금 Client가 닫힌 채 남는 결함을 제한 시간 내 재연결로 수정했습니다. SQL/COMMIT 자동 재실행은 없습니다.

Rust workspace Debug/Release 각각 distinct999 PASS·28 ignored(유효한 영향5개412 + 추가587 재사용/합산), all-targets/all-features Clippy/fmt와 최종 Native Release build PASS. Admin distinct259 PASS·전체/변경 lint·최종 production build/TypeScript PASS. 실제 격리15개 사례로 PG crash/재시작·일관/불일치 복원·과거 Admin 기록·계정 격리·세대 변경 경합·실제 blocked UI를 검증했습니다. 이전/최종 산출물과 전체 Admin BUILD_ID/파일을 보존해 정확한 단계로 연결합니다.

[현재 결과/제한](../../resources/guides/feature-restore-guard-20261016/RESULT.ko.md)과 checkpoint가 정본입니다. source/consistent/incomplete DB 원본 행 보존·source 전체 snapshot 불변·활성 잠금0·소유4개 프로세스/포트 종료. 복원 전에 외부 설정과 DB의 세대를 새 UUID로 바꾸고 데이터/결과를 함께 복원해야 합니다. 같은 옛 외부 설정까지 되돌린 복원의 자동 탐지·손상/PITR/다중노드·고객 IdP·독립 QA·설치/출시 합격은 주장하지 않습니다. 버전0.2.8과 설치 자산 유지, 설치 패키지 작업은 사용자 담당입니다.


## Historical 0.2.8 feature-save recovery — 2026-10-15

DEV_VERIFIED_FEATURE_SAVE_RECOVERY: baseline `5477eac` + current input manifest. The tab persists an owner/connection/page-scoped save intent before dispatch; storage failure sends no mutation. Admin atomically binds each key to account/connection/body on disk and queries the Native receipt before locks or original-value comparison. Pending edits remain frozen until confirmation, survive same-account relogin, and remain hidden after account changes.

255 distinct Admin unit cases PASS (250 existing +3 new admission +2 verified server cases reused), full/changed lint and final production build/types PASS. Eighteen actual isolated cases include one artifact pair with bounded environment reuse, SQL/receipt rollback, real process kills, two browser processes, stale/foreign-account and changed-connection refusal, UI relogin/storage failure and actual light/dark/390px screens. [Exact evidence](../../resources/guides/feature-save-recovery-20261015/RESULT.ko.md). Prior actual expiry is reused under unchanged auth inputs; this task's401 is deliberately unauthenticated followed by real login. No new IdP/installer/release/independent QA claim.

## Historical 0.2.7 REST publication recovery — 2026-10-15

Baseline `54a8733` plus source manifest is DEV_VERIFIED_REST_PUBLICATION_RECOVERY. Admin persists a UUID and original ETag before dispatch, retries the same Native operation after ambiguous responses/restarts, verifies commit-time fingerprints before adoption, and recovers only proven dead same-host leases after owner checks. Public records omit private operation keys and owner scope. Actual writes use Native `/rest/publication-operations/{key}`; displayed per-resource requests are equivalent previews.

248 distinct Admin unit cases pass (229 unchanged + final 17 targeted + 2 server), full/changed lint and final production build/types pass. Thirteen actual isolated cases bind to one final Native/Admin artifact pair, including two independent editor browsers, process kills, lost PUT replies, account isolation and dark/light/390px map. [Current evidence](../../resources/guides/rest-publication-recovery-20261015/RESULT.ko.md) records exact hashes/reuse and shutdown. Unchanged authentication inputs are verified, prior expiry evidence is reused; no new customer IdP/installer/release/independent QA claim.

## Historical 0.2.7 REST publication help — 2026-10-15

DEV_VERIFIED_REST_PUBLICATION on `bf3714b` plus current source hashes. REST help adds six PostGIS publication steps and actual request previews, explicit confirmation per step, durable per-account/connection records, same-account relogin recovery, per-record revision/file-lease conflicts, baseline review before style application and actual WFS/PNG checks. Native layer If-Match protects style application; Native datastore ETags catch hidden schema edits that public redaction conceals. Existing or ambiguous resources are refused, never adopted/deleted automatically. Missing Native support and legacy records without a datastore fingerprint fail closed.

244 distinct Admin cases (229 unchanged cases + final 13 targeted + 2 server) and full/changed-file ESLint, final TypeScript/optimized build PASS. Thirteen real isolated browser cases include 300-second expiry, two browser processes, Native 200/412 conflict, viewer/stale account denial, intermediate failure recovery, final UI publication/map and account switching. Dark/light/390px UI evidence is retained against unchanged UI inputs. [Exact input/artifact/reuse boundaries](../../resources/guides/rest-publication-20261015/RESULT.ko.md). New Native and Admin 0.2.7 artifacts are separately bound; no installation/operational/independent QA/release/Git scope.

## Historical 0.2.6 REST help — 2026-10-15

DEV_VERIFIED_REST_HELP on `de00bcc` plus uncommitted source hashes: toolbar/menu/palette help, searchable native REST reference (171 routes), authentication/request/response/error guidance and Markdown export. Samples are 25 reads and workspace POST/PUT/DELETE, with explicit mutation confirmation, server-side roles/owner/connection/validated parameters, bounded request/response and credential-safe display. JSON detail suffix, select accessible names and narrow header/grid defects are fixed.

Admin 236 distinct unit cases, applicable lint and final production build/types PASS with change-scoped reuse. Twelve actual isolated native/production-Admin browser cases include viewer direct write refusal, CRUD/409/404, bad/stale/oversized/unconfirmed requests, download and dark/light/390px. Native 0.2.4 is reused separately from current 0.2.6 Admin. Actual operation evidence covers those scenarios, not every registry entry/sample/backend. Runtimes stopped, owned fixture/evidence preserved; no operational/package/installer/QA/Git scope. [Result and input/artifact identities](../../resources/guides/rest-help-20261015/RESULT.ko.md).

## Historical 0.2.5 edit-session recovery — 2026-10-15

Baseline `483fe31` plus uncommitted source hashes is DEV_VERIFIED_EDIT_SESSION_RECOVERY. Owner/issuer/connection/page-scoped sessionStorage retains changes, originals, selection and unapplied attribute fields. RP expiry redirects to the same page's login return path; actual SSO renewal restores the work. Account changes hide/reload the UI, and stale scoped writes return ACCOUNT_CHANGED without mutation. Original values survive restoration so existing locked WFS conflict handling remains authoritative. Field/all/conflict discard clears raw drafts; raw-only input has its own discard control. Storage failures warn instead of silently implying persistence.

Admin 231 distinct unit cases PASS with unchanged-case reuse, seven permission failures resumed and changed owner/transitive-tab cases rerun; final ESLint has zero warnings, TypeScript and production build PASS. New actual isolated PostGIS/Keycloak plus a reused 0.2.4 native Server verify ten primary production-browser cases (actual 303.77-second expiry, expired-cookie 401, account-separated restore, stale-account 409, restored conflict/overwrite) and six final-build cases (raw-only restoration/conflict, discard, light-theme keyboard input discard, focus-triggered live account change). [Self-contained result/checkpoint](../../resources/guides/edit-session-recovery-20261015/RESULT.ko.md) binds first/final sources and artifacts separately.

Runtimes stopped, owned ports closed, fixture/evidence and pre-existing changes preserved. Scope is same browser tab, not profile restart/cross-device durability or browser-profile encryption; failed storage persistence is not guaranteed. The fixture's missing WMS default style excludes map-rendering qualification. This is development verification, not independent QA, installation/package or release qualification; installation work remains user-owned.

## Historical 0.2.4 installed isolated integration — 2026-10-14

Baseline `5e3e179` retains unchanged Admin source. Original production inputs 396/396 and the reused standalone entry hash match; no Admin rebuild or duplicate unit/lint suite is required. Actual LocalService-hosted Admin with owned native/PostGIS/Keycloak verifies drawing/attribute apply/save, two separate browser processes' conflict warning/draft retention/explicit overwrite/discard, viewer write refusal, atomic rollback and real 300-second expiry with an explicitly sent stale cookie followed by SSO relogin. Dark/light conflict captures and exact source/artifact identities are in the [integration result/checkpoint](../../resources/guides/windows-integrated-20261014/RESULT.ko.md).

The service host initially inherited a machine data-directory override and read an existing file catalog; no operational writes occurred. Host environment filtering fixes that isolation failure, and successful editing uses the qa-only catalog. Owned services are removed and DB/IdP stopped with fixture/config/data hashes retained. MSI/NSIS UI, different-version upgrades and release/QA approval are not asserted.

## Historical 0.2.4 recovered SSO evidence — 2026-10-14

Source `7940443` contains the SSO fixes. Original browser result JSON/logs, lint log, gate metadata and Admin input manifests are restored with exact pre-deletion SHA-256 matches. Original raw unit/build logs and the earlier runtime artifact are unavailable. Only the Admin production artifact required for new current-state captures and the missing RP-expiry record is regenerated. [Recovery result](../../resources/guides/evidence-recovery-20261014/RESULT.ko.md) records historical reuse and new evidence separately; no unrelated tests or native rebuild are repeated.

## Historical 0.2.4 actual isolated IdP verification — 2026-10-14

- Baseline `ef556e4` plus uncommitted SSO callback/logout fixes. Actual Keycloak PKCE login now lands in the Admin dashboard; logout clears pending OIDC state as well as the RP session.
- Viewer catalog and feature writes are denied with 403; editor catalog writes succeed while admin-only requests are denied; unmapped roles cannot authenticate. Normal/pending logout, actual 300-second RP expiry and automatic JWKS refresh with a new provider key are verified in production Chromium.
- Admin unit 228, lint and production build/TypeScript PASS. [Exact result and retained fixture](../../resources/verification/dev-01/tasks/tastedev-geo/sso-idp-20261014/RESULT.ko.md). The RP session and IdP/native-token lifetimes remain independent; local logout does not claim provider-wide logout. Operational or installed-service acceptance is outside this checkpoint.

## Historical 0.2.2 source verification — 2026-10-13

- Version: 0.2.2; source HEAD `54d96ff` plus preserved map-printing work and this task's focused fixes. Recent features were committed after the 0.2.2 release-preparation commit; published-package qualification is not inferred.
- Recent functionality: thematic SLD classification, extra feature downloads, tile packages, WPS extraction, OIDC SSO and WFS-T feature editing. Map printing remains preserved working-tree functionality.
- Fixed malformed/incomplete save acknowledgment, numeric attribute conflict detection, OIDC key/algorithm policy, and Node-only instrumentation imports. Regression tests retain normal edit/SSO behavior and preserve pending edits after interrupted responses.
- Evidence: [current feature/scenario report](../../resources/verification/dev-01/tasks/tastedev-geo/v022-scenarios-20261013/RESULT.ko.md). Unit/lint/type/build and five selected Chromium tests have separate gate logs and input bindings. Browser upstream is a loopback mock, not a live GeoServer/PostGIS/IdP.
- The records below describe their original implementation dates. Their completed phase labels, runtime dependency observations and missing-screen lists must not be used as a current exhaustive feature matrix.

## Historical MVP / runtime-transition record

## 현재 상태

- Phase 0: 완료 — 실제 Rust route와 REST DTO 조사, capability matrix 작성
- Phase 1: 완료 — 프로젝트, 인증 경계, 공식 브랜드, server-only client
- Phase 2: 완료 — offline-safe 운영 대시보드와 OGC probe
- Phase 3: 완료 — 핵심 9개 catalog 관리 화면과 SLD editor
- Phase 4: 완료 — OpenLayers WMS/GetFeatureInfo와 서비스 설정/Capabilities
- Phase 5: 완료 — 시스템 화면, 위험 작업, 테스트·문서와 실서버 검증
- 런타임 전환: 완료 — native Next.js 명령, standalone, 자체 HttpOnly 세션, Windows/Docker 배포 정의

## 구현 파일 영역

- `app/`: 페이지, 보호 레이아웃, allowlisted API
- `components/`: dashboard/catalog/map/service/system UI
- `lib/tastegeo/`: env/client/types/schema/capability/resource 계약
- `tests/`: URL, wrapper, schema, metrics, secret redaction
- `docs/`: 화면/API/아키텍처/보안

## 완료 항목

- 인증되지 않은 관리자 페이지 redirect와 API `401` 경계를 확인했다.
- 실제 TasteGeo-Rust에서 live, ready, version, status, system-status, metrics를 조회했다.
- 실제 catalog에서 워크스페이스 6개, 데이터스토어 5개, 레이어 24개, 스타일 6개를 조회했다.
- 임시 워크스페이스로 create `201`, detail `200`, update `200`, delete `200`을 확인하고 잔여 데이터 0건을 확인했다.
- 임시 SLD로 create `201`, raw SLD 조회 `200`, update `200`, 변경 내용 재조회, delete `200`을 확인하고 잔여 데이터 0건을 확인했다.
- WMS/WFS/WMTS/WCS Capabilities를 실제 서버에서 모두 확인했다.
- `sf:archsites`에 대해 관리자 WMS proxy가 유효한 PNG 6,082 bytes를 반환했고 GetFeatureInfo JSON도 `200`으로 확인했다.
- 공식 `public.zip` 브랜드 자산과 제공된 `favicon.ico`를 적용했다.
- `next dev`, `next build`, `next start`를 기본 명령으로 전환하고 `output: 'standalone'`을 유지했다.
- 호스팅 전용 인증 대신 PBKDF2-SHA256 비밀번호 검증과 AES-256-GCM HttpOnly 세션을 구현했다.
- Vinext, Vite, Cloudflare/Workers 호스팅 플러그인과 설정을 의존성 및 lockfile에서 제거했다.
- WinSW Windows Service 정의와 non-root Docker/Linux 배포 파일을 추가했다.

## 부분 구현 항목

- 카탈로그 화면은 서버가 실제 제공하는 endpoint 범위만 mutation을 활성화한다.
- 시스템 ACL은 조회를 제공하며, 별도 ACL 편집 화면은 후속 범위다.
- Remote WMS/WFS store endpoint는 capability matrix에 기록했으며 전용 UI는 후속 범위다.

## 미구현 항목

- 서버 route가 없는 Layer create, global settings mutation, logging mutation은 의도적으로 제공하지 않는다.
- 백업, 작업 큐, SaaS 결제·테넌트·초대와 범용 외부 URL proxy는 MVP 제외 범위다.

## 현재 런타임 전환 검증 (2026-09-09)

- `npm run lint`: PASS
- `npm run typecheck`: PASS
- `npm run test`: PASS — Node test runner, 19 tests
- `npm run build`: PASS
- standalone production build: PASS — `.next/standalone/server.js`, `public`, `.next/static` 생성
- `next dev` 인증 smoke: PASS
- `next start` 인증 smoke: PASS
- standalone 인증 smoke: PASS
- 각 smoke에서 health `200`, 비인증 redirect `307`, cross-origin 차단 `403`, 로그인 `303`, 인증 dashboard/API `200`, 로그아웃 `303` 확인
- PowerShell 구문과 WinSW XML: PASS
- Docker Compose schema: PASS
- Vinext, Vite, Cloudflare/Workers 호스팅 패키지 lockfile 부재: PASS

## 이전 실서버 기능 검증

- health/about/catalog/CRUD/style/Capabilities/WMS GetMap/GetFeatureInfo 검증 결과는
  2026-08-26 구현 시점의 기록이다.
- 이번 런타임 전환에서는 기존 Rust 실행 파일이 Windows에서 `-1073741515`
  (`0xC0000135`, native runtime dependency 누락)로 종료되어 실서버 통합을 다시
  수행하지 않았다. Admin 자체 및 인증 smoke는 독립적으로 통과했다.

## 확인된 제한

- Rust 서버의 catalog mutation은 데이터 디렉터리 재구성 때문에 10초를 넘길 수 있다. 검증에서는 timeout을 60초로 설정했고 운영 환경도 데이터 규모에 맞게 조정해야 한다.
- 배포 런타임이 사설 loopback TasteGeo 서버에 접근하려면 같은 네트워크 또는 터널이 필요하다.
- 자체 로그인 rate limit은 단일 프로세스 메모리 기준이다. 다중 replica 또는
  다중 사용자 환경은 사내 OIDC/SSO와 중앙 rate limit 저장소가 필요하다.
- production secret은 Windows 서비스 계정의 제한된 환경 파일 또는 배포 secret
  store에 별도 설정해야 한다.
- Windows 서비스 등록 도구는 구현·정적 검증됐지만 WinSW 실행 파일을 배치한 실제
  서비스 설치와 Server+Admin 동시 qualification은 아직 수행하지 않았다.
- Docker CLI는 설치돼 있으나 Docker Desktop Linux daemon이 실행 중이 아니어서
  image build와 container runtime 검증은 수행하지 않았다.

## 다음 작업

1. 관리자 PowerShell에서 versioned Server+Admin 서비스를 설치하고 dependency,
   readiness, graceful stop, crash recovery와 재부팅 자동 시작을 qualification한다.
2. Rust 실행 파일의 누락된 Windows native runtime dependency를 복구한 뒤 현재
   Next.js Admin과 실서버 통합 smoke를 다시 수행한다.
3. 운영 배포 위치에서 TasteGeo-Rust loopback 경로와 secret binding을 구성한다.
4. 실제 운영 데이터 규모에 맞춰 timeout과 권한별 smoke test를 조정한다.
5. 필요 시 ACL 편집과 Remote WMS/WFS store 전용 UI를 후속 구현한다.
