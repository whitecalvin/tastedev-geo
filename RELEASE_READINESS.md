# TasteGeo release readiness

## Catalog/security common contracts — 2026-10-30

**DEV_VERIFIED_SCOPED_COMMON_CONTRACTS** · ASSESS-CAT-001·ASSESS-SEC-001 공통 경계를 검토하고 4개 실제 결함을 수정했습니다. 중복 dryRun 옵션을 통한 편집자의 실제 복원, 조회자의 비밀번호 해시 포함 백업 조회, 공유 upstream 관리자 인증을 이용한 편집자의 보안 API 실행을 차단했습니다. 저장된 관리자 자격 증명 파일이 손상·읽기 실패 상태이면 초기 비밀번호로 돌아가지 않고 인증을 거부하며 파일을 보존합니다.

Admin 고유349 검사(초기 로컬 lease 1실패는 새 격리 fixture에서 해당 검사만 재개), 변경 후 인증·정책9 재검사, 전체 lint 및 후속 변경 파일 lint, 격리 production/TypeScript, 실제 HTTP36, 로드맵15 PASS입니다. strict i18n의 기존 언어별188 누락은 미해결입니다. 공통 리뷰는 해시로 연결된 부분 검토이며 CAT/SEC 전체 동등성이나 A단계 완료가 아닙니다. 다음 공통 격차는 HIDE/MIXED 카탈로그 공개 모드와 스트림 입력 자원 제한, 이후 OWS 계약 검토입니다.

작업 중 다른 출시 세션의 main73c9f8b/0.2.29 메타데이터 변경을 보존했습니다. 이번 Admin production은 현재 소스로 검증했습니다. Native는 해시가 일치하는 기존0.2.28 실행 파일을 제한된 프로토콜 fixture로 재사용했습니다. Native155 입력 동일·Cargo2 파일은 버전 문자열만 변경됨을 확인했으며 현재0.2.29 Native 실행 인수로 계산하지 않습니다. 샘플242와 이전 근거를 보존했습니다. 운영 데이터·운영 서버는 변경하지 않았으며 실제 브라우저·PostGIS·새 GeoServer 차등·패키지·설치·운영 배포·커푸는 수행하지 않았습니다.

[근거·제한](resources/guides/catalog-security-20261030/RESULT.ko.md) · [공통 계약](resources/guides/catalog-security-20261030/contract-review.json) · [재개 지점](resources/guides/catalog-security-20261030/checkpoint.json). 아래 내용은 당시 후보의 역사적 기록입니다.


## Whole-product completion program — 2026-10-30

**IN_PROGRESS_WHOLE_PRODUCT** · baseline main0b4e204 + 현재 DEV 변경. core/extension/community 전체가 최종 대상이며, 과거 core 완료와 전체 제품 완료를 분리했습니다. 고정GeoServer2.27.1 Git 객체로 기존221행을 보존하고 추가77발견·419매핑후보 및 A–F 의존성/인수 백로그를 생성합니다. 후보는 확정API/완료수가 아니며 상세 계약 검토는 미완료입니다. Native 소유권19그룹/30crate 계약과 실제버전 기반 생성기 검증을 보완했습니다.

첫A단위 A-CREDENTIAL-INTEGRITY는 잘못된 키/손상 비밀의 익명 upstream 쓰기 결함을 실제 재현해503으로 차단했습니다. Admin346·전체lint/최종route lint·production/TypeScript·격리production HTTP5 PASS, 로드맵13회귀 PASS. 591입력/5248산출물 해시가 맞는 제한된 결함 영수증이며 집계기능/단계 전체 합격이 아닙니다. 기존i18n 언어별188누락은 HEAD에서도 재현됐고 C-I18N-COVERAGE로 남았습니다. 이번 안내문/노트25언어는 반영했습니다.

전체와 A–F는 미완료이며 다음은 ASSESS-CAT-001·ASSESS-SEC-001 공통계약 검토입니다. Native157입력/샘플242 보존, Rust변경·재빌드0. 실제두브라우저 전체업무/새GeoServer차등/독립QA/패키지/설치/운영배포·커푸는 미실행입니다. 아래는 당시 입력·범위의 역사적 기록입니다.

[전체 실행 계약](docs/PRODUCT_COMPLETION_PLAN.md) · [생성된 전체 지도](docs/compatibility/product-roadmap.md) · [근거·제한](resources/guides/product-completion-20261030/RESULT.ko.md) · [재개 지점](resources/guides/product-completion-20261030/checkpoint.json).


## Node.js security runtime baseline — 2026-10-29

**DEV_VERIFIED_SOURCE** · 0.2.28 · 기준 main051590d + 현재 변경. Admin의 빌드/시작·Windows 준비/등록·Linux 내장 런타임 검사에 >=24.22.2 <25 정책을 통일하고 Docker24.22.2, macOS 공식 SHA를 반영했습니다. 실제 구버전 거부/수정런타임 허용·DNS/TLS 확인, Admin고유344·전체lint·TypeScript·production build·PS2/Bash2 구문 PASS. sandbox EPERM/compile 정체는 실패 범위만 재개하고 원래 로그/캐시를 보존했습니다. 기존 설치본·시스템Node·운영·Rust는 미변경이며 패키지/설치/배포·Linux/macOS 실행 인수는 미실행입니다.

[결과·제한](resources/guides/node-security-20261029/RESULT.ko.md), [현재 입력](resources/guides/node-security-20261029/input-manifest.json). 아래는 당시 입력과 검증 범위의 기록입니다.


## Current publication persistence boundary recovery — 2026-10-29

**DEV_VERIFIED_PUBLICATION_PERSISTENCE_BOUNDARIES** · 0.2.28 · main `168f652` + 미커밋 Native/Admin 수정. 기존 실행 파일에서 읽기 불가 처리 결과가404가 되는 결함을 실제 재현했습니다. 검증된 현재 주 파일만 결과 부재를 증명하도록 수정하고, 백업만 존재/읽기 실패/실행 상태보다 새 주 파일은503으로 조회·재실행을 차단합니다. 교체 후 실패는 실행 리비전을 유지하며 동기화 신호를 보내고 재시작/기존 동기화 후 원래 키로 결과를 확인합니다. Admin에 복구 상태·후속 조치와 확인 불가/충돌의 실행 차단을 추가했습니다.

실제 전용 Server·Admin·최소 권한 PostGIS에서 저장 경계36 PASS(장애34·기준전체발행1·기본제품제어무시1), 두 브라우저4 PASS/pageerror0입니다. 쓰기/파일동기화/교체/디렉터리동기화 전후, 쓰기5단계, 백업 교체, 프로세스 중단18·실패반환16에서 카탈로그/결과는 이전 또는 새 상태의 쌍이었으며 원래 키로 WFS1피처/PNG까지 복구했습니다. 확인 불가 상태의 재실행 거부·타 계정404/이전계정409·주파일복구 후 원래 키 재개·재시작 후 반영확인과 추가 POST 없음도 확인했습니다.

Server 패키지 전체 Debug269/Release269 PASS·각8 ignored, 기본/비기본 검증 기능 all-targets 엄격 Clippy·Release build·변경 Rust 포맷 PASS. Admin342(340+2)·전체 ESLint·production/TypeScript PASS. 기존 NODE_ENV fixture 누락은 최소 수정 후 단독 typecheck·관련7·파일 lint만 갱신했습니다(중복 합산/재빌드 없음). 기존 외부 freetype/NFT 경고는 로그에 보존했습니다. 이전 근거144·샘플242·변경 없는 이전 Rust120 해시 보존. Native 기존소스2파일 수정/새2파일이며 실행 파일과 심볼은 artifacts/build의 product/fault로 분리했습니다.

Windows 프로세스 중단·저장 API 실패 검증이며 Windows 디렉터리 동기화 함수의 전후는 논리 경계입니다. 전원 손실/OS충돌·Linux/macOS fsync·다중 장비 장애·독립 QA·패키지·설치·운영 배포·커밋/푸시는 수행하지 않았습니다. 기본 제품에는 검증 제어 모듈이 컴파일되지 않습니다. 실제 DB경로/원본1행/SELECT전용역할을 확인하고 소유 브라우저·프로세스·전용DB만 종료했으며 데이터·복구 키·캐시를 보존했습니다.

[결과·범위](resources/guides/publication-persistence-20261029/RESULT.ko.md), [입력·게이트](resources/guides/publication-persistence-20261029/input-manifest.json), [타입 수정·출시 후보 인계](resources/guides/publication-persistence-20261029/RELEASE_HANDOFF.ko.md). 아래는 당시 소스와 범위의 역사적 기록입니다.

## Current full PostGIS publication target recovery — 2026-10-28

**DEV_VERIFIED_FULL_PUBLICATION_TARGET_RECOVERY** · 소스0.2.28 · main `5e0a7ad` + 미커밋 Admin 변경. 발행 작업 결과 조회의404가502로 바뀌어 같은 키 재시도를 막던 결함을 수정했습니다. 본인 서버 기록 목록에서 이전 대상도 조회 전용으로 찾고, 새 브라우저에서 서버의 실제 입력·원래 작업 키·기록 대상 버전을 복원합니다. 서버에 도달하지 않은 로컬 create 의도도 다른 기록 선택 전 이력으로 보관합니다.

실제 격리 Server A/B·Admin·최소 권한 PostGIS에서 전체6단계/WFS1피처/PNG 완료, 단계별 연결 변경6건·쓰기5단계 응답 유실·미도달404 같은 키 재시도·동시 재개/연결 변경409·Admin 중단 잠금 복구·Native 재시작을 포함한 HTTP16 PASS입니다. 두 실제 Chromium 브라우저8사례 PASS/pageerror0이며 브라우저를 실제 종료한 빈 포인터 상태에서 본인 서버 기록 선택→발행 완료,200/409 동시 재개, 이전 대상 읽기 전용, 계정/연결404·조회 전용 쓰기403, 최종 확인ACK 유실 복구, 서버 미도달 로컬 키 보관을 확인했습니다.

최종 Admin 단위339(337+2)·ESLint 경고0·production/TypeScript PASS. Node 별도 Debug/Release 시험 구성은 없으며 optimized 빌드는 별도 검증했습니다. 처음 후보 HTTP16/브라우저7은 최종 UI 키 보관 분기와 독립한 통과 근거로 보존하고 추가 브라우저1건을 최종 후보에서 실행했습니다. 사례별 빌드 ID·최종 전체 번들 해시를 기록했습니다. Native Rust122·과거 근거123파일 해시 동일, 원본 샘플242파일 변경 없음. 전용 PostGIS 원본1행 보존과 SELECT 전용 역할을 확인했습니다.

기존 Native 실행 파일을 재사용했으며 소스0.2.28 Native 재빌드를 주장하지 않습니다. Native 처리 결과 기록 후 중단/재시작을 검증했으며 Native 파일 커밋 도중 종료·다중 장비·외부DB대상교체·IdP·패키지·설치·운영 배포·독립 QA는 수행하지 않았습니다. 서버에 기록되지 않은 입력의 브라우저 데이터 자체 유실은 서버 복구 대상이 아닙니다. 소유 격리 브라우저/프로세스/DB만 종료하고 데이터·키·캐시를 보존했습니다.

[결과·제한](resources/guides/publication-targets-20261028/RESULT.ko.md), [입력·게이트](resources/guides/publication-targets-20261028/input-manifest.json). 아래 기록은 당시 소스·버전·검증 범위로 보존합니다.

## Current connection target versions and recovery protection — 2026-10-26

**DEV_VERIFIED_CONNECTION_TARGET_VERSIONS** · 0.2.27 · main `1d93db9` + 미커밋 Admin 수정. 작업 중 다른 출시 세션의 소스·버전 변경을 보존했습니다. 연결 설정 CAS와 실행 대상 세대를 분리하고 탭·요청·초안에 대상 버전을 고정합니다. 대상 변경 시 이전 요청/저장/발행을 거부하고 초안 보존·공개 연결 재확인·현재 데이터 비교/명시적 기준 갱신 후 진행합니다. 기존 기본 연결·계정/연결 키·발행 멱등성 기록을 보존하며 이전 발행 완료 단계는 조회 전용 이력으로 남깁니다.

실제 격리 Server A/B·Admin·GeoServer와 두 Chromium 브라우저 17사례 PASS/pageerror0, 실제 지연 PNG3,891바이트의 EOF 이후 이전 응답409 차단 PASS입니다. 동시 연결 수정409·저장 ACK 대기 중 변경409, 복원 후 동시 수정412·삭제 거부, SLD 재기준, 재로그인·Admin/Native 재시작, A→B→A, 다른 계정 기록404·쓰기403, 조회 전용 단추 비활성화를 확인했습니다. 초기 조회가 복원 입력을 덮어쓰던 결함과 이전 발행 기록/새 준비가 막히던 결함도 수정했습니다.

Admin 단위336(334+2), ESLint, production/TypeScript PASS입니다. Node의 별도 Debug/Release 검사 구성은 없으며 optimized 빌드를 따로 실행했습니다. 사례별 빌드 ID와 재사용 범위·최종 전체 번들 해시를 기록했습니다. Native122 Rust·기존 탭 근거18/래스터 근거81 해시 동일, 원본 샘플242파일 HEAD 대비 변경 없음, GeoServer 복사본399파일 동일입니다. 기존217·251·스타일48·범례29는 당시 조건의 근거로 보존합니다.

발행 새 검증은 기록/키와 워크스페이스 생성 단계까지입니다. PostGIS 전체 발행·IdP·Native 재빌드·패키지·설치·운영 배포·독립 QA는 수행하지 않았습니다. 브라우저 세션 소실 후 이전 포인터 fixture 재구성은 브라우저 종료 후 자동 복원 근거가 아닙니다. 소유 격리 프로세스와 브라우저만 종료하고 데이터/캐시/기존 변경을 보존했습니다.

[결과·제한](resources/guides/connection-versions-20261026/RESULT.ko.md), [입력·게이트](resources/guides/connection-versions-20261026/input-manifest.json). 아래 기록은 당시 소스와 범위로 보존합니다.

## Current tab-bound connections and map restoration — 2026-10-26

**DEV_VERIFIED_TAB_CONNECTION_ISOLATION** · 0.2.26 · main `ffba948` + 미커밋 Admin 변경. 탭의 연결 ID를 URL·서버 렌더링·API 요청에 고정하고, 탭/트리 화면 이동에서는 기본 연결 쿠키 쓰기와 전역 전환 대기를 제거했습니다. 기존 기본 연결 명시 선택은 별도로 유지합니다. 지도 중심·배율·레이어·스타일·투명도·GetFeatureInfo는 계정·연결별로 복원합니다.

실제 격리 Native·GeoServer와 Chromium 브라우저 16개 시나리오 PASS/pageerror0입니다. 두 지도 탭의 실제 클릭, BBOX·캔버스 해시·조회 복원, 기본 연결 불변·전체 전환 문구 없음, 실제 지도/조회 응답 지연 후 혼입 방지, SSR 링크·새로고침·밝음/어둠, 조회 전용 쓰기403·이전 계정 요청409·계정별 복원, 유효한 암호문을 가진 만료 세션401·재로그인, 삭제/알 수 없는 연결409를 확인했습니다. 조회 API의 이전 계정 검사 누락과 초기 지도 이동이 저장 조회를 지우는 결함을 수정했습니다.

Admin 단위324 PASS, ESLint 경고0, production/TypeScript PASS입니다. Native 소스122·기존 근거81·샘플242개 해시를 재확인했습니다. 기존217·251·스타일48·범례29 결과는 당시 입력의 역사적 근거로 보존하며 이번 Admin 후보에서 전부 다시 실행했다는 의미가 아닙니다. 기존 0.2.26 Native 실행 파일을 재사용했고 이전 바이너리와 버전 메타데이터 차이를 기록했습니다. 패키지·설치 시험·운영 배포·Native 재빌드·독립 QA는 수행하지 않았습니다.

[결과·범위](resources/guides/tab-connections-20261026/RESULT.ko.md), [입력·게이트](resources/guides/tab-connections-20261026/input-manifest.json). 아래 기록은 당시 소스와 범위로 보존합니다.

## Historical raster ColorMap parity and SLD map binding — 2026-10-26

**DEV_VERIFIED_RASTER_COLORMAP** · 0.2.25 · 시작 d70855b / 현재 main8793f61 + 미커밋 소스. 다른 세션의 Windows 경로 수정을 보존했습니다. ramp·intervals·values·항목별 투명도·수치/NaN NoData와 원본 값 조회, 범례의 유형별 배치·투명 X 기호를 구현했습니다. 실제 SLD 지도 요청의 연결 식별자 누락·종료 시 미취소도 수정했습니다.

최종 실제 HTTP217/217 PASS(지도59·범례24·조회134), 그림 크기·투명 RGB 포함 원본 RGB/알파 차이0입니다. 실제 Admin 새20 + 기존 범례18 PASS/pageerror0, 지도5쌍·범례5쌍·조회3쌍과 기존 범례4쌍 동일, 밝음/어둠 표시를 확인했습니다. 브라우저에서 발견한 범위 밖 투명 RGB 차이도 추가24조건으로 재현·수정했습니다. 기존 Native251·스타일48·범례29·예외2, 샘플242·JAR288·이전 정본46개 SHA를 보존했습니다.

전체 Rust Debug/Release 고유각1122 PASS/28 ignored 뒤 마지막 변경의 Render/WMS/Server 각426/8 ignored를 갱신했습니다(중복 합산 없음). 최종 Clippy/fmt/Native Release, Admin317/ESLint/production·TypeScript PASS입니다. 실제 소스·바이너리·번들 지문과 재사용 범위는 정본에 기록했습니다. 25개 언어 출시 원고 갱신, 소유 격리 런타임·브라우저 종료·전용 포트 해제입니다. 패키지·설치 시험·운영 배포·독립 QA·커밋/푸시는 수행하지 않았으며 전체 WMS/모든 스타일 동등성 합격이 아닙니다.

[결과·제한](resources/guides/raster-colormap-20261024/RESULT.ko.md), [입력·게이트](resources/guides/raster-colormap-20261024/input-manifest.json), [checkpoint](resources/guides/raster-colormap-20261024/checkpoint.json). 아래 범례 기록의 9ad7aa4+미커밋 표현은 당시 검증 시점이며 해당 변경은 d70855b에 포함됐습니다.

## Historical WMS legend layout and Admin request isolation — 2026-10-24

**DEV_VERIFIED_LEGEND_PARITY** · 0.2.25 · main `9ad7aa4` + 미커밋 변경. 범례14종과 확장15조건을 수정해 최종 실제 HTTP29/29의 크기·원본 RGB·알파 차이0, 미등록 스타일2건과 기존 스타일 계약48 PASS입니다. 기호/행/Rule Title·글꼴, RULE/SCALE, 투명도·빈 행, 래스터 색상표·기본 아이콘을 맞췄고 서버 범례 안티앨리어싱 기본값도 수정했습니다.

실제 Admin 두 연결18건 PASS, 기본·접두사 원본 SLD·수정 스타일·상세 범례4쌍 RGB/알파 차이0, 밝은/어두운 표시를 확인했습니다. 이전 응답·에러 혼입을 막고 재시도를 제공하며 GeoServer 첫 임시 스타일 PUT400과 접두사 SLD 검증 거부도 수정했습니다. 기존 Native251/251을 현재 실행 파일에서 갱신했고, 비동기11·래스터 브라우저4쌍은 관련 입력/근거 SHA로 재사용했습니다.

전체 Native Debug/Release 각1119 PASS/28 ignored 후 영향 범위 Style34·WMS67·Server267을 프로파일별로 갱신했습니다. Clippy/fmt/Native Release, Admin317/ESLint/production·TypeScript PASS입니다. 원본242·JAR288·동일 폰트·기존 근거51개 SHA 보존, 소유 프로세스/브라우저 종료입니다. 패키지·설치 시험·운영 배포·독립 QA는 수행하지 않았습니다. 전체 WMS/모든 폰트 계약의 합격 주장은 아닙니다.

[결과·범위](resources/guides/legend-parity-20261024/RESULT.ko.md), [입력·재사용](resources/guides/legend-parity-20261024/input-manifest.json), [checkpoint](resources/guides/legend-parity-20261024/checkpoint.json). 아래 기록은 당시 소스와 검증 범위로 보존합니다.

## Historical WMS style identity and positive raster — 2026-10-24

**DEV_VERIFIED_STYLE_RESOLUTION** · 0.2.25 · main `0fe5c16` + 미커밋 변경. 시작446cf5a 이후 다른 세션의 릴리스 메타데이터를 보존했습니다. 기본 작업 공간을 가져와 외부 WMS 이름의 기본/전역/로컬 해석을 맞추고, 레이어·그룹에 저장된 스타일 참조는 재해석하지 않도록 분리했습니다. 그룹 전역 참조가 바뀌는 실제 지도26,761픽셀 회귀도 재현·수정했습니다. Admin에 기존 패턴의 레이어 범위 이동을 추가했습니다.

실제 스타일 계약48 PASS(지도 RGB·알파/조회 의미/범례 주 색상·예외), DEM/RGB 실제 표시·값 조회4쌍 일치, 최종 Native251/251 보존·비동기11 PASS·pageerror0입니다. **범례14종의 크기·기호·글꼴 픽셀 배치는 여전히 다르며 전체 범례 이미지 동등성을 주장하지 않습니다.** Native 전체 Debug/Release 각1116 PASS/28ignored 이후 Catalog각24·최종WMS/Server각333/8ignored를 갱신했습니다(중복 합산 없음). Clippy/fmt/Native Release build, Admin316/lint/최종productionbuild·TypeScript PASS입니다.

원본·Native샘플242개·참조JAR288개 SHA 보존, 유효 참조 원문 재사용, 소유 런타임·브라우저 종료와 전용 포트 해제를 확인했습니다. 패키지·설치 시험·운영 배포·커밋/푸시 없음, 독립QA/전체WMS 합격 아님. [결과·제한](resources/guides/style-scope-20261024/RESULT.ko.md), [입력·재사용](resources/guides/style-scope-20261024/input-manifest.json), [checkpoint](resources/guides/style-scope-20261024/checkpoint.json). 아래 기록은 당시 소스·범위로 보존합니다.

## Historical Admin map interaction and response isolation — 2026-10-24

**DEV_BROWSER_VERIFIED** · 0.2.24 · baseline main `c5a5d123966294203280f701deb04afd43fbeded` + 미커밋 변경. 실제 조회·카탈로그 응답 역전 2건을 재현하고 최신 요청/연결 확인·취소·이전 bitmap 제거·쿠키/요청 연결 불일치 409를 구현했습니다. 워크스페이스 스타일도 명시해 두 연결의 대상을 일치시켰습니다.

최종 Admin build/TypeScript·전체 lint 및 변경 lint PASS, 고유 단위316 PASS. 실제 두 연결의 기본/확대/이동/점선/스타일/1100px 지도6쌍 RGB·알파 차이0 + 조회6쌍 의미 일치입니다. 최종 비동기8건·추가 두 탭/이미지 역전/오류3건 PASS, pageerror0. 추가 빈 래스터 화면 비교4쌍은 양성 콘텐츠 검증으로 세지 않습니다. 현재 Native 실행 파일로 HTTP259개를 갱신해 제품251/251 및 기존251/251 보존을 확인했습니다. Rust 소스·폰트와 샘플242개·참조 JAR288개 해시를 확인하고 유효한 기존 근거를 재사용했습니다.

소유 격리 런타임·브라우저 종료 및 포트 해제 확인. 운영 데이터·기존 변경·증거 보존, 패키지·설치 시험·운영 배포·커밋/푸시 없음. 독립 QA/전체 GeoServer 기능 합격이 아닙니다. [결과·범위](resources/guides/map-ui-isolation-20261024/RESULT.ko.md), [입력·재사용](resources/guides/map-ui-isolation-20261024/input-manifest.json), [checkpoint](resources/guides/map-ui-isolation-20261024/checkpoint.json). 아래 기록은 당시 소스와 범위로 보존합니다.

## Historical sample map remainder parity — 2026-10-24

**SCOPED_MAP_PARITY_VERIFIED** · 0.2.23 · main `613f60d40290d7c6fac6aae3e9cfc69db06caeeb` + 미커밋 변경, candidate31. 이전 미완료 17건을 모두 해결했습니다. 고정 지도33/33·확장 지도108/108의 보이는 원본 RGB/알파 차이0, 유효 GetFeatureInfo110/110 의미 일치, 제품 유효251/251 및 기존 성공234/234 보존입니다. `--product-strict --preservation-strict` 종료0입니다. 양쪽 투영 거부8건·환경 대조33건과 숨은 투명 RGB 차이10건을 별도로 보존하며 전체 RGBA 바이트 동일성으로 확대하지 않습니다.

읽기 crop·float Warp 타일, 배율·세계 조회·역 affine 작은 도형, 조건부 도시 기호·표시 공간, 라벨 충돌/후광/FreeType 줄 간격, 순환 선의 잘린 조각 이음과 짧은 선분의 화면 변환을 수정했습니다. 최종 Release HTTP259개를 갱신했습니다. 영향 범위 고유 Debug/Release 각각452 PASS·기존8 ignored: 현재 Render88/WMS64/Server266 + 입력 불변 Style34 재사용. Clippy all-targets·fmt·Native Release build PASS, 래스터 경계483셀 포함. 원본·복사·pristine 샘플242파일과 원본 GeoServer288 JAR SHA 보존, 예상 밖 데이터 변경0, 소유 격리 프로세스·터널 종료입니다.

Admin/브라우저·설치/패키지·운영 배포·커밋/푸시는 이번 작업에서 실행하지 않았습니다. 지원25언어 다음 판 노트를 갱신했습니다. [결과·범위](resources/guides/map-remainder-20261023/RESULT.ko.md), [입력·검사 SHA](resources/guides/map-remainder-20261023/input-manifest.json), [checkpoint](resources/guides/map-remainder-20261023/checkpoint.json). 아래의 17개 미완료·0.2.22 표현은 당시 검증 시점의 기록으로 보존합니다.

## Historical header dropdown layering — 2026-10-23

**DEV_BROWSER_VERIFIED** · main `9049526` + 미커밋 변경. 상단 메뉴 잘림·본문 뒤 겹침과 모바일 연결·공지 메뉴의 화면 밖 배치를 수정했습니다. 실제 샘플 지도 위 1600/1100/390px·양 테마 16건, 원래 잘림 재현, 연결 관리 이동, Esc/바깥 클릭, pageerror 0을 확인했습니다. Admin 단위 고유 310 PASS(샌드박스 rename 실패 13건만 재개), 전체 lint 및 변경 파일 lint, 최종 production build/TypeScript PASS. Native·기존 지도 검증은 변경하지 않았고 GeoServer 동등성 미완료 17개 상태는 유지합니다. 운영 배포·패키지·설치 시험 없음. [근거와 제한](resources/guides/header-dropdown-20261023/RESULT.ko.md).

## Historical 0.2.22 map interaction gate — 2026-10-23

**INTERACTION_VERIFIED_PARITY_OPEN** · 0.2.22 · main `9049526bf440d113571c5b8e809394bdf8b5e8a0` + 미커밋 수정, candidate16. 고정 지도 33/33과 유효 조회 110/110이 일치합니다. 확장 지도는 91/108로 **17개 미완료**이며 전체 GeoServer 동등성 게이트는 실패입니다. 제품 유효 234/251, 기존 성공 보존 234/234, `--product-strict` 종료 1 / `--preservation-strict` 종료 0입니다. 양쪽 투영 예외 8개와 TIFF IFD가 다른 이전 환경 대조를 성공 수와 분리합니다.

실제 Admin 두 연결의 국가·점선·Arc_Sample 30개 조작, 지도 12쌍 RGB·알파 0, 조회 3쌍 의미 일치, pageerror 0을 최종 실행 파일에서 확인했습니다. 두 단계 래스터 여백·WarpGrid 범위·확대 분기, 조회 캔버스의 작은 형상·pure stroke·날짜변경선, 폴리곤 라벨 묶음·여러 줄 기준선을 수정했습니다. Arc/Img 확대는 일치하고 DEM·라벨 차이는 줄었으나 Pk 확대 등 잔여 차이는 해결로 표시하지 않습니다.

Rust 영향 범위 Debug/Release 각 고유 470 PASS·기존 8 ignored, Clippy/fmt·Native Release build PASS. 최종 WMS/Server325를 갱신하고 입력 SHA가 같은 상위145개를 재사용했습니다. Admin 기존 standalone의 기능 검증 재사용이며 버전 메타데이터 차이를 기록했습니다. 원본·Native 복사·pristine 샘플242개 SHA 보존, 소유 runtime/브라우저 종료, 패키지·설치 시험·운영 배포·커밋/푸시 없음. [상세 결과·미완료 목록](resources/guides/map-interaction-20261023/RESULT.ko.md), [입력과 검사 SHA](resources/guides/map-interaction-20261023/input-manifest.json), [재개 checkpoint](resources/guides/map-interaction-20261023/checkpoint.json). 아래 기록은 당시 범위로 보존합니다.

## Historical 0.2.11 recovery set management — 2026-10-17

**DEV_VERIFIED_RECOVERY_SET** · baseline main `86e8ada` + 현재 미커밋 입력. 실제 백업 SHA·version3 명세 원문 SHA·카탈로그/대상/DB 식별자를 세트로 묶고 DB 밖 Native anchor로 신뢰를 고정합니다. 복원 확인/CAS/audit를 같은 트랜잭션에 기록하며 확인 없는 전환·잘못된 조합·복원 환경 재capture·검증 후 anchor 변경의 재개를 차단합니다. Admin 단계 안내·로컬 파일 해시·진행 재조회와 운영자 migration을 추가했습니다.

Rust Debug/Release 고유각1010 PASS·28 ignored, 최종 범위27 재검증/전체 Clippy/fmt/Native Release build PASS. Admin고유268·전체 lint/production build/TypeScript PASS. 실제 전용 Server/Admin/PostGIS·두 브라우저에서 일관/데이터·결과·카탈로그 불일치 SQL 복원·응답 유실·COMMIT 전 프로세스 종료·동시 재개·옛 요청·anchor 변경·양 테마/390px 포함 고유12 PASS. 성공 범위 재사용과 실패 재개는 정본에 기록합니다.

[결과와 제한](resources/guides/recovery-set-20261017/RESULT.ko.md), [운영 계약](resources/guides/recovery-set-20261017/PROTOCOL.ko.md), [checkpoint](resources/guides/recovery-set-20261017/checkpoint.json)가 현재 근거입니다. 단일 Native/명시 연결·외부 신뢰 기준·전체 작성자 중단 계약이며 Server가 외부 복원 실행을 자동 증명하지 않습니다. 기존 근거·원본 fixture/실제 백업·운영 데이터를 보존하고 소유 runtime4개를 종료했습니다. 미커밋 DEV 입력이며 독립 QA/설치/출시 합격이 아닙니다. 설치 패키지는 사용자 담당입니다.

이전 coverage 구현은 `dae43ee`, 근거는 `86e8ada`에 포함됐습니다. 아래 당시 미커밋 표현은 검증 시점의 기록입니다.

## Historical 0.2.11 recovery target coverage — 2026-10-17

**DEV_VERIFIED_RECOVERY_TARGET_COVERAGE** · 기준 main `6dd4e05` + 현재 미커밋 입력. WFS 피처 리소스와 등록 대상 대조, version3 카탈로그/연결 지문, 공유 async gate/HTTP 단절 후 COMMIT 임대로 누락·연결·점검 후 카탈로그 변경의 재개를 차단합니다. Admin에 원인·조치·대상 매핑을 표시합니다. 지도 Layer가 없어도 WFS에 남는 피처를 보호합니다.

Rust 고유 Debug/Release각1008 PASS·28 ignored, 전체/범위별 Clippy·최종 Native build/fmt PASS. lint-only 함수 분리 뒤 최종 Debug복구7개와 실제 최종산출물12사례로 갱신했습니다. Admin고유266·전체lint·production build/TypeScript PASS/재사용. 최소 역할·타 계정·누락/별칭·카탈로그/연결 변경·두 브라우저 재개200/409·실제SQL대기 중 발행/HTTPabort·한글/명세export/양테마390px를 검증했습니다.

[결과·정확한 재사용](resources/guides/recovery-coverage-20261017/RESULT.ko.md), [계약](resources/guides/recovery-coverage-20261017/PROTOCOL.ko.md), [checkpoint](resources/guides/recovery-coverage-20261017/checkpoint.json)가 정본입니다. Native `ce655bad6857…` · Admin `HBtQtgHZw214P9_0xloK3`. 원본피처1/결과0·활성잠금0·소유4개포트 종료, 기존6831산출물/266원본근거 보존. version2의 기존 결과를 version3 카탈로그 보호의 합격으로 바꾸지 않습니다.

단일 Native·명시 PostGIS 연결 계약입니다. 복수 연결/미지원 backend·직접 SQL·동기 임베딩API/다중노드·대형/물리/PITR·고객IdP·전체언어/접근성·독립QA/설치/출시를 인증하지 않습니다. 새 소스는 미커밋이며 설치 패키지는 사용자 담당입니다. 아래 0.2.10의 미커밋/버전 유지 표기는 검증 당시 기록입니다. 그 구현은 e4c7c18, 근거는6dd4e05에 커밋됐으며 현재 설치 자산의 합격으로 확대하지 않습니다.

## Historical 0.2.10 restore consistency — 2026-10-17

기준 main `2c40677` + 현재 미커밋 입력은 **DEV_VERIFIED_RESTORE_CONSISTENCY**입니다. 버전0.2.10 유지. version2 레코드 텍스트 지문으로 M 측정값도 보존하는 등록 대상·스키마·전체 행/결과·소유 시퀀스 명세와 외부 SHA256을 비교하고 verify/resume 때 다시 검사합니다. 불일치면 needs_verification으로 닫고 Admin에 원인·대상·조치를 표시합니다. 운영자 migration/대상 등록과 모든 작성자 중단이 필수이며 런타임 DDL은 없습니다.

Rust Debug/Release 고유1003각·ignored28각, 전체 Clippy와 변경 PostGIS 최종 D/R28/Clippy·Native build PASS. Admin265·전체/변경 lint·최종 운영 build/TypeScript PASS. 최소 권한 실제 Server/Admin/PostGIS·독립 Chromium2개로 업무15+UI2 PASS: 일관/불일치/M만 변경한 실제 복원·중단·동시 재개200/409·응답 유실·권한 취소/복구·재개 직전 변경 재검사·한도·한글 안내/양테마/390px/키보드. Native `2526c26e…`, Admin `AAuZewU8N5ouOaYkn_AvI`와 전체 파일 manifest에 연결합니다.

[정확한 결과·실패·제한](resources/guides/restore-consistency-20261017/RESULT.ko.md), [계약](resources/guides/restore-consistency-20261017/PROTOCOL.ko.md), [checkpoint](resources/guides/restore-consistency-20261017/checkpoint.json)가 현재 정본입니다. 이전7445산출물/129원본 근거 보존·소유4포트 종료. 초기 자체 Admin 출력 EBUSY 정리로 불완전한 초기 권한 근거는 역사 자료로 남기고 최종 산출물에서 재검증했습니다. 이전 지문의 M 누락을 확인해 그 단계의16사례는 역사 자료로 보존하고 새 exact 클러스터·백업에서 최종17사례를 확보했습니다. Admin 빌드와 영향 없는 자동 검증은 해시/소스 차이로 재사용했습니다.

등록 최대32테이블·각100000행/16MiB·명세256KiB의 논리 점검입니다. 미등록 객체·큰 DB·트리거/함수 구현·물리/PITR/다중 노드·고객 IdP·전체 접근성·독립 QA/설치/출시를 인증하지 않습니다. 미커밋 소스는 READY_FOR_QA가 아닙니다. 아래0.1.3/0.2.9 등의 당시 소스/산출물 기록을 현재 릴리스의 합격으로 해석하지 않습니다. 운영 데이터·기존 변경·설치 자산을 보존했고 설치 패키지는 사용자 담당입니다.

## Historical 0.2.9 recovery maintenance — 2026-10-16

기준 main `d7c415ff6fa8c65ef6ac704d13e003b4350a5275` + 이번 미커밋 소스는 **DEV_VERIFIED_RECOVERY_MAINTENANCE**입니다. 당시 검증 판 번호는 0.2.9입니다. 구현은 4ec179c에 커밋되었으며 아래 미커밋 표기는 검증 당시 기록입니다. 이전 0.2.8 표기는 당시 검증 입력을 뜻하며 구현은 `3115940`, 기존 근거는 `d7c415f`에 포함됐습니다. 과거 블록의 당시 미커밋/버전 유지 표현을 현재 배포 상태로 해석하지 않습니다.

PostGIS 영속 유지보수 상태·공유/배타 행 잠금·revision CAS로 진행 중 저장의 완료/롤백 뒤 쓰기를 차단하고 세대 전환 → 외부 설정 재시작 → 점검 → 명시적 재개를 연결했습니다. 상태/감사 기록은 같은 트랜잭션이며 실패 요청의 자동 재실행은 없습니다. Admin 제어는 관리자와 계정/전체 연결/레이어/revision의 서명 binding을 요구합니다. 차단된 본인 초안의 원본·요청·현재 값을 비교하고, 선택한 변경만 이전 의도를 보존한 새 요청으로 준비합니다. 재검토 후의 동시 수정은 기존 WFS 잠금/비교로 충돌 처리합니다.

Rust Debug/Release 각각 고유1,001 PASS·28 ignored(유효한 나머지720 + 최종 PostGIS26/Server255), 전체 all-targets/all-features Clippy/fmt·Native Release build PASS. Admin 고유263 PASS·전체/변경 lint·최종 production build/TypeScript PASS. 실제 전용 Server/Admin/PostGIS·독립 Chromium 2개·관리자2계정/편집자/조회 계정으로 업무12+추가UI2 사례 PASS. 처음13개는 이전 전체 Admin, 표시만 바꾼 마지막1개는 최종 Admin에 연결하고 역변환 해시로 기존 요청 로직의 재사용을 확인합니다.

[현재 결과/정확한 범위](resources/guides/recovery-maintenance-20261016/RESULT.ko.md), [복구 절차](resources/guides/recovery-maintenance-20261016/PROTOCOL.ko.md), [checkpoint](resources/guides/recovery-maintenance-20261016/checkpoint.json)가 이번 개발 검증의 정본입니다. 전용 DB 원본 id1 유지·4행/결과2개·활성 잠금0·소유4포트 종료, 과거 산출물/근거 보존을 확인했습니다. 모든 작성자/Native 중단과 새 외부 세대 설정은 운영 절차로 남으며 점검을 백업 무결성 인증으로 보지 않습니다. 같은 옛 외부 설정까지 함께 복원한 상황의 자동 탐지·다중 DB/노드·PITR/손상·고객 IdP·최소권한 DB 역할 수용·독립 QA·설치/출시 합격으로 확대하지 않습니다. 기존 변경·운영 데이터·버전/태그·설치 자산을 보존하며 설치 패키지 작업은 사용자 담당입니다.

## Historical 0.2.8 feature restore guard — 2026-10-16

당시 기준 main 360257a + 당시 미커밋 입력의 검증 상태는 DEV_VERIFIED_FEATURE_RESTORE_GUARD입니다. 외부 Native 설정·PostGIS·Admin/브라우저 의도에 복구 세대를 고정하고 옛/불일치 요청을 차단합니다. Admin의 본인 작업 목록과 읽기 전용 상태/결과 조회를 추가했으며, 실제 PG crash 후 durable WFS 잠금 Client가 닫힌 채 남는 결함을 제한 시간 내 재연결로 수정했습니다. SQL/COMMIT 자동 재실행은 없습니다.

Rust workspace Debug/Release 각각 distinct999 PASS·28 ignored(유효한 영향5개412 + 추가587 재사용/합산), all-targets/all-features Clippy/fmt와 최종 Native Release build PASS. Admin distinct259 PASS·전체/변경 lint·최종 production build/TypeScript PASS. 실제 격리15개 사례로 PG crash/재시작·일관/불일치 복원·과거 Admin 기록·계정 격리·세대 변경 경합·실제 blocked UI를 검증했습니다. 이전/최종 산출물과 전체 Admin BUILD_ID/파일을 보존해 정확한 단계로 연결합니다.

[현재 결과/제한](resources/guides/feature-restore-guard-20261016/RESULT.ko.md)과 checkpoint가 정본입니다. source/consistent/incomplete DB 원본 행 보존·source 전체 snapshot 불변·활성 잠금0·소유4개 프로세스/포트 종료. 복원 전에 외부 설정과 DB의 세대를 새 UUID로 바꾸고 데이터/결과를 함께 복원해야 합니다. 같은 옛 외부 설정까지 되돌린 복원의 자동 탐지·손상/PITR/다중노드·고객 IdP·독립 QA·설치/출시 합격은 주장하지 않습니다. 버전0.2.8과 설치 자산 유지, 설치 패키지 작업은 사용자 담당입니다.


## Historical 0.2.8 feature-save recovery development evidence — 2026-10-15

DEV_VERIFIED_FEATURE_SAVE_RECOVERY on `5477eac` plus source/artifact manifests. Native 적용 4개 컴포넌트 Debug/Release 각각 distinct410 PASS·21 ignored, Admin distinct255 PASS(기존250 + 신규3 + 해시 확인한 server2 재사용), 전체/변경 범위 lint·fmt·최종 Native Release 및 Admin production build/TypeScript PASS. 실패/무효화된 게이트만 재개하고 성공 결과는 입력 범위에 맞춰 재사용했습니다. [18개 실제 격리 사례와 정확한 범위](resources/guides/feature-save-recovery-20261015/RESULT.ko.md)가 현재 근거입니다. Native/Admin 모두0.2.8 새 개발 산출물이며 기존 설치/출시 자산의 합격을 뜻하지 않습니다. 버전·태그·패키지·운영 DB를 변경하지 않았습니다.

편집 DB의 결과 테이블과 기존 durable WFS 잠금 테이블/설정을 운영자가 명시적으로 준비해야 합니다. 런타임 DDL/안전하지 않은 자동 재전송은 없습니다. Admin 의도·DB 결과·데이터를 일관되게 보존해야 하며 키/결과 자동 만료는 없습니다. 준비되지 않은 DB, 다른 계정/연결/본문은 실패로 처리합니다. 설치 패키지 생성/시험은 사용자 담당입니다. 단일 Native Server·PostGIS의 프로세스 종료 경계를 검증했으며 독립 QA·PG crash/power loss·손상/백업 롤백·다중 DB/노드 qualification은 별도입니다.

## Historical 0.2.7 REST publication recovery development evidence — 2026-10-15

DEV_VERIFIED_REST_PUBLICATION_RECOVERY: baseline `54a8733` plus source hashes. Native Debug/Release 각각 253개 통과·8개 ignored, Admin 248개 distinct 사례 통과. 전체 및 변경 범위 lint, fmt, 최종 Native Release build와 Admin production build/TypeScript 통과. 최초 실패와 입력 변경 뒤 재개한 검증은 원본 로그로 보존하며, 유효한 성공 결과는 재사용했습니다. 최종 동일 Native/Admin 산출물로 격리된 실제 장애·계정·동시성 사례 13개 통과. [근거와 제한](resources/guides/rest-publication-recovery-20261015/RESULT.ko.md) 및 checkpoint가 현재 범위의 정본입니다.

이는 유효한 상태 파일과 동일 인증/연결 범위를 유지한 단일 Windows 호스트의 개발 검증입니다. 중단된 Admin 잠금은 같은 호스트에서 PID 종료가 확인될 때만 복구하고 Native 잠금은 커널 해제를 사용합니다. 알 수 없는/살아 있는/다른 호스트 잠금은 거부합니다. 4096개 영수증 한도는 자동 삭제 없이 실패합니다. 운영·다중 노드·전원 단절·상태 백업 롤백·구버전 혼용·독립 QA·서명/배포 승인으로 확대하지 않습니다. 버전 0.2.7과 기존 설치 자산은 유지했고 설치 패키지 생성/시험은 사용자 담당입니다.

## Historical 0.2.7 REST publication development evidence — 2026-10-15

DEV_VERIFIED_REST_PUBLICATION is bound to `bf3714b` plus uncommitted source hashes and newly built 0.2.7 Native/production Admin artifacts. Thirteen isolated Server/Admin/PostGIS browser scenarios, Admin 244 distinct cases, Native 250 Debug/Release cases each (8 ignored each), relevant lint/fmt and final builds/types PASS with input-scoped reuse. [Evidence](resources/guides/rest-publication-20261015/RESULT.ko.md) distinguishes first-phase retained artifacts/cases from final datastore-fingerprint follow-up and actual session expiry. Owned DB/catalog/receipts are retained and all three listeners stopped.

This qualifies the stated development workflow only: no all-REST/OGC, customer IdP, arbitrary table/CRS/backend, multi-node, process-crash/power-loss, independent QA or signed/published package acceptance. Installer generation/testing remains user-owned and is not automatically started. Historical package results do not bind to these new Native/JS bytes, nor does version equality establish that binding. No version/tag/Git/release action is part of this work unit.

## Historical 0.2.6 REST help evidence — 2026-10-15

The bounded REST help implementation is DEV_VERIFIED_REST_HELP: 171 source-matched routes, common API contracts, Markdown document, 28 selected-connection samples and 12 actual isolated browser scenarios. Admin 236 distinct unit cases, applicable lint and final production build/types pass. [Evidence and exact reuse](resources/guides/rest-help-20261015/RESULT.ko.md) distinguish earlier successful REST operations from final responsive UI verification. Owned fixture/runtimes are preserved/stopped. This does not qualify all REST endpoints, all sample/backend combinations, an installed/signed/published 0.2.6 package or independent QA; native integration reuses an explicitly identified 0.2.4 artifact. Installer generation/testing remains user-owned. No release or Git action is included.

## Historical 0.2.5 Admin edit-session recovery evidence — 2026-10-15

`483fe31` plus uncommitted source hashes has DEV_VERIFIED_EDIT_SESSION_RECOVERY [evidence](resources/guides/edit-session-recovery-20261015/RESULT.ko.md): account-separated pending/raw drafts, actual RP expiry/relogin, restored conflict/explicit resolution, scoped discard and stale-account write refusal. Final Admin unit coverage 231, ESLint, TypeScript and optimized production build pass. Ten primary cases bind to the preserved first build; six final-build cases qualify the later discard changes while unchanged primary boundaries are reused.

Current source version is 0.2.5; the integration reuses a hash-verified 0.2.4 native Server with unchanged runtime implementation. This does not qualify the 0.2.5 Server package, installed services, signed/published candidate, independent QA or final release. All owned runtimes are stopped and fixtures retained. Existing staged branding deletions/ignore edits are preserved and not accepted as release qualification by this task. Source changes are uncommitted. Installer generation/testing is user-owned and not an agent completion prerequisite. Historical 0.2.4 records below retain their original source/artifact scope.

## Historical isolated Windows installation integration — 2026-10-14

Baseline `5e3e179` / 0.2.4 plus the current service-host/installer fixes has [source/artifact-bound development evidence](resources/guides/windows-integrated-20261014/RESULT.ko.md) for actual SCM registration, restart, same-version reinstall, foreign ownership refusal, removal and file/DB preservation, with installed editing/conflict/expiry/relogin workflows. Only the changed service host is rebuilt; unchanged native/Admin and verified historical SSO records are reused. Initial ambient file catalog reads were an isolation failure with no operational writes and are excluded from success evidence; the fixed host uses an owned qa catalog. Owned runtimes are shut down and fixtures preserved.

This does not qualify MSI/NSIS UI or different-version installer migration, a signed/published package, independent QA, operational data procedures or final release acceptance. New host bytes require their own future package/signature binding. Version remains 0.2.4 and historical packages are not promoted by version equality.

## Historical SSO evidence availability — 2026-10-14

Source `7940443` retains the committed SSO fixes. [Recovery result](resources/guides/evidence-recovery-20261014/RESULT.ko.md) distinguishes original records restored by SHA-256 from new RP-expiry and screenshot evidence. Current source inputs and unchanged native artifact identities are verified against original records. The deleted Admin runtime is regenerated once with identical source inputs; recovered successful gates are reused. No release/package/signature/publication/installed-service acceptance is promoted by this recovery. Missing older DB fixtures and raw unit/build logs remain explicitly unavailable.

## Historical 0.2.4 isolated SSO checkpoint — 2026-10-14

Baseline `ef556e4` plus focused uncommitted SSO callback/logout fixes is assessed by [actual isolated IdP evidence](resources/verification/dev-01/tasks/tastedev-geo/sso-idp-20261014/RESULT.ko.md). Actual Keycloak/browser role checks, viewer write refusal, token and RP-session expiration, logout cancellation and key rotation are development verification. Admin unit/lint/production gates pass; unchanged native artifact/input hashes reuse earlier Rust verification. No version, package, signature, publication or installed service is changed.

RP-session TTL, IdP session and bearer-token expiry are independent. Local logout does not perform provider-wide logout. Native key retirement takes effect after explicit/periodic key refresh; Admin refreshes JWKS on a new signing key. Customer IdP federation/MFA, operational key procedures, independent QA and final release-candidate acceptance remain separate gates. Product evidence paths now resolve under product resources; historical logs preserve their original identities.

## Historical 0.2.4 isolated runtime checkpoint — 2026-10-14

Baseline `04bb1f3` plus uncommitted Admin atomic-edit and WFS generated-field fixes is DEV_VERIFIED_SERVER_ADMIN_POSTGIS. Twelve business scenarios pass against an owned actual PostGIS cluster through native HTTP and production Admin with two independent Chromium browsers. Applicable WFS/server Debug/Release (364 each, 8 ignored), Clippy/fmt, Admin unit coverage (228 unique with scoped reuse/resume), lint/final TypeScript, native optimized build and final Admin standalone build pass. Input and artifact identities are bound to the task checkpoint.

The earlier 0.2.3 datastore fix is already committed in `04bb1f3`. Its original evidence remains historical; current version equality does not rebind older packages to the new local edits. The initial 0.2.4 ZIP-matching native artifact was reused until the XSD fix changed Rust input, then only invalidated components were rebuilt. The final isolated Server/Admin artifacts are development outputs and have not been signed, packaged, installed or published by this task.

Existing-feature saves require WFS locking; compare/requery occurs under that lease, including explicit overwrite. Missing or contended locking does not allow an unprotected fallback. Operational backend configuration/DDL is unchanged. These guarantees do not cover external direct SQL writers or prove multi-node deployment qualification.

Evidence and retained fixtures: [runtime result](resources/verification/dev-01/tasks/tastedev-geo/server-admin-edit-20261014/RESULT.ko.md). Installed-service QA, actual IdP, official conformance, package/signature identity, operational recovery and final acceptance remain separate gates; this checkpoint does not promote their status.

## Historical 0.2.3 isolated PostGIS development checkpoint — 2026-10-13

The current uncommitted PostGIS commit guard and integration tests are DEV_VERIFIED_ISOLATED_POSTGIS. Eight actual DB scenarios pass in both configurations, store/WFS/server tests pass (388 each; explicit ignore accounting), and Clippy/fmt/optimized server build pass. The dedicated cluster has been stopped and the fixture preserved; operational data and installed services were not used.

This advances the isolated datastore/WFS-executor verification boundary only. Installed Server+Admin, actual provider authentication, official conformance, package/signature identity and final release acceptance remain independently assessed. Revision conditions or valid WFS leases are required for the tested concurrent-edit protection; Admin pre-read comparison alone is not an atomic datastore guard.

Evidence: [PostGIS result and scenario matrix](resources/verification/dev-01/tasks/tastedev-geo/postgis-edit-20261013/RESULT.ko.md). The following 0.2.2 and 0.1.3 records retain their original source/artifact identities.

## Historical 0.2.2 working-tree assessment — 2026-10-13

The Cargo/Admin version is 0.2.2, but HEAD `54d96ff` and the preserved map-printing work include changes after release-preparation commit `44b31bf`. The current development source and the existing published packages must be assessed separately.

| Gate | Current 0.2.2 state | Evidence / remaining work |
|---|---|---|
| Source inventory | RECORDED | 30 Rust crates, Admin API routes and recent feature scenarios are inventoried in the current verification task |
| Local Rust development gates | PASS | Debug/Release tests, Clippy, fmt and optimized native build are recorded with exact inputs; ignored external-fixture tests remain unexecuted |
| Local Admin gates | RECORDED | Unit tests, lint, production TypeScript/build and selected Chromium workflows have individual checkpoint records |
| Server handlers / file formats | PASS (local) | HTTP router tests cover classification, export formats, packages, JWT, WPS extraction and printing |
| Real deployment integrations | NOT VERIFIED BY THIS TASK | Exact installed Server+Admin, real PostGIS writes, external IdP, QGIS/client and physical PDF/print validation remain separate |
| Official OGC / differential / endurance | HISTORICAL ONLY | Earlier candidate-bound results are preserved; no rebinding to these newer sources or official rerun was performed |
| Packaging / signing / published identity | NOT VERIFIED BY THIS TASK | Version equality and historical logs do not establish artifact equality |
| Final release acceptance | HOLD | Local source verification does not promote the current working tree or an existing package |

Current evidence and executable follow-up scenarios: [0.2.2 result](resources/verification/dev-01/tasks/tastedev-geo/v022-scenarios-20261013/RESULT.ko.md). The current checkpoint controls development status; the table below is preserved historical evidence.

## Historical v0.1.3 readiness — original candidate bindings

Re-audited on 2026-09-21 for functional source revision
`80611105ed20de31a9fb45d413dab787aaaace5b` and current `v0.1.3` release revision
`0fed47ab71a924cd43fa3e6509f0f9bcfd810401`.

| Gate | State | Current evidence | Required next evidence |
|---|---|---|---|
| NATIVE-BUILD | PASS (local) | Signed `v0.1.3` package checkpoint is bound to `0fed47a`; aggregate SHA-256 12/12, Windows Authenticode/timestamps 3/3 and Linux SSH signatures 3/3 PASS | Preserve the current package bytes |
| OGC-CONFORMANCE | HOLD | The exact revision `8061110` candidate passes the immutable five-suite prefix: WMS 92/92 and 231/231, WFS 1.0 290/290, WFS 1.1 99/99 and WFS 2.0 183/183. Attempt 54 WMTS is preserved at 55/62 with zero skips; offline diagnosis proves ImageMosaic rendering completed and closes the authenticated-forwarder response-framing defect locally. WCS is unexecuted. | Separately authorize one new zero-state continuation: revalidate the five-suite prefix, run WMTS once, and only after 62/62 run WCS once; then independently attest the seven-suite aggregate. |
| DIFFERENTIAL-COMPATIBILITY | PASS (local) | Exact `v0.1.3` candidate passes 17/17 cases and 76/76 requests across clean unchanged-input checkpoints; runner, matrix, lockfile and comparator Git objects are identical | Independent differential component attestation |
| NATIVE-SECURITY | HOLD | Local attack/fuzz evidence and current unsafe/native-source inventory PASS; workspace unsafe count 0 | Exact-candidate independent `FFI-001` audit and component attestation |
| WINDOWS-NATIVE-RUNTIME | PASS (local) | Exact `v0.1.3` LocalService data write denial, writable cache/state, readiness, forced-failure recovery in 7,694 ms, graceful exit code 0, stop and removal PASS; no residual service/process | Independent attestation for final release evidence |
| NATIVE-ROLLOUT | PASS (local) | Exact `v0.1.3` shadow and canary advance, injected failure, automatic rollback and post-rollback reads PASS | Production traffic-controller observation and independent attestation |
| MIGRATION-BACKUP-RESTORE | PASS (local) | Exact `v0.1.3` migration, backup, separate restore and rollback PASS for 542 items; RPO 0 | Approved production-storage observation and independent attestation |
| NATIVE-SUPPLY-CHAIN | HOLD | Current SBOMs, Cargo.lock and product signatures pass locally | Complete dependency/final binding plus independent component attestation |
| REVISION-4-ENDURANCE | HOLD | Functional revision `bcc16f2` preview PASS: 86,400/86,400 seconds, 306,396 pairs, zero errors | Exact-`v0.1.3` binding and independent attestation, or an explicitly approved evidence-rebinding policy |
| FINAL-ACCEPTANCE | HOLD | Exact-candidate audit records 5 local PASS and 4 HOLD predecessor gates | All nine predecessor gates PASS, blocker/high zero and immutable bundle |
| OCI/Kubernetes/DIST profile | DEFERRED | Native-first profile is active | Explicit profile expansion before container or distributed qualification |

## Blocking inputs

Attempt 50 is preserved and must not be resumed. Its WFS 2.0 cardinality expanded from the contracted
183 tests to 926 because the exact-seven orchestrator supplied the combined service catalog to the
WFS 2.0 ETS. The injected ETS JAR was byte-identical to the earlier 183/183 execution. ADR 0581 now
pins the focused 64-file catalog and separates WFS 2.0 data/history/cache/state from the combined
runtime. The correction is qualification-only, so it does not invalidate the already-built candidate;
no new official run has been performed.

Attempt 51 reused the unchanged candidate and validated the separated fixture construction through
database readiness. It stopped in the focused WFS preflight because that profile still inherited the
combined WMS cardinality assertion. No official suite was invoked. The assertion is now scoped only
to `final7`, with a regression test that retains the focused WFS transaction checks. Attempt 51 is
preserved and non-resumable.

The former seven-suite-only runner was the remaining repetition mechanism. It accepted a reusable
prefix only when the preserved failure checkpoint is non-resumable, the completed IDs are an exact
ordered prefix, source and candidate identities match, and every manifest/cardinality/report digest
passes the current policy. Attempt 50's four-suite prefix passed this check for Attempt 52, which
executed WFS 2.0 and stopped. The subsequent application correction invalidates reuse for a new
binary; the mechanism remains tested but is not the current execution path.

Attempt 52 consumed the approved suffix execution once. It revalidated and imported the four-suite
prefix, passed all zero-state and authenticated admission gates, then stopped at WFS 2.0 with
182/183 and zero skips. WMTS and WCS did not run. The one failure was a product defect: authorization
resource discovery translated a valid-shaped expired lock token into HTTP 400 before the WFS
executor could return HTTP 403 `LockHasExpired`. ADR 0583 corrects that translation and the exact
released/foreign-token regression passes in Debug and Release. Attempt 52 remains immutable and
non-resumable. Because Rust source changed, its candidate cannot be reused for another official run.

The post-remediation rebinding assessment confirms that `Cargo.lock` is unchanged but the application
source tree and `tastegeo-server` source blob differ from the Attempt 50 candidate. Under the exact
source/binary policy, dependency equality is insufficient: importing the old four-suite prefix into
a new candidate aggregate would splice evidence across binaries. ADR 0584 therefore retains those
four results only as historical evidence. The next authorized operation must be a guarded build only;
official execution remains a later, separately approved complete seven-suite confirmation.

The guarded builder's former fixed output path is also closed as an admission risk. ADR 0585 derives
each candidate directory from the complete source revision and records that relative path in the
binding. Before the approved build, the preserved Attempt 50/52 candidate remained untouched and the
new revision's output was confirmed zero-state. Static contract and self-tests passed.

That guarded build has now run exactly once for source revision `8061110`. Binary, source tree,
Cargo.lock and build-log digests independently match its source-bound binding, the source remained
unchanged and the worktree stayed clean. The build did not invoke any official suite. OGC remains
HOLD until the exact candidate passes zero-state live admission and all seven official suites once.

The aggregate differential matrix passes from one clean source/digest-bound candidate. Independent
verification of its component evidence remains a later signing-stage boundary.
Historical binding context: the exact OGC binding assessment rehashed the preserved seven-suite, WFS zero-skip and WMTS zero-skip
evidence and rejects all three for exact-candidate rebinding: their binary identities differ from the
signed v0.1.3 binary, and the WFS/WMTS dependency lock differs as well. Attempt 50 later completed
four suites for its then-current binary. Attempt 52 consumed the three-suite continuation but exposed
an application defect, so ADR 0584 now requires a new build followed by a later complete seven-suite
confirmation.
The authorized Attempt 40 subsequently stopped during data preparation: the correct two-dimension
manifest was the sole 228th file, but the initializer expected the pristine 227-file count. PostGIS,
authenticated preflight and official suites did not start. Attempt 40 is preserved and non-resumable;
the corrected contract requires separate authorization for zero-state Attempt 41.

Attempt 41 then consumed its single authorization and stopped at catalog admission. No official suite
ran. The missing CITE `sf` publication profile is now tracked, digest-bound and verified against the
real catalog importer. Attempts 40 and 41 remain immutable; Attempt 42 requires separate approval.

Attempt 42 consumed that approval and advanced through catalog, applicability, harness and prebuilt
candidate admission. It stopped before Docker Compose on an obsolete parent-directory `.env` lookup.
No container, volume, authenticated preflight or official suite was created or run. The launcher now
uses the repository-root contract; Attempts 40 through 42 remain immutable and Attempt 43 requires
separate approval.

Attempt 43 passed fixture, PostGIS and authenticated preflight and completed WMS 1.1 at 63/63 with
zero failures/skips. The 25-test deficit came from a combined-fixture database mismatch: `cdf/cgf`
were present in the data directory but their fourteen relations were absent from the only PostGIS
connection TasteGeo is allowed to use. The pinned WFS 1.0 SQL is now digest-bound, materialized into
the attempt-local combined database and verified before admission. Since Rust compilation inputs were
unchanged at that point, the existing exact-v0.1.3 binary was reused for Attempt 44 after digest
verification.

Attempt 44 then passed combined fixture creation, fourteen-table inventory verification and database
readiness, but failed the invalid-feature authenticated preflight before any official suite ran. The
transaction authorization correction is included in the new source-bound candidate built exactly
once for Attempt 45. Attempt 45 stopped earlier, during catalog admission, because its one-shot
orchestrator restored an absent `CARGO_TARGET_DIR` as an empty process value. No fixture, authenticated
preflight or official suite ran. The preserved candidate build remains valid; application recompilation
is not required. Attempt 45 is non-resumable, and a corrected zero-state Attempt 46 requires separate
authorization.

Attempt 46 reused that candidate without rebuilding and passed catalog/harness preparation, but the
admission helper rejected Cargo's Windows hard-link executable before copying it into the attempt.
The source-bound binding and binary digest remained valid; no fixture or official suite ran. The
admission correction permits only this digest-bound hard-link source and still requires a detached,
byte-identical regular-file destination. Attempt 46 remains non-resumable and Attempt 47 requires
separate authorization.

Attempt 47 consumed that authorization and reused the verified candidate without rebuilding. It
passed candidate admission, fixture startup, connectivity, database readiness and combined inventory,
then failed the first WFS 2.0 authenticated invalid-feature preflight with
`OperationNotSupported`; no official suite ran. The production `CatalogOwsHandler` was bypassing its
WFS child's authorization resource resolver even though it delegated execution. Composite
authorization delegation and an exact bootstrapped HTTP regression now pass all local Rust Debug,
doc and Clippy gates. This Rust change invalidates the preserved candidate. Attempt 47 remains
non-resumable; a new source-bound optimized candidate and zero-state Attempt 48 require separate
exactly-once authorization.

Attempt 48 built that candidate exactly once and passed its then-current authenticated preflight. The
pinned official WMS 1.1 suite itself passed 92/92 with zero failures and zero skips, but the wrapper
still required the 88 tests from the former 19-layer fixture and therefore stopped without running
the remaining six suites. The current full-applicability catalog intentionally advertises 21 layers,
22 style occurrences, six unique styles and eight SRS values. Formula-bound fixed totals are now 92
for WMS 1.1 and 231 for WMS 1.3, with exact equality and zero-skip enforcement retained. This is a
qualification-policy-only correction initially left the source-bound `327251f` candidate reusable.
Later complete live capability admission found a separate application defect before any official
suite was invoked: multiple catalog stores sharing one actual PostGIS database were represented by
different backend pointers, so the combined router withheld WFS 2.0.2 `Transaction`. The assembly
fix shares a backend only when both the secret reference and native schema are identical and leaves
all other combinations fail-closed. That Rust change invalidates the Attempt 48 candidate.

The repeated late discovery boundary is now closed: authenticated preflight compares live WMS
1.1 and 1.3 capabilities with the exact catalog inventory before TEAM Engine is invoked. The runner
uses that same policy as its only WMS cardinality source and binds the policy digest into a successful
candidate-set manifest. It additionally requires WFS 1.0/1.1/2.0.2 operation and feature
inventories, WFS transaction/locking/stored-query operations, WMTS dimensions and limits, and all
five WCS 1.0 coverage identifiers. The current-source live diagnostic passes seven capability
observations, authenticated forwarding and lock/history/PostGIS binding with official-suite
invocation count zero. No new numbered attempt is created for diagnosis. The next official execution
is one final confirmation only after a clean revision, one source-bound candidate and a repeat PASS
from that exact binary.

The separately authorized final confirmation ran exactly once as Attempt 49. WMS 1.1 passed 92/92
and WMS 1.3 passed 231/231. WFS 1.0 then stopped the ordered set at 273/290 (14 direct failures,
three inherited failures, zero skips), so WFS 1.1, WFS 2.0, WMTS 1.0 and WCS 1.0 were not invoked.
No retry occurred; its filesystem fixture, manifests and sanitized logs are preserved. A final
Docker inventory found no matching container or volume, so runtime-resource preservation is not
claimed. Offline diagnosis isolated legacy schema
generation: WFS 1.0 exposed GML 3-only Curve/Surface property types through the default schema
wrapper and emitted `xsi:nil` for optional properties whose CDF schema is not nillable. The current
source maps those geometry hints to GML 2 property types and omits optional legacy nulls while
retaining WFS 2.0 nillable output. Local Debug, Clippy and Release validation passes. This source
change invalidates the Attempt 49 candidate; the OGC gate remains HOLD until a new clean candidate
passes the full ordered set under a separate authorization.

The `FUZZ-002` execution portion passes on the isolated Ubuntu host for the functional
release revision. Its downloaded immutable bundle passes local member-digest and repository verifier
checks, but remains `release_evidence=false` until the final independent signing stage. GitHub Actions
was not used.
The DIFF-016 executor is standalone and
bounded; its corrected diagnostic passes for
both reference and candidate after restoring the deployed extension's explicit probe-header contract.
Its clean source/digest-bound four-request replay also passes. Environment readiness is checked by
`tools/test-release-environment-preflight.ps1`; both connectivity probes now PASS. A missing or
invalid setting remains reported by name only. `docs/release.env.example` is the value-free canonical name
template and is not environment evidence. The independent OGC signer must remain undispatched until a completed, secret-free execution
statement and approved trust root exist. Revision 4 Attempt 2 is complete and must not be restarted,
resumed or duplicated. Its Linux preview result remains `release_evidence=false` and therefore does
not close independent attestation or production release gates.

The local `v0.1.3` release directory passes all 12 aggregate digest checks. The Windows executable,
MSI and NSIS installer each have a valid GXSOFT Authenticode signature and timestamp; the Linux
tar.gz, DEB and AppImage each pass the configured SSH Ed25519 detached-signature verification. The
local product checkpoint records `published-and-promoted`, but remote GitHub state was not rechecked
on 2026-09-19 because CLI authentication was intentionally deferred. These package results do not
replace independent component attestation or production qualification.

The exact `v0.1.3` Windows Service qualification now passes locally under LocalService. Its protected
data ACL denies the explicit write probe with exit code 73 and no target file, cache and state remain
writable, readiness recovers after a forced child failure, the final application exit code is 0, and
service removal leaves no residual service or candidate process. This closes the local
`WINDOWS-NATIVE-RUNTIME` observation only; the evidence is still `release_evidence=false` and does
not replace independent attestation.

The same exact `v0.1.3` binary also passes the bounded local shadow/canary/automatic-rollback and
migration/backup/independent-restore/rollback rehearsals. These close the two local observations but
do not claim production traffic-controller or approved-storage evidence. Both records remain
`release_evidence=false`.

The shared release-tool root is restored to manifest version 1.0.31. All 34 members pass digest
verification and the orchestration contract passes. `FINAL_ACCEPTANCE_REPORT.md` must not be created
in the current state.

The canonical feature inventory passes structural coverage for 17 feature groups, 28 workspace
crates, and all 17 compatibility cases. All feature release states remain HOLD, so this source
inventory does not promote any of the ten release gates.

The source-bound `8061110` candidate has now passed the first five suites of its exact ordered OGC
run: WMS 1.1 92/92, WMS 1.3 231/231, WFS 1.0 290/290, WFS 1.1 99/99 and WFS 2.0 183/183, all
with zero failures and zero skips. WMTS stopped before TEAM Engine because an authenticated runner
binding retained the focused WFS data directory instead of the explicit combined WMTS directory;
WCS was not invoked. ADR 0586 closes this orchestration-only defect, and the candidate binary remains
valid. The OGC gate is still HOLD until the exact five-suite prefix is independently revalidated and
the same binary passes WMTS 62/62 and WCS 80/80 in one separately authorized continuation. The
five-suite prefix now passes the local fail-closed validate-only gate with no build or official
execution. No
automatic retry, GitHub operation, signing, deployment or Revision 4 execution followed the failure.

Attempt 54 then revalidated that immutable five-suite prefix and executed WMTS once against the same
candidate. WMTS reported 62 total / 55 pass / 2 direct fail / 5 inherited fail / 0 skip and WCS was
not invoked. The exact ImageMosaic request completes offline in under five seconds and produces the same
valid 262,488-byte PNG preserved in the attempt cache. The failure was downstream response framing:
the authenticated forwarder removed `Content-Length` without selecting explicit chunked framing.
ADR 0587 preserves known bounded lengths, uses chunked transfer for unknown lengths and validates the
copied byte count. Its in-memory and real loopback regressions pass. Attempt 54 remains immutable and
failed; the local correction is not official conformance evidence. A separately authorized
zero-state continuation may run only WMTS and then the still-unrun WCS with the unchanged candidate.

Reference identity intake is structurally fail-closed for bounded source/version/authentication
inputs. The reference connectivity observation passes, but PostGIS and full differential external
observations have not been promoted.
