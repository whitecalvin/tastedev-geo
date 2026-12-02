<!-- BEGIN CURRENT ROADMAP EXECUTION -->
> 2026-12-02 정정: 아래 2026-11-11 감사가 미구현으로 남긴 네 항목(번역 누락, GeoTIFF 회전 · 사용자 정의 CRS · 팔레트, 로컬 래스터 원본 교체 시 이전 스키마 보호, 빈 레이어 경계 가져오기)은 v0.3.0(`b4764186`)에 구현되어 있다. 당시 기록은 그대로 둔다.
>
> 2026-11-11 잔여 기록 감사 종료: 현재0.3.0 소스와 기존43개 finding/검증 근거를 대조했다. 실제 미구현이 남은 기존 항목은 C-I18N-COVERAGE(번역 누락), B-RASTER-METADATA-RESAMPLING-PROFILES(회전/사용자 정의 CRS/팔레트), D-RASTER-SOURCE-LIFECYCLE(로컬 원본 교체 시 이전 schema 보호), C-LOCAL-VECTOR-ADMIN-WORKFLOW(빈 레이어 역전 bounds import)의4개다. 로컬 벡터 쓰기·묶음 복구의 오래된 미구현 설명은 후속 구현/근거로 정정했고, 기존 프로필 검증 부족8개는 미구현으로 세지 않는다. 직전 요청3항목 완료는 유지한다. 제품 코드·원래 ID/완료 조건·데이터·과거 근거 보존, 구현·패키지·설치·운영 배포·버전·태그·커푸 없음. 정본 resources/verification/roadmap-residual-audit-20261111/RESULT.ko.md. 감사만 종료하며 자동으로 다음 작업을 시작하지 않는다.
<!-- END CURRENT ROADMAP EXECUTION -->

<!-- BEGIN HISTORICAL THREE GAPS EXECUTION 20261111 -->
> 2026-11-11: 지정된 기존 미구현 D-MULTI-BACKEND-EDIT-RECOVERY · B-RASTER-WINDOW-IO-PROFILES · E-COG-SETTINGS-AUTH-PROFILES의 구현·범위 한정 개발 검증을 완료하고 종료했다. 실제 두 PostGIS DB의 중단/일관·불일치 복원·계정격리·동시 재개, Chrome/Edge의 저장/충돌/응답 유실/초안 보존, 원본 TIFF 창 I/O, 고정3.x COG 클래스·인증/설정 거부를 확인했다. 전체 Rust Debug/Release·strict lint·Native 빌드와 Admin 관련 테스트/lint/production build 통과. COG HTTP만 지원하며 SDK reader/cache=true는 명시적으로 거부한다. 분산 트랜잭션·외부 클라우드/설치/전체제품 인수를 주장하지 않는다. 새 범위·버전·태그·패키지·설치·운영 배포·커푸 없음. 기존 부모 목표는 변경하지 않았다. 정본: resources/verification/confirmed-three-gaps-20261111/RESULT.ko.md. 아래는 당시 후보의 역사적 기록이다.
<!-- END HISTORICAL THREE GAPS EXECUTION 20261111 -->

<!-- BEGIN HISTORICAL ROADMAP EXECUTION 20261110 -->
> 진행 중: 기존 C-LOCAL-VECTOR-WRITE-PROFILES의 삭제FID 예외3차이 수정 단위를 완료했다. Nativeae0c04f0의 실제 WFS1.0/1.1/2.0 직접 조회가 고정3.x와 HTTP 상태·XML 이름공간/버전·코드·문구까지 일치하며 인접 정상조회9건도 유지돼12조건이 통과했다. FIX 잔존 항목과 일반 미등록ID를 구분하는 Rust 형식화 오류를 저장소→WFS→Server에 전달하며 정상행 오연결·일부행 선출력을 차단한다. Debug API27/Server320/Shapefile64/WFS169/WMS70 및 strict lint, Release Shapefile64/WFS169/Server 예외검사·Native 빌드 통과. lint 전후의 Server 동등성 증명과 원래 실패 로그는 보존한다. 기존94daa8be 차원72·52de837b 인코딩/Admin 및 GeoPackage 근거는 각 지원 범위로 유지한다. 이번 단위에 추가 범위를 붙이지 않는다. 부모항목은 원래 쓰기·잠금·롤백·동시성·계정격리·중단복구 조건 대조 후 판정하며 전체제품 완료는 선언하지 않는다. 원본/운영 데이터 보존·자체 서버 종료/임시환경 정리. 패키지·설치·운영 배포·버전·태그·커푸 없음. 정본 resources/verification/local-vector-write-20261110/shapefile/ORPHAN-FID-QUALIFICATION-ae0c04f0.json.
> 2026-11-09 현재: 기존 B-LOCAL-VECTOR-TYPES-ENCODINGS의 표준 GeoPackage 정수 폭과 JSON 문자열 null 계약을 실제 Rust 제품에 구현했다. Native b2b6c786에서 고정3.x 동일30조건이 일치했다. 8/16/32비트 정수 XSD와64비트 값/FID 보존, 그룹·조인 대상별 JSON 프로필을 확인했다. WFS Debug/Release166씩·strict lint·개발 빌드 통과, API27/GeoPackage113씩은 유효한 입력 해시로 재사용했다.
> 이전 복합키·대용량·정수 정밀도·스키마 인수는 완료된 지원 범위로 보존한다. 새 기능 ID 없음. 부모 타입 항목은 DBF 날짜·문자/인코딩·추가 직렬화 등이 남아 부분 구현이다. 기존 C/D/E/F 잔여 및 전체 제품 인수는 완료로 표시하지 않는다.
> 정본: resources/verification/local-vector-query-20261106/GPKG-INTEGER-QUALIFICATION-b2b6c786.json 및 CURRENT.ko.md. 원본·기존 상태·키 복원, 임시 사본 정리·격리 서버 종료 확인. 패키지·설치·운영 배포·버전·태그·커푸 없음. 아래는 각 당시 후보의 역사적 기록이다.
<!-- END HISTORICAL ROADMAP EXECUTION 20261110 -->

> 2026-11-09 현재: Native 9a2a01b2의 DBF 정수 폭·원문 정밀도 Rust 수정을 고정3.x 실제27조건으로 인수했다. 대용량28·기존72/84/39/6을 같은 후보로 보존했다. 정본 resources/verification/local-vector-query-20261106/TYPED-QUALIFICATION-9a2a01b2.json. 타입/조회 및 전체제품은 부분 구현이며 다음은 날짜·문자/인코딩·SQLite 스키마 격차다. 아래는 당시 기록이다.

> 2026-11-09 진행: 대용량 조회 인수 f5badf1f 이후 DBF 정수 폭·정밀도 Rust 수정이 추가되었다. 현재 실행 Native는 이 새 소스를 포함하지 않는다. 엄격 린트는 통과했고 Shapefile Debug/Release·개발 후보 빌드와 실제 정수27조건 비교가 진행 중이다. 이전 인수는 당시 범위로 보존한다. 정본 resources/verification/local-vector-query-20261106/checkpoint.json.

> 2026-11-09 현재: Native f5badf1f의 대용량 Shapefile 첫 페이지/FID/hits12·legacy 건수 경계16을 고정3.x와 실제 비교해 인수했다. 이전72/6/84/39 계약을 같은 후보로 보존했다. 정본 resources/verification/local-vector-query-20261106/LARGE-QUALIFICATION-f5badf1f.json. 전체 항목/제품은 부분 구현이며 다음은 DBF 타입·정밀도 구현이다. 아래는 당시 기록이다.

> 2026-11-09 재개: 대용량 Shapefile 제품 코드가 추가되어 현재 소스는 이전 인수 Native 0c984e77와 다르다. 최종 Shapefile 검사와 Server 검사·새 개발 후보의 실제 비교가 진행 중이다. 이전 인수는 당시 범위로 보존하며 현재 소스 인수로 확대하지 않는다. 정본 checkpoint.json.

> 2026-11-09 현재: Native 0c984e77에서 WFS 선택 조건 상호배제72·빈 속성표 원본 샘플6 실제 계약을 인수했다. 기존 건수84·조회39를 보존하고 변경 범위 Debug/Release·strict lint·개발 빌드를 확인했다. 전체 항목·제품은 미완료다. 정본: `resources/verification/local-vector-query-20261106/SELECTOR-FIELDLESS-QUALIFICATION-0c984e77.json` 및 CURRENT.ko.md. 아래 이전 진행 기록은 당시 상태다.

> 2026-11-09 현재 재개: 최종 Debug10949의 Server305·CLI17·Shapefile23은 통과했다. WFS의 기존 오류 기대값1건만 실제 기준에 맞춰 수정했으며 cfg(test) 외 생산 코드·다른 입력 동일성을 확인해 위 성공을 재사용한다. 전체 이전 게이트는 실패로 보존한다. 현재73823에서 WFS만 lint/Debug 재검사 후 미실행 Release·개발 빌드를 진행하고, 관찰기39633이 실제 Native72+6 인수를 이어간다. 현재 checkpoint.json을 우선한다.

> 2026-11-09 진행: WFS 선택 조건 상호 배제의 실제 제품 코드 수정이 추가되어 현재 소스는 인수된 a749b87d와 다르다. 고정 기준 GET/폼 POST60조건은 모두 거부하나 기존 Native는12조건을 실행한 반례를 보존했다. 새 소스의 변경 범위 lint는 통과했고 Debug/Release/개발 빌드 및 실제 새 Native 인수는 진행 중(95810)이다. 아래 인수는 당시 범위이며 전체 제품 완료가 아니다. 현재 checkpoint.json을 우선한다.

> 2026-11-09 현재: Native a749b87d의 Shapefile 총건수·hits·그룹 페이지·공간 필터+정렬 처리를 구현하고 실제 고정3.x 응답으로 인수했다. 변경 범위 D/R·strict lint·개발 빌드 통과. 전체 조회 항목·제품은 미완료이며 남은 타입/큰 파일/오류·정밀도 격차를 계속 구현한다. 정본: `resources/verification/local-vector-query-20261106/REPORTED-COUNT-QUALIFICATION-a749b87d.json` 및 CURRENT.ko.md. 아래 이전 진행 기록은 당시 상태다.

> 2026-11-09 현재: 삭제 행이 있는 Shapefile의 보고 총수와 실제 반환 행 수를 분리하는 API/라우팅/WFS 제품 코드를 구현했다. 같은 공개 스키마·대상·필터·취소·source 검사를 적용하고 실제 행 검증/스캔을 유지한다. GML numberReturned·buffered/streaming·hits·그룹 페이지도 분리했다. 변경3컴포넌트 엄격 lint PASS, Debug/Release/개발 빌드 pipeline6960 진행. 실행 a57ef3bd는 앞선 BBOX/CQL 수정까지만 포함하므로 새 count 합격으로 주장하지 않는다. 정본 resources/verification/local-vector-query-20261106/checkpoint.json. 아래는 역사적 기록이다.

> 2026-11-06 현재 판정: B-POSTGIS-COMPOSITE-FIDS는 Native ebcc718d의 지원 계약 범위에서 DEV 통합 인수 완료. workspace 엄격 린트·전체 Debug/Release 각각1279/41 ignored 및 실제 두 브라우저·PostGIS 복구/충돌 근거를 최종 인수서에 연결했다. 전체 STORE-001·제품·설치 인수 완료는 아니다. 다음 실제 구현은 B-LOCAL-VECTOR-QUERY-PROFILES: 현재 Shapefile이 거부하는 정렬과 잘못된 필드 오류를 구현한다. 정본 resources/verification/local-vector-query-20261106/checkpoint.json, 이전 인수 resources/verification/postgis-composite-fids-20261102/B-POSTGIS-COMPOSITE-FIDS-ACCEPTANCE-ebcc718d.json. 아래는 이전 시점 기록이다.

> 2026-11-06 현재: Native ebcc718d/0.2.35는 최신 소스와 일치한다. 동일 PostGIS의 다중 스키마를 실제 단일 트랜잭션으로 조립해 EDIT_TARGET 보호를 유지하면서 Admin 저장 차단을 수정했다. 실제 서버 기록의 원래 키 복원·저장200·본인 completed 조회·중복 재시도/xmin 보존·독립 브라우저 수정/삭제409·원래 데이터/키/세대 보존을 확인했다. 변경 컴포넌트와 실제 DB D/R·Server Debug·개발 빌드, 기존 조회54 및 고정3.x 한글 전체/FID/스키마9조건도 확인했다. 전체 복합키/제품 완료 판정 전 현재 후보의 단계 workspace lint/D/R runner66360 진행 중이다. 기존 근거는 생산 범위로 재사용하고 패키지·설치·운영 배포·버전·태그·커푸는 수행하지 않았다. 현재 정본: resources/verification/postgis-composite-fids-20261102/{CURRENT.ko.md,SHARED-POSTGIS-SCHEMAS-QUALIFICATION-20261106.json,checkpoint.json}. 아래는 이전 시점 기록이다.

> 2026-11-06 추가 확인: 새 다중 스키마 Store 소스의 Debug/Release41씩과 실제 최소권한 PostGIS Debug/Release 롤백 검사가 통과했다. Server 전체 Debug320/10 ignored도 통과했다. 실제 조립 시험의 필수 제목 누락만 교정했고 관련 lint와 실제 DB 조립 Debug도 통과했다. 최적화 조립·새 실행 파일 검사는 runner78811에서 진행 중이다. 제품 입력과 기존 실행 검사는 그대로 재사용한다. 검증 브라우저 재시작 후 실제 Admin에서 본인 서버 기록을 조회해 원래 저장 키의 대기 변경을 복원했으며, 독립 B 브라우저는 저장 전 원본으로 변경을 대기 중이다. 새 Native의 실제 저장/충돌은 아직 미검증이다. 근거: shared-postgis-pipeline.json 및 browser-shared-schemas-original-key-restored.json.

> 2026-11-06 최신 진행: Native d24f713f에서 저장 준비와 본인 결과 조회 수정은 실제 HTTP 200으로 확인했다. 실제 쓰기는 동일 DB의 서로 다른 스키마가 별도 백엔드로 조립되어 EDIT_TARGET으로 차단된다. 이 보호를 유지하고 같은 비밀 참조의 명시적 스키마·테이블을 단일 실제 PostGIS 트랜잭션으로 조립하는 Rust Store/Server 수정을 작성했다. 엄격 Clippy 통과, 변경 컴포넌트와 실제 DB Debug/Release 검증 pipeline46094 진행 중이다. 현재 실행 파일은 최신 조립 수정 미포함이며, 원래 저장 키·두 브라우저 초안·시험 행을 보존했다. 전체 B/제품 완료가 아니며 패키지·설치·운영 배포·버전·커푸는 수행하지 않았다. 정본: resources/verification/postgis-composite-fids-20261102/checkpoint.json. 아래는 이전 시점 기록이다.

> 2026-11-06 현재: Nativeb7e4b849에서 레거시 fid 속성과 점이 있는 레이어의 기존 복합키 삽입을 수정·실증했다. WFS D/R146·엄격 Clippy·개발 빌드와 실제 쓰기9조건이 고정 기준과 일치하며 원래 키/XML·기준 응답 해시를 재사용했다. 한글 식별자 PostGIS D/R38·실제DB D/R각1, Native0a의 세 버전 전체/FID/스키마 조회 근거는 생산 범위로 보존한다. 실제 Admin 두 브라우저에서 한글 복합키 표시·수정 금지와 초안을 확인했으나 첫 저장 prepare503으로 추가 제품 결함을 발견했다. Rust 복구 조회가 빈 전체 대상 capability 대신 실제 명시 대상 집합을 검사하도록 수정했고, 독립 백엔드·계정/다이제스트·옛 세대·롤백 실패 회귀를 추가했다. Server Debug317/9 ignored·관련 Release5·엄격 Clippy 통과, 개발 실행 파일 빌드 pipeline47116 진행 중이며 실행b7에는 이 마지막 수정이 없어 실제 저장/충돌 합격은 아직 아니다. 초안·키·데이터·기존 성공 근거를 보존했고 도구 런타임 유실 후 같은 DB/실행 파일/Admin을 재빌드 없이 재개했다. 시험 지도는 스타일 없는 초기 구성에 기준 default_point.sld를 전용 이름으로 명시 등록했다. 전체 B/제품 미완료, 패키지·설치·배포·버전/태그·커푸 없음. 정본 resources/verification/postgis-composite-fids-20261102/checkpoint.json. 아래는 이전 후보 기록이다.

> 2026-11-06 현재 실행 경계: B-POSTGIS-UNICODE-IDENTIFIERS의 Rust Unicode 식별자 수정은 PostGIS Debug/Release38씩·최소권한 실제DB D/R각1 및 Native0a5445d3의 WFS 세 버전 전체/FID 조회·스키마 비교를 통과했다. 실제 쓰기에서 추가로 드러난 레거시 feature fid 속성 거부와 점이 포함된 레이어의 UseExisting 복합키 접두사 오류를 WFS 제품 코드에서 수정했고, 엄격 Clippy·WFS Debug/Release146씩 통과했다. 새 실행 파일 빌드 후 원래 요청/키로 실패한 쓰기만 재개하며 GeoServer 성공 응답은 원본 스크립트·키·응답 해시로 재사용한다. 현재 실행 Native0a에는 마지막 WFS 수정이 없으므로 현재 소스의 실제 쓰기 합격으로 주장하지 않는다. Admin 입력은 기존 산출물과 동일하고 정상 종료된 격리 Admin을 같은 계정·초안·작업 기록으로 재개했다. 한글 키의 실제 두 브라우저 편집은 남아 있다. 전역 REST Native470의 한정 인수와 기존 근거는 당시 생산 범위로 보존하며 전체 B/제품 완료가 아니다. 패키지·설치·운영 배포·버전/태그·커푸 없음. 정본 resources/verification/postgis-composite-fids-20261102/checkpoint.json. 아래 본문은 이전 후보의 역사적 기록이다.

> 2026-11-06 현재: 실행 Native470e5d32의 전역 레이어 REST 수정·삭제는 한정 DEV_VERIFIED다. Source Server Debug314/9 ignored·관련 Release6+4·엄격 Clippy·개발 빌드와 실제 Native86/고정 기준36요청·2회 재시작/옛토큰 차단·삭제 보존을 확인했고 원래5표/처리결과/미확정 Admin 요청/인증·복구 세대를 보존했다. 넓은 기본 네임스페이스·모호 대상 기준 비교/그룹 재귀 계약은 미검증으로 남긴다. 이어 B-POSTGIS-UNICODE-IDENTIFIERS의 실제 제품 소스를 수정 중이다. 고정 기준 한글 기본키2행 조회 성공과 Native 등록201 후 조회실패·동일 스키마 ASCII 대조 성공을 확인해, 기존 길이/SQL 안전 한계를 유지한 Unicode 식별자 허용과 실제DB 회귀를 추가했다. 현재 소스는 실행470과 다르며 새 단위 검증/실행 전 완료가 아니다. 전역 REST/기존 Admin 근거는 당시 생산 입력 범위로 보존한다. 패키지/설치/배포/버전/커푸 없음. 정본 resources/verification/postgis-composite-fids-20261102/checkpoint.json. 아래는 직전 후보의 기록이다.

> 2026-11-06 현재: Nativea02dbe98/소스 일치. 반환 FID와 다른 qualified FID가 원래 행을 조회·수정·삭제하던 공유 WFS 정규화를 수정했고 고정 저장 쿼리 Namespace 힌트의 대상 변경도 차단했다. 실제 고정 기준 조회31·쓰기12조건 일치, 정상 ID 편집/qualified ID0건·원래5표/기존 결과·완료·미확정 요청/인증·세대 보존. Server D308/9 ignored·WFS D/R143씩·Server 관련R45/2 ignored·엄격 Clippy·개발 빌드 통과. 서버 전용 한정 영수증을 연결했으며 전체 B/제품은 미완료다. 최신 정본 resources/verification/postgis-composite-fids-20261102/CURRENT.ko.md. 아래 기록은 당시 후보 범위다.

> 2026-11-06 현재: Native628931a0에서 WFS handle 상관관계·레거시 빈 삽입 결과·응답 한도 커밋 전 롤백 구현을 한정 DEV_VERIFIED로 확인했다. 실제 기준10조건과 Native32요청·원래 키의 결과 조회/재시도·재시작·소유자/조회 전용 권한·다섯 표와 기존 키/미확정 초안 보존이 확인됐다. Server Debug307/9 ignored·WFS D/R138씩·Server 관련 Release44/2 ignored·엄격 Clippy·개발 빌드 통과. Native23의 전체 회귀/GML/원시 URI 근거는 당시 생산 범위로 보존한다. 다음 실제 구현은 B-WFS-LEGACY-PAYLOAD-PARITY의 GetFeatureById 미발견 오류 계약이다. 전체 B/제품 완료가 아니다. 최신 정본: resources/verification/postgis-composite-fids-20261102/CURRENT.ko.md. 아래 날짜별 기록은 당시 후보 범위다.

> 2026-11-06 현재: Native23cae3f1의 Rust GML 축·CRS URI·BBOX·좌표 수정 결함을 해결하고 고정 GeoServer3.x와 동일 요청93조건의 값/HTTP 차이0을 확인했다. Debug1245/37 ignored·관련 Release179·파서 추출 D/R35씩·전체 엄격 Clippy·개발 빌드 및 입력/데이터 보존 근거를 연결했다. B 요구사항 감사·단계 종료 게이트가 남으며 전체 제품 완료는 아니다. 정본은 `resources/verification/postgis-composite-fids-20261102/CURRENT.ko.md`다. 아래 기록은 당시 후보 범위로 보존한다.

> 현재 추가 결함: 기본 WFS의 키 재사용이 이력 ID를 반환하던 연결을 수정했다. 명시적 이력 설정은 유지한다. 서버 관련 검증·새 실행 후보 확인 진행 중이며 Native06757efc와 현재 소스는 아직 다르다. 이전 통합 검사 runner30169는 입력 무효화로 중지하고 근거·캐시를 보존했다. 최신 재개 지점은 resources/verification/postgis-composite-fids-20261102/CURRENT.ko.md를 따른다.

> 현재 B-POSTGIS-COMPOSITE-FIDS: Native06757efc/Admin116gQLJfD4cUtxOR1GEHT. 서버 기록에서 미확정 피처 편집 복원·명시 재시도와 실제 중단/잠금/충돌/권한을 구현·확인했다. 추가로 고정 GeoServer와 다른 WFS1.1 빈 문자 키 거부를 수정해 실제 응답이 일치했다. 원래 데이터·키·초안·캐시·근거를 보존했다. 단계 통합 Debug/Release 검사 진행 중이며 전체 B/제품 완료는 아니다. 최신 정본: `resources/verification/postgis-composite-fids-20261102/CURRENT.ko.md`. 아래 날짜별 기록은 당시 범위다.

> 2026-11-03 현재 작업 정본: `resources/verification/postgis-composite-fids-20261102/CURRENT.ko.md`. 실제 두 브라우저의 기본키 노출 저장200·충돌412·권한403·본인 초안 재로그인 복구를 확인했고 조회 전용 UI 결함을 수정했다. 문자 FID·URI·생성/응답 복원 제품 변경의 관련 Debug215·엄격Clippy가 통과했으며 새 Native Release/실서버 검증은 진행 중이다. 아래 이전 후보의 최신/진행 표현은 당시 기록이다. 전체 기능/제품 완료가 아니다.

> 2026-11-03 최신 B-POSTGIS-COMPOSITE-FIDS 작업: PostGIS 기본키 노출을 Rust 공개 라우트·등록/수정 REST·Admin 마법사/수정 양식에 연결했다. 내부 키·FID와 공유 원자적 백엔드는 유지하고 숨긴 속성의 명시 조회/변경을 거부한다. 전체 workspace Debug1226(36 ignored)·실제DB 숨김/표시 별칭 CRUD/롤백·엄격Clippy·Admin390/lint/build 통과. 현재 Admin -4jRRdlHnMMGkHMEfYBdf에서 재로그인·선택값 새로고침 유지·밝은/어두운 표시를 확인했다. 관련 Release와 새 Native 개발 빌드는 진행 중(runner72848)이다. 실행 중 Native86f202a8은 직전 저장 경계 후보로 새 노출 설정 HTTP 합격을 대신하지 않는다. 현재 소스의 실제 REST 발행/편집과 원래 복합키 문자/URI·생성형식·남은 장애복구 인수는 미완료다. 전체 기능/제품 완료가 아니다. 정본: resources/verification/postgis-composite-fids-20261102/{checkpoint.json,PROGRESS.ko.md,browser-visibility-stage.json,visibility-debug-gate.json}. 아래 과거 후보의 현재/최신 표현은 당시 기록이다.

> 2026-11-03 현재 B-POSTGIS-COMPOSITE-FIDS: Native7042f226/AdminyslS7. 실제 복합키 생성·WFS1.1 기존ID·UUID 바인딩·생략 nullable 속성 NULL 처리·계산 열 보존 및 Admin 자동 키/저장 후 표 갱신을 구현했다. 고정 기준 삽입7조건은 생성 nonce를 제외한 의미 비교로 일치했다. 현재 Admin에서 실제 그리기→추가→수정→삭제와 표 갱신을 확인하고 원래3테이블 해시를 복원했다. PostGIS D/R34·실DB D/R각1·Server Debug304·workspace Clippy·개발빌드·Admin388/lint/build 및 명시한 재사용 근거를 확인했다. FID 문자/길이/정확한 생성 형식·PostGIS 키 노출 REST/Admin 연결과 나머지 장애 인수는 남아 있다. 전체 기능/제품 완료가 아니다. 정본: resources/verification/postgis-composite-fids-20261102/{checkpoint.json,PROGRESS.ko.md,identity-qualification.json,browser-identity-workflows.json}. 아래 이전 후보·진행형 문구는 당시 기록이다.

## 복합 기본키 구현 후보 — 2026-11-03

후속 numeric 구현의 공통 API/필터/PostGIS/WFS Release209·추가 바인딩1, 실제 최소 권한 DB Debug/Release 각1, WFS Debug122와 workspace 전체 엄격 Clippy, Admin385건 범위·lint·격리 빌드가 통과했다. Native7accb99b의 FEATUREID/REST 경로 수정은 실제 HTTP로 확인했으나 이 실행 파일에는 이후 Decimal 변경이 없다. 새 소스의 Native 빌드는 진행 중이며, 현재 후보의 HTTP·공통 영향 회귀·두 브라우저·중단 복구·일반 숫자 표시 경계·기본키 노출 설정은 아직 완료 조건에 남아 있다. 제품 전체 및 설치 인수 합격은 아니다.

**IN_PROGRESS · B-POSTGIS-COMPOSITE-FIDS**. 실제 PostGIS/WFS/Admin 제품 코드를 확장 중이며 출시 인수 완료가 아니다. 격리된 두 서버에서 등록·발행·조회 결과를 비교해 WFS2 FEATUREID 별칭 거부를 수정했다. 현재 WFS Debug121/Release121과 관련4개 컴포넌트 엄격 Clippy는 통과했다. 변경된 Server REST 경로 회귀도 통과했으며, 같은 Server 바이너리에서 소켓/IdP 실패3건만 허용된 격리 환경으로 재개해 통과했다. 새 WFS 파서·REST 경로가 반영된 Native 개발 빌드 및 실제 HTTP 재확인은 별도 진행 중이다. numeric 속성의 정밀도 손실·등록 설정의 호환성·실제 두 브라우저 업무·복구는 미해결/미검증으로 남아 있다. 상세는 `resources/verification/postgis-composite-fids-20261102/PROGRESS.ko.md`와 `checkpoint.json`을 따른다. 기존 후보 근거와 현재 후보를 합쳐 출시 합격으로 만들지 않는다. 패키지·설치·운영 배포·버전·태그 변경은 수행하지 않았다.

## Native0.2.34 공통 계약 재검증과 진척 표시 정정 — 2026-11-02

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. 현재 실행 항목의 A는 공통 계약 재검증 영역입니다. 전체 제품이 A까지만 구현됐거나 B~F의 기능을 처음부터 개발해야 한다는 뜻이 아닙니다. 기존 지도·스타일·조회·편집·발행·SSO·복구·운영 진단의 구현·검증 이력을 보존합니다. 아래 과거 시점의 기록은 당시 후보의 결과이며, 이 머리글과 현재 생성 보고서가 최신 판정을 설명합니다.

기준 커밋83d67b75/0.2.34, Native **c43fd8904757a22d61e6c26b21e1cc56d9d3206d95fef67bb51c4685ca78a30f**, 격리 Admin **hSOqXfuOfDT_oE2wx7xuV**입니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9와 297JAR·15런처 입력을 확인했습니다. 같은 요청627조건 중597동일/기존 차이30이며 이전0.2.33 후보 대비 정규화 판정 변화0입니다. 공통168, 설정117/추가6, HIDE·CHALLENGE·MIXED126/추가6, 워크스페이스282, 레거시 기본XML6, XML 안전성9를 확인했습니다. 차이30은 WMTS 별칭16·엄격한 네임스페이스8·WCS AcceptFormats6으로 유지하고 B-OWS-DATA-MEDIA-PROFILES에 연결합니다. 누락된 기준 어댑터를 따라 동작을 제거하거나 안전 검사를 완화하지 않았습니다.

현재 Server/GeoPackage Debug412·Release412(각9 ignored)·엄격Clippy를 확인했습니다. 기존 Native 개발 실행 파일은 실제 산출물과 현재 소스 해시를 대조해 재사용했습니다. WFS/OWS134/134는 의존성 폐쇄·소스·도구·잠금 의존 그래프와 버전 메타데이터 차이를 확인해 재사용했습니다. Admin은 원본 앱과 분리한 소스 복사본에서380테스트·린트·새 webpack production 개발 빌드를 통과했습니다. 실제 격리 HTTP63건과 Chromium 응답 주입3건을 확인했으며 전체 두 브라우저 업무 인수로 확대하지 않습니다. 소유 프로세스 종료를 확인했습니다.

이미 현재0.2.34에서 성공한 PostGIS 기본키의 Debug28/Release28·실제 탐색1/1·WFS6쌍·익명3쌍 거부는 원래 입력·산출물 해시가 유지돼 반복하지 않았습니다. 보고 도구 수정은 판정 함수4개의 AST가 동일함을 확인하고 새 보고 회귀30건을 실행했습니다. 원래 영수증과26건 결과는 그대로 보존하고, 새 정책 연결 영수증에서 보고 입력 변경과 백엔드 근거 재사용을 명시했습니다. 이 재사용으로 연결 수명/TLS/쓰기 검증까지 합격 처리하지 않습니다.

보고 모델은 기존 구현 선언·보존된 한정 통과 기록·현재 후보 검증·실제 격차를 분리합니다. 221개 조사 항목과 생성 백로그332개는 미구현 기능 수나 완성률이 아닙니다. 원천에 선언된 상태 집계는 {'implemented-scoped-dev-verified': 12, 'confirmed-baseline-gap': 1, 'implemented-scoped': 11, 'needs-analysis': 13, 'not_implemented': 1, 'verification_pending': 1, 'partial': 1}이며, 보존된 한정 통과 기록은23개입니다. 이 숫자 역시 전체 기능 완료 수가 아닙니다. 계약 범위 미분해와 미구현을 구분하며 현재 근거 무효화가 과거 구현 취소로 표시되지 않게 했습니다. 설명은 docs/compatibility/PROGRESS_SEMANTICS.ko.md에 연결했습니다.

새 애플리케이션 결함은 관찰되지 않았습니다. 변경은 검증·진척 보고 도구와 문서이며 사용자용 기능 변경이 없어 기존 출시 원고를 보존했습니다. 실제 미구현·부분 구현·호환 차이와 확장/community·성능/내구성·외부 인수의 잔여 범위를 전체 계약별로 확정해야 합니다. 현재 표의 미분해 항목을 전부 미구현으로 계산하지 않습니다. 전체 제품 완료, 전체 지도/스키마/GML 동등성, 전체 Admin 업무, 다른OS와 공식QA는 선언하지 않습니다.

다음 의존성 실행 지점은 **A-FILE-PRIMARY-KEY-VISIBILITY**입니다. 기존 변경·운영 데이터·샘플·초안·복구 키·유효한 과거 근거·캐시는 보존했습니다. 패키지·설치·운영 배포·버전/태그 변경·커푸는 수행하지 않았습니다.

근거: resources/verification/reference3-v034-current-20261102/{RESULT.ko.md,summary.json,candidate-delta.json,progress-policy-proof.json,checkpoint.json,final-audit.json}.

## Native0.2.34 PostGIS 기본키 검증과 검증 범위 수정 — 2026-11-02

**SCOPED_POSTGIS_PRIMARY_KEY_CURRENT_REVALIDATED · A-POSTGIS-PRIMARY-KEY-DISCOVERY**. 기준 커밋e30ba9f6/0.2.34와 현재 Native **c43fd8904757a22d61e6c26b21e1cc56d9d3206d95fef67bb51c4685ca78a30f**를 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처와 비교했습니다. 다른 세션의0.2.34 버전 변경은 보존하고, 버전 입력이 달라진 Server 개발 빌드만 기존 target/release-gate 캐시로 수행했습니다. 패키지·설치·운영 배포·버전/태그 변경·커푸는 하지 않았습니다.

중지된 기존 테스트 PostGIS의 control 상태·4771파일 해시·심볼릭 링크 부재를 확인하고 새 private 경로·별도 포트에 복사했습니다. TLS 테스트 인증서도 private 복사본으로 분리했습니다. 원래 클러스터는 시작하거나 변경하지 않았습니다. 복사본의 원래 DB와 Debug fixture는 이름 변경으로 보존하고, 새 테스트 DB에서 비관리자 store_app 역할의 실제 기본키 자동 탐색·INCLUDE 제외·복합키/키 없음 거부·단일 행 수정·FID 안정성·롤백을 Debug/Release 각1건 확인했습니다. 원본·현재 fixture의 행 해시를 대조했습니다.

현재 PostGIS 컴포넌트 Debug28/Release28·엄격Clippy를 통과했습니다. 기본 실행의17 ignored 중 해당 기본키 회귀1건은 각 모드에서 별도 실행했고, 나머지16건의 TLS/연결수명 등 opt-in 조건은 이번 합격으로 올리지 않았습니다. 실제 Native/GeoServer의 WFS1.0·1.1·2.0 전체/FID 조회6쌍에서 ID·전체 속성·기하·건수·선택 메타데이터/CRS가 같았습니다. 익명3쌍은 모두401이며 피처가 노출되지 않았습니다. HTTP18요청과 기준 REST설정4요청을 구분했고, PK1열/INCLUDE2열·일반 역할·전후 행 동일과 소유 프로세스 종료를 확인했습니다.

로드맵 검증 도구가 서버 전용 단위에도 Admin3게이트를 강제하고, 입력이 이미 달라진 과거 산출물 전체를 반복 검사하던 문제를 수정했습니다. 기본 server-admin 계약은 유지하며, 명시적인 server-only 프로필은 백엔드 경로·컴포넌트 게이트·사유·동일한 영수증 프로필을 요구합니다. 앱/UI 경로와 미등록 프로필은 거부합니다. 입력 불일치는 산출물 재사용을 승인하지 않고 즉시 무효화하며, 현재 입력이면 산출물 해시를 계속 검사합니다. 기존21+새5=26회귀가 통과했습니다. 이 단위는 Admin 테스트·빌드·UI 성공을 선언하지 않습니다.

공유 캐시의 다른 빌드 잠금 오류32는 보존하고 잠금을 강제로 풀지 않은 채 실패 지점만 재개했습니다. PostgreSQL 진단의 CP949 출력 처리도 검증 스크립트에만 반영했습니다. 새로운 애플리케이션 결함은0건이며 내부 검증 정책만 수정했으므로 사용자용 출시 항목을 만들지 않고 기존 원고를 유지했습니다. 0.2.33 공통13계약은 해당 후보의 역사적 근거로 보존하며0.2.34에 자동 승격하지 않았습니다.

복합키 전체FID·스키마/GML·연결 중단/TLS/취소·WFS 쓰기/잠금/복구·Admin 전체 업무·다른OS·공식QA·전체제품 완료는 별도입니다. 다음 생성 실행 지점은 **A-REFERENCE3-REVALIDATION**입니다.

근거: resources/verification/postgis-primary-current-20261102/{RESULT.ko.md,summary.json,results.json,discovery-gates.json,pg-proof.json,tool-fix.json,checkpoint.json,final-audit.json}.

## Native0.2.33 공통 계약 재검증 — 2026-11-02

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. 기준 커밋0bdacd3a, 현재 Native **5053c9943ddc2c5def86f03332da5ec243d5b42be9cab82b78ed4b726be6462f**와 Admin 빌드 **XXGcFCLXho2-y8djC-kei**를 격리 환경에서 확인했습니다. 별도 세션이 올린0.2.33의 기존 소스·설치 산출물은 보존했습니다. 기존에 컴파일된 Native는 소스 커밋·현재 Rust 입력·실제 산출물 SHA를 확인해 복사 후 사용했으며, 이 작업에서는 패키지·설치·운영 배포·버전/태그·커푸를 수행하지 않았습니다.

고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처 입력을 유지했습니다. 실제 기준 서버로627조건을 비교해597동일/기존 차이30을 유지했고 이전29dc 후보 대비 요청·정규화 판정 변화는0입니다. 공통168·설정117/추가6·카탈로그 HIDE/CHALLENGE/MIXED126/추가6·워크스페이스282·레거시 기본XML6·XML/권한 안전성9를 확인했습니다. 원시 응답과 판정 범위를 구분하며30차이를 새 합격으로 바꾸지 않았습니다. 기존 차이는 WMTS 별칭16·엄격한 네임스페이스 바인딩8·WCS AcceptFormats6으로 분리해 known-differences.json과 B-OWS-DATA-MEDIA-PROFILES에 연결했습니다. 기준 서버의 누락된 어댑터를 따라 지원 별칭을 없애거나 Native의 URI 안전 검사를 완화하지 않습니다.

버전 입력이 달라진 현재 GeoPackage/Server의 Debug412/Release412(각9 ignored)·엄격Clippy를 새로 실행했습니다. WFS/OWS134/134는 GeoPackage가 없는 의존성 폐쇄·소스·도구·잠금파일의 동일 의존 그래프와 버전 메타데이터 차이를 대조해 재사용했습니다. Admin은 원본 앱을 수정하지 않는 artifacts/build 소스 복사본에서380테스트·린트·새 production 개발 빌드를 통과했고, 실제 격리 HTTP63건과 Chromium의 과대 응답·오류 본문·이전 연결 응답 주입3건을 통과했습니다. 전체 화면 업무·설치 인수나 모든 브라우저 합격을 뜻하지 않습니다.

중간 실행의 누락된 고정 probe와 격리 Turbopack junction 제한·검증 래퍼 구문 오류는 근거를 보존하고 실패한 게이트만 재개했습니다. Debug의 소켓 권한10013/로컬JWKS 실패3건은 실제 루프백 권한에서 정확한3건만 재검증해 통과했고, 같은 현재 소스에서 이미 통과한282건을 보존한 채 건너뛰어진 나머지 대상부터 실행했습니다. 통과한 검증은 반복하지 않았습니다. 종료된 검증기에서 남은 소유 Native1개는 전용 실행 파일 절대 경로·부모 종료를 확인해 중지했습니다. 소유 서버·브라우저를 모두 종료했고 기존 소스·샘플·운영 데이터·초안·복구 키·컴파일 캐시·역사적 근거를 보존했습니다. 새 제품 결함/제품 코드 변경은0건이며 사용자용 변경 사항은 추가하지 않았고 기존 출시 원고를 유지했습니다.

현재 공통13단위의 제한 범위 근거를 연결했습니다. PostGIS 조회/연결수명/쓰기, 전체XSD/GML/지도 표현, 전체 Admin 업무, extension/community·다른OS·공식QA·전체제품 완료는 별도입니다. 다음 실행 지점은 생성된 실제 의존성 순서의 **A-POSTGIS-PRIMARY-KEY-DISCOVERY**입니다.

근거: resources/verification/reference3-primary-schema-current-20261102/{RESULT.ko.md,summary.json,candidate-version-transition.json,candidate-delta.json,native-gate-reuse.json,admin-build.json,checkpoint.json,final-audit.json}.

## GeoPackage 공개 기본키 XSD 수정 — 2026-11-02

**SCOPED_FILE_PRIMARY_KEY_SCHEMA_DEV_VERIFIED · A-FILE-PRIMARY-KEY-VISIBILITY**. HEAD57116a3d/0.2.32의 기존 변경을 보존하고 Native29dc 후보에서 노출한 fid가 필수·비-null로 선언되는 차이를 실제 고정 GeoServer3.x 응답으로 확인했습니다. 고정 기준은3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처이며 버전을 바꾸지 않았습니다.

GeoPackage 공개 스키마는 원본의 AUTOINCREMENT 자동 생성과 명시적 NOT NULL 선언을 함께 따릅니다. 자동 생성 키 또는 INTEGER PRIMARY KEY만 선언한 키는 long/minOccurs0/maxOccurs1/nillable true, 자동 생성이 아닌 명시적 NOT NULL 키는 long/minOccurs1/maxOccurs1/nillable false로 맞췄습니다. 내부 물리 스키마의 기본키 비-null 제약·실제 FID·원본 파일은 바꾸지 않습니다. 공개 디스크립터만 조정하며 원본 버전 고정·취소·읽기 전용·2GiB/8파일 제한을 유지합니다.

GeoPackage/Server Debug412·Release412(각9 ignored), 엄격 Clippy·형식·개발 Release 빌드가 현재 소스로 통과했습니다. 중간 구현의410/린트는 명시적 NOT NULL 오라클 확인 후 무효화했으며 현재 소스의 성공처럼 합치지 않았습니다. 무효화된 소유 Release 작업만 중단하고 캐시를 보존해 최초 무효화 지점부터 재개했습니다. 최종 개발 후보는 **79783ada8c454225b6978bbc11bbb3ebd082a9f6b5526343a92fa4b310589523**입니다. 이전29dc 실행 파일과 모든 실패/중간/정상 근거를 보존했습니다.

실제 두 서버에서 WFS1.0·1.1·2.0 조회42쌍 일치, 기본키 전체 선언을 포함한 XSD54응답을 확인했습니다. 명시적 false→true→false→true/재시작, 설정 항목이 없는 기본값, NOT NULL 유무·AUTOINCREMENT·비어 있는 자동 생성 테이블을 구분했습니다. 조회 사용자403·잘못된 불리언400 이후 값/카탈로그 버전 불변을5단계에서 확인했습니다. 원본 GeoPackage와 각 검증 복사본의 전후 SHA가 동일하고 소유 서버는 모두 종료됐습니다. 새로운 스키마 동작은 사용자 안내 및 기존 내용을 보존한25언어 출시 원고에 반영했습니다.

추가 선언 프로필은 생성 GeoPackage의 WAL을 체크포인트·닫기 후 같은 본체 SHA로 복사하고, 빈 테이블에도 두 서버에 같은 유효 경계값을 지정했습니다. 본체만 복사한 초기 실패와 기본 역전 경계값의 가져오기 거부는 fixture-corrections.json에 보존했습니다. 역전 경계값을 그대로 가져오는 호환성은 C-LOCAL-VECTOR-ADMIN-WORKFLOW의 별도 미검증 항목이며 이번 기본키 계약 통과로 승인하지 않습니다.

일반 속성의 순서·정수 폭·구체적인 geometry XSD 타입 차이는 여전히 존재하며 B-LOCAL-VECTOR-TYPES-ENCODINGS에 근거와 함께 연결했습니다. 기존 V2의 필드 이름/타입/순서는 이전 검증 원본과8조건이 같았지만, 이를 전체 스키마/GML 동등성으로 보고하지 않습니다. Admin380/린트/빌드·도구21은 불변 입력·산출물 해시로 재사용했으며 전체 UI/쓰기·운영·다른 OS·공식QA·제품 전체 완료는 별도입니다.

근거: resources/verification/file-primary-native29dc-20261102/{RESULT.ko.md,confirmed-pk-schema-defect.json,reference-pk-declarations.json,summary.json,final-runtime-final.json,final-schema-differences.json,checkpoint.json,final-audit.json}. 현재 소스에 맞춰 생성 로드맵을 갱신한 다음 실행 지점은 **A-REFERENCE3-REVALIDATION**입니다. 패키지·설치·운영 배포·버전/태그·커푸는 하지 않았습니다.

## Native29dc PostGIS 조회 연속 재검증 — 2026-11-02

**SCOPED_POSTGIS_PRIMARY_KEY_CURRENT_REVALIDATED · A-POSTGIS-PRIMARY-KEY-DISCOVERY**. 기준 HEAD57116a3/0.2.32·현재 Native29dcff7b의 소스/실행파일, 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처 입력을 확인했습니다. 소유 격리 PostGIS 경로/마커/빈 포트를 확인한 뒤 기존 fixture를 비관리자 store_app 역할로 조회하고 새 격리 GeoServer와 비교했습니다. 운영 DB/데이터는 연결하거나 수정하지 않았습니다.

WFS1.0/1.1/2.0 전체/FID 조회6쌍에서 ID·전체 속성·기하·건수·조회 메타데이터/CRS가 일치했습니다. 익명3쌍은 모두401이며 피처가 노출되지 않았습니다. 실제 HTTP18요청과 기준 REST준비4요청을 구분했습니다. 기본키1열/INCLUDE2열·관리 권한 없음·전후 행 해시 동일을 확인하고 소유 Native/GeoServer/PostGIS를 종료했습니다.

새 결함/제품 소스 변경이 없어 직전 현재 Server/API/로컬442/442(각9ignored)와 WFS/OWS134/134(미실행0)·Clippy/Format/개발 실행파일과 현재 동일 입력의 공통 계약·Admin380/린트/빌드를 해시로 재사용했습니다. 로컬 원본 보호의25언어 사용자 원고를 보존했습니다. 과거 정본2687개·샘플·기존 변경·데이터·복구 키·캐시도 유지했습니다. 공통13개+로컬 원본 보호1개+이번 PostGIS 조회1개를 포함해 현재 제한 범위 바인딩은15개이며 제품 완성률이 아닙니다.

복합키/키 없는 관계 전체FID·WFS2 FEATUREID별칭·전체스키마/GML·PostGIS 연결 중단/TLS/취소·쓰기/잠금/롤백/복구·전체UI·확장/community·공식QA/전체제품 완료는 별도입니다. 이전 후보의 전체 검증을 새 후보에 자동 승격하지 않았습니다. 다음 생성 항목은 **A-FILE-PRIMARY-KEY-VISIBILITY**이며 단계별 추가 승인 없이 이어갈 대상으로 기록합니다. 패키지/설치/운영배포·버전/태그·커푸는 하지 않았습니다.

근거: resources/verification/postgis-primary-native29dc-20261102/{RESULT.ko.md,results.json,pg-proof.json,reuse-binding.json,checkpoint.json,final-audit.json}.

## Native29dc 공통 계약 재검증 — 2026-11-02

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. HEAD57116a3d/0.2.32의 기존 변경과 로컬 벡터 원본 보호 후보 Native29dcff7bd56e를 소스·실행 파일 SHA로 고정했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처 및 원본 트리 동등성을 확인하고 격리된 Server·Admin·GeoServer에서 공통 계약을 재검증했습니다. 운영 서버·DB는 사용하지 않았습니다.

OWS627쌍597일치/기존30차이·이전 Native0784 대비 정규화 판정 변화0, XML/권한/무변경 안전9·공통168·버전설정117+추가6·공개모드126+추가6·워크스페이스282·레거시 기본 XML6·Admin HTTP63/실제 Chromium 응답 주입3을 확인했습니다. 동일 입력의 고정 오라클과 실제 새 고정 서버 응답의 범위를 분리했습니다. 완전한 XML/값/지도 동등성이나 전체 Admin 인수를 뜻하지 않습니다.

현재 소스·산출물 해시가 같은 Server/API/로컬 저장소 Debug442/Release442(각9 ignored)·엄격린트·형식·개발 실행 파일을 재사용했습니다. WFS/OWS는 datastore API 전이 입력이 달라 과거 테스트를 승격하지 않고 Debug134/Release134·엄격린트를 새로 실행했습니다. Debug 증분 캐시의 하드링크 실패는 컴파일러의 복사 대체 경고로 보존했으며 테스트 실패나 코드 경고로 바꾸어 보고하지 않습니다. Admin380/린트/빌드·도구21은 입력·로그·산출물 해시로 재사용했습니다. 새 제품 결함은 관찰되지 않아 사용자용25언어 변경 사항을 보존하고 불필요한 제품 수정·재빌드를 하지 않았습니다.

현재 후보의 공통13개 계약 바인딩을 갱신했습니다. 유효한 제한 범위 단위14개는 제품 완성률이 아닙니다. 과거 근거 해시와 기존 소스·데이터·샘플·초안/복구 키·캐시를 보존했으며 모든 소유 서버·브라우저가 종료되었습니다. 로컬 원본 보호의2GiB/8파일 한도·추가 쓰기/복구/UI/플랫폼 한계는 이전 근거에 유지합니다. 현재 후보 PostGIS 기본키/연결/쓰기 검증·전체 UI·확장/community·공식QA/제품 전체 완료는 별도입니다.

다음 생성 실행 항목은 **A-POSTGIS-PRIMARY-KEY-DISCOVERY**입니다. 패키지·설치·운영 배포·버전/태그·커푸는 하지 않았습니다.

근거: resources/verification/reference3-local-vector-current-20261102/{RESULT.ko.md,summary.json,native-gate-reuse.json,candidate-delta.json,checkpoint.json,final-audit.json}.

## 로컬 벡터 원본 세대·조회 보호 — 2026-11-02

**SCOPED_LOCAL_VECTOR_SOURCE_LIFECYCLE_DEV_VERIFIED · A-LOCAL-VECTOR-SOURCE-LIFECYCLE**. 기준 HEAD57116a3d/0.2.32의 기존 변경을 유지하고 새 Native29dcff7bd56e를 개발 빌드했습니다. 수정 전 Native0784에서는 GeoPackage 원본 스키마 변경 후에도 이전 스키마의 조회가 성공하고 PRJ 변경이 감지되지 않는 문제를 실제 격리 HTTP로 재현했습니다. 운영 연결·데이터는 사용하지 않았습니다.

Shapefile(SHP/DBF/SHX/PRJ/선택 CPG)와 GeoPackage(DB/WAL/저널)는 제한된 비공개 불변 복사본에서 스키마·인덱스·행을 함께 읽습니다. 원본 경로/실제 파일 ID·크기/수정 시각·존재 여부·SHA-256을 검사해, 원본이 바뀌면 이전 인스턴스의 스키마/쿼리를 거부합니다. 기존 작은 CPG/PRJ 제한은 복사 전에 적용합니다. 내용 검사는 실행기 밖에서64KiB 단위로 취소를 확인하며, 연결 종료·SQL VM 취소와 마지막 복사본 참조 해제를 처리합니다. 원본에 쓰지 않습니다.

Debug442/Release442(각9 ignored), 적용4패키지 엄격 Clippy·cfg(test) 변경 대상 재린트·Format·개발 Release 빌드가 통과했습니다. 실제 HTTP에서 DescribeFeatureType이 이전 카탈로그 XSD를 반환하는 추가 결함을 수정하고, 서버302건은 Debug/Release에서 다시 검증했습니다. 바뀌지 않은 API·로컬 저장소140건은 입력·의존성·기존 결과를 확인해 재사용했습니다. 잘못된 RTree 선언을 허용하거나 값/기하/행 수 검증을 약화하지 않고, 기존 인스턴스 거부→재열기 후 원래 검증을 수행하도록 테스트를 조정했습니다. Debug 샘플 등록은 원본 SHA 검사가 포함된 비최적화 실행에서 단독42.61초/408을 기록해 해당 정확성 fixture만120초로 분리했고, 제품과 Release의30초 제한·모든 원래 검증은 유지했습니다. 나머지284건은 테스트 함수 외 바이트 일치로 유지하고 실패한 한 건과 미실행 대상을 재개했습니다. 초기 소켓 권한·408·테스트 조정 오류와 로그도 보존했습니다.

고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처를 확인하고 새 루프백 두 서버로 검증했습니다. WFS1.0/1.1/2.0 정상/재열기 피처30쌍 일치·변경 후 스키마/조회54요청 차단·조회 사용자 재읽기403·명시적 재읽기·연결 종료 후 정상 응답을 확인했습니다. 데이터 디렉터리 프로필에서 중단 후 재시작3쌍을 추가했으며, 이미 성공한9쌍/12차단은 그대로 이어받았습니다. 영속 프로필6쌍/12차단·재읽기503은 별도 근거로 보존합니다. 열린 Windows 파일은 MoveFileEx가 아닌 ReplaceFileW+원본 백업으로 교체했습니다. 바이트가 같은 SHP/DBF/SHX/PRJ 교체, CPG 추가/제거, SHX 누락과 GPKG 스키마 변경을 포함합니다. 커밋된 WAL/체크포인트·수정 시각을 복구한 동크기 변경·파일 ID·취소·복사본 수명은 Rust에서 검증했습니다. GeoServer의 원본 교체 중 오류 상태와 완전 동등하다는 주장은 하지 않습니다. Native는 과거 메타데이터와 새 파일의 결합을 거부하는 보호 정책을 적용합니다.

사용자 변경 사항25언어와 운영 가이드를 반영했습니다. Admin380/린트/빌드·로드맵 도구21은 현재 입력/로그/산출물 해시로 재사용했으며 새 전체 브라우저 업무 인수는 하지 않았습니다. 샘플 원본과 역사 근거2,432개·기존 변경·초안/복구 키·캐시를 보존하고 소유 두 서버를 종료했습니다. 이전 후보의 전체 성공을 새 후보에 자동 승격하지 않습니다.

범위는 정규화된 로컬 벡터 경로·스토어당8파일/2GiB입니다. 논리적 백업 묶음의 일관성, 상위 별칭/마운트 전환, 프로세스 강제 종료 후 자동 임시 회수, 전체 SQL 취소 지연 SLO, 전체 파일 쓰기·Admin·래스터·다른 OS·전체 제품·공식 QA는 미완료입니다. 다음 생성 실행 항목은 **A-REFERENCE3-REVALIDATION**입니다. 패키지·설치·업그레이드·운영 배포·버전/태그·커푸는 하지 않았습니다.

근거: resources/verification/local-vector-source-20261102/{RESULT.ko.md,summary.json,contract-map.json,after-results.json,schema-debug-gate.json,schema-release-gate.json,gate-reuse.json,checkpoint.json,final-audit.json}.

## Native0784 PostGIS 조회 연속 재검증 — 2026-11-01

**SCOPED_POSTGIS_PRIMARY_KEY_CURRENT_REVALIDATED · A-POSTGIS-PRIMARY-KEY-DISCOVERY**. 기준 HEAD57116a3/0.2.32·현재 Native07848394의 소스/실행파일, 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처 입력을 확인했습니다. 소유 격리 PostGIS 경로/마커/빈 포트를 확인한 뒤 기존 fixture를 비관리자 store_app 역할로 조회하고 새 격리 GeoServer와 비교했습니다. 운영 DB/데이터는 연결하거나 수정하지 않았습니다.

WFS1.0/1.1/2.0 전체/FID 조회6쌍에서 ID·전체 속성·기하·건수·조회 메타데이터/CRS가 일치했습니다. 익명3쌍은 모두401이며 피처가 노출되지 않았습니다. 실제 HTTP18요청과 기준 REST준비4요청을 구분했습니다. 기본키1열/INCLUDE2열·관리 권한 없음·전후 행 해시 동일을 확인하고 소유 Native/GeoServer/PostGIS를 종료했습니다.

새 결함/제품 소스 변경이 없어 직전 현재468/468(각439새실행+REST29재사용, 각12ignored)·Clippy/Format/개발 실행파일과 변경 없는 WFS/OGC 전이 입력/실행파일·Admin380/린트/빌드를 해시로 재사용했습니다. GeoPackage 수정의25언어 사용자 원고를 보존했습니다. 과거 정본2379개·샘플·기존 변경·데이터·복구 키·캐시도 유지했습니다. 공통13개+로컬 기본키1개+이번 PostGIS 조회를 포함해 현재 제한 범위 바인딩은15개이며 제품 완성률이 아닙니다.

복합키/키 없는 관계 전체FID·WFS2 FEATUREID별칭·전체스키마/GML·PostGIS 연결 중단/TLS/취소·쓰기/잠금/롤백/복구·전체UI·확장/community·공식QA/전체제품 완료는 별도입니다. 이전 후보의 전체 검증을 새 후보에 자동 승격하지 않았습니다. 다음 생성 항목은 **A-LOCAL-VECTOR-SOURCE-LIFECYCLE**이며 단계별 추가 승인 없이 이어갈 대상으로 기록합니다. 패키지/설치/운영배포·버전/태그·커푸는 하지 않았습니다.

근거: resources/verification/postgis-primary-native0784-20261101/{RESULT.ko.md,results.json,pg-proof.json,reuse-binding.json,checkpoint.json,final-audit.json}.

## Native0784 공통 계약 연속 재검증 — 2026-11-01

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. 기준 HEAD57116a3/0.2.32의 GeoPackage 수정 후보 Native07848394를 실제 소스/산출물 해시로 고정했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처 입력을 다시 확인하고 새 소유 Server·Admin·GeoServer에서 실행했습니다. 이전 Native0098 기록을 새 바이너리의 HTTP 근거로 바꾸지 않았습니다.

실제 OWS627쌍597일치/기존30차이·이전 후보 대비 정규화 판정 변화0, XML/권한/무변경 안전9·공통168·버전설정117+추가6·공개모드126+추가6·워크스페이스282·레거시 기본 XML6·현재 후보 Admin HTTP63/실제 Chromium 응답 주입3을 확인했습니다. 모든 요청의 완전한 XML/값/렌더링 동등성 또는 전체 Admin 업무 인수를 뜻하지 않습니다. 불변 고정 오라클 응답과 실제 새 고정 서버 응답의 사용 범위를 기록했습니다.

직전 수정의 현재 구성 요소468/468(각439 새 실행+REST29 재사용, 각12 ignored)·Clippy/Format/개발 Release 빌드를 재사용했습니다. WFS/OGC는 두 패키지의 전체 전이 의존 소스·Cargo/툴체인 입력과 기존 Debug/Release 테스트 실행파일4개가 동일함을 확인했습니다. Admin380/린트/빌드·도구21도 해시 검증 후 재사용했습니다. 입력 변화 없는 앱 재컴파일·통과 그룹 반복은 하지 않았습니다.

초기 common/configured 실패는 복사 준비에서 누락된 오라클 ZIP2계열을 정확한 원본 해시로 복구하고 해당 그룹만 재개했습니다. Admin은 직접 fixture 설정 파일 교체 중 Windows EPERM으로 한 차례 실패했으며 실패 상태/로그를 보존한 별도 격리 재실행은 통과했습니다. 일시적 경합의 원인은 확정하지 않았고 기존 파일을 삭제하는 우회·무근거 제품 변경은 하지 않았습니다. 새 제품 회귀는 확인되지 않았습니다.

현재 후보 공통13개 계약 바인딩을 갱신했습니다. 현재 유효한 제한 범위 단위는14개이며 제품 완성률이 아닙니다. 로컬 벡터 기본키 수정 근거와 과거 정본2,267개·기존 변경·운영 데이터·샘플·초안/복구 키·캐시를 보존했습니다. 모든 소유 프로세스가 종료됐습니다. 현재 후보 PostGIS 조회/연결/쓰기·전체 UI·확장/community·필수 외부 인수는 남아 있습니다. 생성 로드맵의 다음 항목은 **A-POSTGIS-PRIMARY-KEY-DISCOVERY**이며 연속 실행 대상으로 유지합니다. 패키지·설치·운영 배포·버전/태그·커푸는 하지 않았습니다.

근거: resources/verification/reference3-vector-current-20261101/{RESULT.ko.md,summary.json,native-gate-reuse.json,candidate-delta.json,checkpoint.json,final-audit.json}.

## 로컬 벡터 저장소 계약 검토·기본키 노출 수정 — 2026-11-01

**SCOPED_LOCAL_PRIMARY_KEYS_DEV_VERIFIED · ASSESS-STORE-002 / A-FILE-PRIMARY-KEY-VISIBILITY**. 기준 HEAD57116a3/0.2.32에서 새 Native07848394를 개발 빌드했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처 해시를 확인하고, 원본 Java5개 및 고정 GeoTools JAR과 로컬 벡터 계약8묶음을 Rust·API·근거에 연결했습니다. GeoTools 외부 Java 소스까지 조사했다는 주장은 하지 않습니다.

GeoPackage의 `Expose primary keys=false`를 무시하고 fid를 일반 속성으로 노출하던 결함을 수정했습니다. XML 가져오기·카탈로그 저장·REST의 명시적 bool 변경·공개 스키마·WFS 결과를 연결하고 내부 피처 ID는 유지합니다. 격리 두 서버에서 WFS1.0/1.1/2.0 FID12쌍 동일·스키마8건·조회 사용자 쓰기 거부/잘못된 bool 무변경4단계·재시작 후 설정 유지·원본 GPKG3개 동일 해시를 확인했습니다.

영향 구성 요소 Debug/Release 각각439건 새 통과+본문 코드 동일 REST29건 해시 재사용으로 제한 범위468/468(각12 ignored), 적용6패키지 엄격 Clippy·후속 GPKG 테스트 린트·Format·Release 실행파일 빌드가 통과했습니다. Admin380/린트/기존 운영 빌드와 로드맵 도구21건은 현재 입력/산출물/로그 해시로 재사용했으며 새 브라우저 인수는 하지 않았습니다. 사용자 변경 사항25언어·설정 가이드를 반영했습니다.

27쌍 후속 탐색에서12쌍 정확 일치, 도로6쌍 좌표 소수 정밀도 차이, Shapefile/GeoPackage 정렬9조건 미지원을 분리했습니다. HTTP200 XML 예외를 성공으로 계산하지 않습니다. 이전 탐색의 잘못된 대문자 정렬 속성3건은 별도 음성 조건으로 보존했습니다. 파일 교체/스키마/취소·정렬/형식·쓰기·Admin 업무·일관 복원은6개 후속 항목과 기존 OWS 미디어 항목으로 남겼습니다. 로컬 어댑터의 읽기 전용 상태와 전체 제품 미완료를 유지합니다.

과거 정본2,195개·기존 변경·운영 데이터·샘플·복구 키·캐시를 보존하고 소유 두 서버를 종료했습니다. 이전 Native0098 WFS3묶음은 그 후보의 역사 근거입니다. 새 소스로 인해 과거 전체 후보 receipt가 무효화된 경우 재사용으로 승격하지 않습니다. 현재 생성 순서의 다음 항목은 **A-REFERENCE3-REVALIDATION**이며 추가 단계 승인을 기다리지 않고 이어갑니다. 패키지·설치·운영 배포·버전/태그·커푸는 하지 않았습니다.

근거: resources/verification/store002-20261101/{RESULT.ko.md,summary.json,assess-store-002-review.json,a-file-primary-key-visibility-receipt.json,raw-manifest.json,checkpoint.json,final-audit.json}.

## Native0098 WFS 라우팅 쓰기 연속 검증 — 2026-11-01

**SCOPED_ROUTED_WRITE_CURRENT_REVALIDATED · A-WFS-ROUTED-WRITE-PROFILES**. 기준 커밋57116a3/0.2.32·현재 Native0098e374와 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 실제 입력·산출물 해시로 확인했습니다. 소유 PostGIS 경로/마커·빈 포트를 확인하고 새 전용 DB/역할·카탈로그·루프백 Server/GeoServer에서 검증했습니다. 두 서버 각각 라우팅198사례·실DB FID18/HTTP조회18·소유권33·중단복구17조건을 검증했습니다. 정상/제한된 원자성·혼합 저장소·잠금 해제와 실패 시 무변경을 구분하고 기존 오류 응답 차이는 보존했습니다.

비관리자 DB 역할은 feature/sequence/lock DML만 허용하고 schema CREATE·DB/역할 생성·관리 권한은 거부합니다. DB DDL은 검증 소유자가 별도 적용했습니다. 최종 feature lock/변경 permit0·기존 discovery fixture불변·소유 프로세스 종료를 확인했습니다. 기존 Native 공통436/436·린트/Format/Release 실행파일·Admin380/린트/빌드와 현재 제한 범위 PostGIS 생명주기2/2+재사용 구성 요소34/34는 실제 소스/로그/산출물 해시로 재사용했습니다. 과거 PostGIS50/50 전체를 이번 후보 합격으로 승격하지 않습니다.

새 제품 결함이 확인되지 않아 제품 소스와25언어 next 원고를 유지했습니다. 과거 정본2116개·샘플242·기존 변경·데이터·초안/복구 키·캐시를 보존했습니다. 원시 lock capability는 private 원본에 보존하고 공개 응답/ZIP에는 대체 표기를 사용했습니다. 권한 오류·lock locator·XML/미디어 계약 차이와 전체 확장/community·성능/내구성·독립 QA·전체 제품 완료는 남아 있습니다. 현재 제한 범위 바인딩은20개, 다음 생성 항목은 **ASSESS-STORE-002**입니다. 단계별 추가 지시를 기다리지 않고 이 순서로 이어갑니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 수행하지 않았습니다.

근거: resources/verification/wfs-routed-native0098-20261101/{RESULT.ko.md,summary.json,gate-reuse.json,raw-evidence-manifest.json,checkpoint.json,final-audit.json}.

## Native0098 WFS 레거시 쓰기 연속 검증 — 2026-11-01

**SCOPED_LEGACY_WRITE_CURRENT_REVALIDATED · A-WFS-LEGACY-WRITE-PROFILES**. 기준 커밋57116a3/0.2.32·현재 Native0098e374와 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 실제 입력·산출물 해시로 확인했습니다. 소유 PostGIS 경로/마커·빈 포트를 확인하고 새 전용 DB/역할·카탈로그·루프백 Server/GeoServer에서 검증했습니다. 두 서버 각각 WFS1.0/1.1 matrix108·Capabilities12·geometry/FID10·소유권/원자성24·잠금 소유자 commit16, 두 서버 SQL CHECK 롤백12건을 통과했습니다. 선택 판정60일치/기존 권한 오류 응답48차이를 보존했습니다.

비관리자 DB 역할은 feature/sequence/lock DML만 허용하고 schema CREATE·DB/역할 생성·관리 권한은 거부합니다. DB DDL은 검증 소유자가 별도 적용했습니다. 최종 feature lock/변경 permit0·기존 discovery fixture불변·소유 프로세스 종료를 확인했습니다. 기존 Native 공통436/436·린트/Format/Release 실행파일·Admin380/린트/빌드와 현재 제한 범위 PostGIS 생명주기2/2+재사용 구성 요소34/34는 실제 소스/로그/산출물 해시로 재사용했습니다. 과거 PostGIS50/50 전체를 이번 후보 합격으로 승격하지 않습니다.

새 제품 결함이 확인되지 않아 제품 소스와25언어 next 원고를 유지했습니다. 과거 정본2011개·샘플242·기존 변경·데이터·초안/복구 키·캐시를 보존했습니다. 원시 lock capability는 private 원본에 보존하고 공개 응답/ZIP에는 대체 표기를 사용했습니다. 권한 오류·lock locator·XML/미디어 계약 차이와 전체 확장/community·성능/내구성·독립 QA·전체 제품 완료는 남아 있습니다. 현재 제한 범위 바인딩은19개, 다음 생성 항목은 **A-WFS-ROUTED-WRITE-PROFILES**입니다. 단계별 추가 지시를 기다리지 않고 이 순서로 이어갑니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 수행하지 않았습니다.

근거: resources/verification/wfs-legacy-native0098-20261101/{RESULT.ko.md,summary.json,gate-reuse.json,raw-evidence-manifest.json,checkpoint.json,final-audit.json}.

## Native0098 WFS 전역 서비스 수준 연속 검증 — 2026-11-01

**SCOPED_WFS2_GLOBAL_LEVELS_CURRENT_REVALIDATED · A-WFS-GLOBAL-SERVICE-LEVELS**. 기준 커밋57116a3/0.2.32·현재 Native0098e374와 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 실제 입력·산출물 해시로 확인했습니다. 소유 PostGIS 경로/마커·빈 포트를 확인하고 새 전용 DB/역할·카탈로그·루프백 Server/GeoServer에서 검증했습니다. 두 서버 각각96사례·선택 판정68일치/기존28차이, 실제 SQL CHECK 롤백6건·정규 XML설정6건·조회 사용자 사전조회·재시작/전역상속6조건·동시60요청을 통과했습니다. BASIC·TRANSACTIONAL·COMPLETE의 광고/실제 DML/잠금 동작과 설정 보존을 확인했습니다.

비관리자 DB 역할은 feature/sequence/lock DML만 허용하고 schema CREATE·DB/역할 생성·관리 권한은 거부합니다. DB DDL은 검증 소유자가 별도 적용했습니다. 최종 feature lock/변경 permit0·기존 discovery fixture불변·소유 프로세스 종료를 확인했습니다. 기존 Native 공통436/436·린트/Format/Release 실행파일·Admin380/린트/빌드와 현재 제한 범위 PostGIS 생명주기2/2+재사용 구성 요소34/34는 실제 소스/로그/산출물 해시로 재사용했습니다. 과거 PostGIS50/50 전체를 이번 후보 합격으로 승격하지 않습니다.

새 제품 결함이 확인되지 않아 제품 소스와25언어 next 원고를 유지했습니다. 과거 정본1937개·샘플242·기존 변경·데이터·초안/복구 키·캐시를 보존했습니다. 원시 lock capability는 private 원본에 보존하고 공개 응답/ZIP에는 대체 표기를 사용했습니다. 권한 오류·lock locator·XML/미디어 계약 차이와 전체 확장/community·성능/내구성·독립 QA·전체 제품 완료는 남아 있습니다. 현재 제한 범위 바인딩은18개, 다음 생성 항목은 **A-WFS-LEGACY-WRITE-PROFILES**입니다. 단계별 추가 지시를 기다리지 않고 이 순서로 이어갑니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 수행하지 않았습니다.

근거: resources/verification/wfs-global-native0098-20261101/{RESULT.ko.md,summary.json,gate-reuse.json,raw-evidence-manifest.json,checkpoint.json,final-audit.json}.

## Native0098 GeoTIFF 픽셀 기준 재검증 — 2026-11-01

**SCOPED_GEOTIFF_ANCHOR_CURRENT_REVALIDATED · A-GEOTIFF-PIXEL-ANCHOR**. 기준 커밋ed9f575/0.2.32의 Native0098e374를 소스·실행파일 해시 확인 후 그대로 사용했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9와 실제 WAR·297 JAR·런처 입력/클래스를 확인했습니다. 새 격리 카탈로그/루프백 Server·GeoServer에서 기존 검증 TIFF4종을 원본 바이트·해시 그대로 복사해 비교했고 운영 서버/데이터·원본 샘플은 변경하지 않았습니다.

Area·Point·Point와 같은 경계의 Area·NaN fixture를 사용해 지도8쌍의 RGB/알파 차이0, GetFeatureInfo24쌍의 피처 값 일치, WCS2 값8쌍/실제 셀 경계8쌍 일치를 확인했습니다. 원본 TIFF4개의 raster type·scale/tiepoint·실제 셀 경계가 기준 카탈로그와 일치합니다. Point의 중심 tiepoint126/38은0.25도 셀의 반 픽셀0.125도를 보정해 외곽125.875/38.125가 되며 같은 외곽 Area와 양쪽 렌더링도 같습니다. 이전 후보의 선택 GFI와 변화0입니다. 서비스 HTTP80요청은 양쪽에서 새로 실행했고 과거 응답은 재사용하지 않았습니다.

같은 소스/의존성/툴체인·실제 로그/산출물 해시로 현재 GeoTIFF/COG 구성 요소28/28·린트/Format·Native 공통436/436(각 ignored8)·Clippy·Format·Release 실행파일과 Admin380/린트/빌드를 재사용했습니다. 과거18/18 전체 HTTP receipt의 후보 해시를 바꾸어 승격하지 않았습니다. 새 제품 결함·회귀가 없어 실행 소스와25언어 사용자 변경 사항 원고는 유지했습니다. 기준 WCS2의 GDAL_NODATA 정수형 문자열0.0 경고는 진단으로 보존하고 전체 NoData/태그 메타데이터 동등성으로 계산하지 않았습니다.

과거 정본1897개·원본/샘플242·기존 변경·초안/복구 키·캐시·이전 실행파일·검증 원본을 보존했고 소유 Native/GeoServer를 종료했습니다. 현재 제한 범위 바인딩은17개입니다. 생성된 다음 실행 단위는 **A-WFS-GLOBAL-SERVICE-LEVELS**입니다. 회전/일반 affine·넓은 CRS/포맷·전체 coverage payload/태그·WCS1 어댑터·community COG 설정/UI·전체 제품/공식 QA는 미완료입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/geotiff-anchor-native0098-20261101/{RESULT.ko.md,summary.json,differential-analysis.json,current-results.json,current-wcs2.json,component-reuse.json,raw-evidence-manifest.json,checkpoint.json,final-audit.json}.

## Native0098 PostGIS 연결 생명주기 재검증 — 2026-11-01

**SCOPED_POSTGIS_LIFECYCLE_CURRENT_REVALIDATED · A-POSTGIS-CONNECTION-LIFECYCLE**. 기준 커밋6a1aeca/0.2.32의 Native0098e374와 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 확인했습니다. 실제 WAR·297 JAR·런처 입력/클래스와 Native 소스·실행파일 해시를 확인했고 새 루프백 PostGIS와 두 GeoServer 사본에서 검증했습니다. 기존/운영 DB·원본 샘플·OS 신뢰 저장소는 변경하지 않았습니다.

새 DB에서 연결 획득 취소·메타데이터 세션 단절2건을 Debug/Release 각각 통과했습니다. 별도로 Native/고정 JDBC TLS8쌍·JDBC 무응답 인증/TLS 제한 시간2조건·실제 HTTP25건(DB 중단·재시작·연결 종료14,Native TLS5,GeoServer TLS6)을 통과했습니다. 정상 재조회 값 일치, CA/호스트 거부·인증서 교체·잘못된 CA 뒤 같은 프로세스 복구, 비관리자 life_app 역할과 전후 행 해시 동일성을 확인했습니다. Native 연결 종료 취소와 GeoServer 관찰 결과/소요 시간은 구분해 기록했습니다.

변경 없는 PostGIS 의존성 입력·툴체인/lock·실제 로그 해시로 구성 요소34/34와 린트/Format을 재사용했습니다. 현재 Native 공통436/436(각 ignored8)·Clippy·Format·Release 실행파일과 Admin380/린트/빌드도 입력·로그·산출물 해시로 재사용했습니다. TLS8과 새 환경 의존 생명주기2/2는 새로 실행했습니다. 이전36/36 전체를 새 실행으로 계산하지 않았고 과거 PG50/50·전체 쓰기/복구/UI 검증을 승격하지 않았습니다. Java 검증 도우미의 텍스트 복사 줄바꿈으로 초기 해시가 달라져 원본 바이트를 복원했고 기존 클래스·JDBC 해시가 맞아 재컴파일하지 않았습니다. 기존 양성 JDBC 로그인5초·Native TLS연결2초·무응답 JDBC로그인1초 예산을 유지했습니다.

새 제품 결함/회귀가 없어 제품 소스와25언어 사용자 변경 사항 원고는 유지했습니다. 과거 정본1774개·원본/샘플242·기존 변경·초안/복구 키·캐시·이전 실행파일을 보존했습니다. 검증 인증서를 원래 검증용 인증서로 복원하고 소유 Native·두 GeoServer·PostGIS를 종료했습니다. 현재 제한 범위 바인딩은16개입니다. 생성된 다음 실행 단위는 **A-GEOTIFF-PIXEL-ANCHOR**입니다.

GeoTools 연결 제한은 풀 대기이고 Native는 전체 연결/초기화 제한이라는 차이, JDBC require와 Native 검증 TLS의 차이, DB 장애의 HTTP 상태/XML, 풀 reload와 새 연결 CA 적용 정책 차이는 남아 있습니다. 풀 동등성·DDL 자동 재발견·전체 WFS 쓰기/복구/UI·확장/community·전체 제품·공식 QA는 미완료입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/postgis-lifecycle-native0098-20261101/{RESULT.ko.md,summary.json,native-gates-final.json,component-reuse.json,candidate-http-results.json,tls-results.json,reference-timeouts.json,checkpoint.json,final-audit.json}.

## Native0098 PostGIS 기본키·WFS 조회 재검증 — 2026-11-01

**SCOPED_POSTGIS_PRIMARY_KEY_CURRENT_REVALIDATED · A-POSTGIS-PRIMARY-KEY-DISCOVERY**. 기준 커밋b966eb8/0.2.32의 Native0098e374를 소스·실행파일 해시 확인 후 그대로 사용했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9와 실제 WAR·297 JAR·런처 입력/클래스를 확인했습니다. 소유 PostGIS의 절대 경로·마커·종료 기록·빈 포트를 확인한 뒤 기존 검증 전용 fixture를 조회했고 GeoServer는 새 격리 data_dir에서 실행했습니다. 운영 연결·데이터는 사용하지 않았습니다.

WFS1.0·1.1·2.0 전체/FID 조회6조건에서 피처 ID·전체 속성·좌표·건수와 선택한 조회 메타데이터/CRS가 일치했습니다. 버전별 익명3조건은 양쪽401이며 피처 데이터가 노출되지 않았습니다. 실제 WFS HTTP18요청과 GeoServer REST준비4요청을 구분합니다. 기본키1열·INCLUDE2열과 비관리자 store_app 역할을 확인했고 전후 행 해시는 동일합니다. 이전 Native38의 선택된 피처/메타데이터/상태와 변화0이며 소유 Native·GeoServer·PostGIS를 모두 종료했습니다.

새 제품 결함·회귀가 없어 실행 소스와25언어 사용자 변경 사항 원고는 유지했습니다. 동일 입력의 현재 Native Debug436/Release436(각 ignored8)·Clippy·Format·Release 실행파일과 Admin380/린트/프로덕션 빌드는 실제 소스·로그·산출물 해시로 재사용했습니다. 통과한 검증을 다시 컴파일하거나 반복 실행하지 않았습니다. 공통13개·COG1개와 이번 기본키 계약을 포함한 현재 제한 범위 바인딩은15개입니다.

과거 정본1721개·원본/샘플242·기존 변경·초안/복구 키·캐시·이전 실행파일·검증 fixture를 보존했습니다. PostGIS 연결 생명주기·전체 쓰기/잠금/롤백/복구·삭제 전체UI·과거 PixelIsPoint 전체HTTP를 이번 합격으로 승격하지 않았습니다. 복합키/키 없는 관계의 전체 FID 지원, WFS2 FEATUREID 별칭, 전체 JSON/XML/GML 스키마·인증 challenge/오류 본문 동등성·확장/community·전체 제품·공식 QA는 미완료입니다. 생성된 다음 실행 단위는 **A-POSTGIS-CONNECTION-LIFECYCLE**입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/postgis-primary-native0098-20261101/{RESULT.ko.md,summary.json,results.json,pg-proof.json,candidate-delta.json,reuse-binding.json,checkpoint.json,final-audit.json}.

## Native0098 공통 계약 재검증 — 2026-11-01

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. 기준 커밋cde8a9c/0.2.32의 Native0098e374를 재빌드하지 않고 실제 소스·실행파일 해시로 확인했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9와 WAR·297 JAR·런처 입력을 확인하고 격리 Server·Admin·GeoServer에서 검증했습니다. 운영 서버·데이터는 변경하지 않았습니다.

실제 OWS627쌍은597일치·기존30차이이며 이전 후보 대비 선택 요청·정규화 판정 변화는0입니다. XML/권한/무변경 안전9·공통168·설정117+추가6·HIDE/CHALLENGE/MIXED126+추가6·워크스페이스282·레거시 기본 XML6·현재 후보 Admin HTTP63/응답 주입 Chromium3을 확인했습니다. 새 제품 회귀는 확인되지 않았고30차이는 그대로 남아 있습니다. 전체 XML/스키마/렌더링 동등성으로 확대하지 않습니다.

Native Server/WFS/OGC-common Debug436/Release436(각 ignored8)·Clippy·Format을 통과했습니다. Release 첫 컴파일의 LLVM 메모리 부족 로그를 보존하고 동시 컴파일을2에서1로 줄여 Release부터 재개했으며 성공 Debug를 반복하지 않았습니다. Release 소켓 제한/IdP 조회 실패3건은 원 로그와 성공298건을 보존한 뒤 격리 루프백 접근이 가능한 환경에서 해당3건과 미실행 WFS118건·Server 바이너리17건만 재개했습니다. 동일 입력의 Native Release 실행파일·COG 구성 요소28/28·Admin380/린트/프로덕션 빌드와 도구21은 실제 입력·산출물 해시로 재사용했습니다. 사용자 영향 소스 변경이 없어25언어 next 원고를 보존했습니다.

과거 정본1601개·원본/샘플242·기존 변경·초안/복구 키·캐시를 보존했고 소유 검증 프로세스는 종료했습니다. 새 공통13개와 기존 COG 계약을 포함한 현재 제한 범위 바인딩은14개입니다. PostGIS 연결 생명주기·전체/FID6·WFS쓰기/잠금/롤백·삭제 전체UI와 과거 PixelIsPoint 전체 HTTP 검증을 이번 후보 합격으로 승격하지 않았습니다. 전체 제품·확장/community·독립 QA는 미완료입니다. 생성된 다음 실행 단위는 **A-POSTGIS-PRIMARY-KEY-DISCOVERY**입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/reference3-cog-current-20261101/{RESULT.ko.md,summary.json,native-gates-final.json,prior-current-comparison.json,raw-evidence-manifest.json,checkpoint.json,final-audit.json}.

## COG 원본 버전 고정과 취소 보호 — 2026-11-01

**SCOPED_COG_SOURCE_IDENTITY_DEV_VERIFIED · A-COG-SOURCE-IDENTITY**. 기준 커밋e995cd2/0.2.32에서 원격 COG 읽기의 길이만 확인하던 결함과 메타데이터/데이터 재열기 사이 원본 버전 미연결, 실패 요청 미계수, 진행 중 I/O 취소 공백을 수정했습니다. 새 개발 Native 후보는0098e374이며 이전38a1ac1c 실행파일은 보존했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9 기준과 실제 WAR·297 JAR·런처 입력은 유지했습니다.

강한 ETag·원본 길이·선택적 Last-Modified를 저장소/clone/재열기에 고정하고 이후 범위에 If-Match를 보냅니다. 원본 교체·검증자 변경·누락/weak ETag·잘못된 상태/범위/길이·인코딩 응답은 차단합니다. 실패한 시도도 요청 예산에 포함하고 자동 재시도와 실패 reader의 캐시 재사용을 막습니다. 원본이 달라지면 메타데이터와 래스터 모두 거부하며 명시적으로 새 저장소를 열어야 합니다. 기존 HTTPS·모든 DNS 주소 공개 여부 검사·주소 고정·프록시/리다이렉트 금지·크기/캐시/요청 상한은 유지했습니다.

실제 loopback HTTP fault server와 RasterStore 메타데이터/데이터 API로 Debug28/Release28·Clippy/Format을 통과했고 Server 개발 Release 빌드도 완료했습니다. 4종 원본 변경·11종 잘못된 응답·헤더/본문 취소와 저장소 재사용, 동일 길이 TIFF의 새 위치/픽셀을 확인했습니다. cfg(test)에만 기존 테스트 접근을 유지했고 production API는 private HTTPS를 요청 전 거부했습니다. OS DNS blocking 호출은 백그라운드에서 마칠 수 있으나 호출자는 제한/취소 뒤 기다리지 않으며 취소된 조회는 HTTP를 시작하지 못합니다. 실제 OS resolver hang을 주입한 검증으로 확대하지 않습니다.

컴파일 인자 누락·Windows 테스트 socket의 nonblocking 상속/정리 panic·HTTP client/runtime 수명·린트·줄바꿈 실패 기록을 보존했습니다. 테스트 socket을 명시적으로 blocking 처리했고 client는 실제 요청의 runtime 안에서 생성합니다. 형식 단계의 CRLF/LF만 바뀐 입력은 정규화 해시로 확인해 성공한28/28·Clippy를 재사용하고 실패 Format/미실행 빌드부터 재개했습니다. 변경 없는 Admin380/린트/빌드는 입력/산출물 해시로 재사용했습니다. 사용자 원고25언어에 강한 ETag 필수·원본 변경 거부·취소 처리를 추가하고 이전 항목을 보존했습니다.

과거 정본1562개·원본/샘플242·기존 변경·초안/복구 키·캐시·이전 Native·운영 데이터를 보존했습니다. 이번 runtime 검증은 COG 어댑터의 실제 HTTP/디코더/API 범위입니다. 새 Native의 전체 Server·Admin·GeoServer 공통 계약이나 두 브라우저·원격 COG plugin/settings/auth 동등성으로 승격하지 않았습니다. 진정한 원본 window I/O·넓은 래스터 메타데이터/보간·Admin/생명주기·확장/community·전체 제품/공식 QA는 미완료입니다. 실제 생성된 다음 항목은 **A-REFERENCE3-REVALIDATION**입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/cog-source-identity-20261101/{RESULT.ko.md,summary.json,gates-final.json,artifact.json,raw-evidence-manifest.json,checkpoint.json}.

## Native38 PostGIS 연결 생명주기 재검증 — 2026-11-01

**SCOPED_POSTGIS_LIFECYCLE_CURRENT_REVALIDATED · A-POSTGIS-CONNECTION-LIFECYCLE**. 기준 커밋82d685e/0.2.32의 Native38a1ac1c와 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 검증했습니다. 원본 트리·297 JAR·런처15입력/클래스와 Native 입력·산출물 해시를 확인했고 새 루프백 PostGIS와 두 GeoServer 사본만 사용했습니다. 기존/운영 DB·원본 샘플·OS 신뢰 저장소는 변경하지 않았습니다.

전송/저장소 구성 요소34건과 연결 획득 취소·메타데이터 세션 단절2건이 Debug/Release 각각36건 통과했습니다. 별도로 Native/고정 JDBC TLS8쌍, JDBC 무응답 인증/TLS 제한 시간2조건과 실제 HTTP25건(DB 중단·재시작·연결 종료14,Native TLS5,GeoServer TLS6)이 통과했습니다. 정상 재조회 값이 일치했고 신뢰/호스트 거부·인증서 교체·잘못된 CA 후 같은 프로세스 복구와 전후 행 해시 동일성을 확인했습니다. Native의 연결 종료 취소와 GeoServer 관찰 결과·소요 시간을 별도로 기록했습니다.

TLS 양성 JDBC 대조의2초 로그인 예산에서08001/2265ms 실패를 보존했습니다. 진단 대조는2초/5초 모두 성공했고 양성 대조 예산만5초로 조정해 TLS 실패 단계부터 재개했습니다. 이를 제품 결함이나 TLS 거부 성공으로 계산하지 않았고 Native2초·무응답 JDBC1초 제한과 통과한 검증은 유지했습니다.

새 제품 결함/회귀가 없어 실행 소스와25언어 사용자 변경 사항 원고는 유지했습니다. 변경 없는 Native 공통436/436·Clippy·Format·Release 실행파일과 Admin380/린트/빌드를 실제 해시로 재사용했습니다. PostGIS Clippy/Format은 변경 없는 지역 의존성 입력과 원본 로그 해시로 재사용했습니다. GeoTIFF2파일 변경은 이 의존성 범위 밖입니다. 기존 PostGIS50/50이나 쓰기/잠금/복구 전체를 이번36/36과 합쳐 현재 합격으로 승계하지 않습니다.

과거 정본1443개·원본/샘플242·초안/복구 키·캐시·이전 실행파일을 보존했습니다. 소유 Native·두 GeoServer·PostGIS를 종료했고 근거를 새 receipt에 연결했습니다. GeoTools 풀 대기와 Native 전체 연결 제한, JDBC require와 Native 검증 TLS, DB 오류 상태/XML, 풀 reload와 새 연결 CA 적용 방식의 차이는 유지합니다. 풀 동등성·DDL 자동 재발견·전체 WFS 쓰기/복구/UI·확장/community·전체 제품/공식 QA는 미완료입니다. 다음 실행 단위는 **A-COG-SOURCE-IDENTITY**입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/postgis-lifecycle-native38-20261101/{RESULT.ko.md,summary.json,native-gates-final.json,candidate-http-results.json,tls-results.json,reference-timeouts.json,checkpoint.json}.

## Native38 PostGIS 기본키·WFS 조회 재검증 — 2026-11-01

**SCOPED_POSTGIS_PRIMARY_KEY_CURRENT_REVALIDATED · A-POSTGIS-PRIMARY-KEY-DISCOVERY**. 기준 커밋215d77b/0.2.32의 Native38a1ac1c를 소스·산출물 해시 확인 후 그대로 사용했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9의 코어 트리·297 JAR·런처15입력/클래스를 확인하고 새 격리 data_dir에서 실행했습니다. 기존 소유 PostGIS의 실제 경로·마커·종료 기록·빈 포트를 확인한 뒤 검증 전용 fixture를 조회했으며 운영 연결은 사용하지 않았습니다.

WFS1.0·1.1·2.0의 전체/FID 조회6조건에서 피처 ID·전체 속성·좌표·건수와 제공된 조회 메타데이터/CRS가 일치했습니다. 버전별 익명 요청3조건은 양쪽401이고 피처 데이터가 노출되지 않았습니다. 실제 WFS HTTP18요청이며 새 GeoServer 카탈로그의 REST준비4요청과 구분합니다. 기본키1열과 INCLUDE2열의 실제 인덱스, 비관리자 store_app 역할을 확인했고 검증 전후 행 해시가 동일했습니다. 소유 Native·GeoServer·PostGIS는 모두 종료했습니다.

제품 코드에서 새 결함·회귀는 확인되지 않았으므로 실행 소스와25언어 릴리스 노트를 변경하지 않았습니다. 변경 없는 현재 후보의 Native Debug436/Release436(각 ignored8)·Clippy·Format·Release 실행파일과 Admin380/린트/프로덕션 빌드는 실제 입력·로그·산출물 해시를 검증해 재사용했습니다. 과거 PostGIS50/50·연결 생명주기·실제 쓰기/잠금/롤백/복구·전체 UI 인수를 현재 후보 합격으로 승계하지 않았습니다.

이번 기본키 receipt를 새 근거에 연결했고 기존 공통13개와 PixelIsPoint 계약을 유지해 현재 제한 범위 바인딩은15개입니다. 과거 정본1391개·원본/샘플242·기존 변경·초안/복구 키·캐시·이전 실행파일·DB fixture를 보존했습니다. 다음 생성 순서는 **A-POSTGIS-CONNECTION-LIFECYCLE**입니다. 복합키/키 없는 관계의 전체 FID 지원, WFS2 FEATUREID별칭, 전체 JSON/XML/GML 스키마·인증 challenge·오류 본문 동등성과 확장/community·전체 제품·공식 QA는 미완료입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/postgis-primary-native38-20261101/{RESULT.ko.md,summary.json,results.json,pg-proof.json,reuse-binding.json,checkpoint.json}.

## Native38 공통 계약 재검증 — 2026-11-01

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. 기준 커밋3c59b99/0.2.32의 소스와 Native38a1ac1c를 그대로 사용했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9의 코어 트리·297 JAR·런처15입력/클래스를 재확인하고 새 data_dir/격리 상태에서 실행했습니다. 운영 서버/데이터는 변경하지 않았습니다.

실제627쌍은597일치/기존30차이이며, 이전 후보 대비 선택 요청·판정 변화는0입니다. 전체 XML/스키마/지도 동등성으로 확대하지 않습니다. XML/권한/무변경 안전9·공통168·설정117+추가6·HIDE/CHALLENGE/MIXED126+추가6·워크스페이스282·레거시 XML 기본 설정6·같은 후보의 Admin HTTP63/응답 주입 Chromium3이 통과했습니다. 새로운 제품 회귀는 확인되지 않았고 기존30차이는 B단계 미디어/정상 데이터 프로파일 등 잔여 범위로 보존했습니다.

GeoTIFF 의존성 변경으로 무효화된 공통 구성 요소(Server/WFS/OGC)의 Debug436/Release436(각 ignored8)·Clippy·Format을 새로 통과했습니다. Native38 Release 실행파일은 실제 SHA/입력 동일성을 검증해 재사용했고 재빌드하지 않았습니다. 변경 없는 Admin380/린트/빌드(Jra2X8), GeoTIFF18/18와 로드맵 도구21검사도 원본 로그·입력·산출물 해시를 확인해 재사용했습니다. 실제 도구는 Rust1.99.1/Node24.22.2이며 SDK 세부 버전을 이전 기록에서 복사해 현재 사실로 주장하지 않았습니다.

입력 감사에서 비교 JSON8개가 원본과 공백 정규화본의 바이트 차이로 구분되지 않던 준비 문제를 확인했습니다. 기존 정규화 장부의 원문/검토 SHA와 JSON 의미가 같음을 확인해 새 작업 사본만 정확한 원문으로 복원한 뒤 실패한 입력 감사부터 재개했습니다. 이전 근거 파일은 변경하지 않았습니다. 사용자 영향 소스 변경이 없어 기존25언어 릴리스 노트도 그대로 보존했습니다.

현재 공통13개 receipt를 새 후보에 연결하고 유효한 PixelIsPoint 계약을 유지해14개 제한 범위 단위가 바인딩됐습니다. 실제 PostGIS 연결 생명주기/기본키 WFS6·쓰기/잠금/롤백·전체 연결 삭제 UI 인수는 이번에 실행하지 않았으므로 이전 후보 결과를 승계하지 않았습니다. 다음 생성 순서는 A-POSTGIS-PRIMARY-KEY-DISCOVERY입니다. COG 원본 일관성·원본 창 단위 I/O·설정/인증, 확장/community와 전체 제품/공식 QA는 여전히 미완료입니다.

과거 정본1277개·원본/샘플242·기존 변경·초안/복구 키·캐시·실행파일을 보존하고 모든 소유 Native/Admin/브라우저/GeoServer를 종료했습니다. PostGIS·패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/reference3-raster-current-20261101/{RESULT.ko.md,summary.json,gate-records.json,component-gate-reuse.json,checkpoint.json}.

## GeoTIFF·COG 계약 검토와 PixelIsPoint 수정 — 2026-11-01

**ASSESS-STORE-003 · SCOPED_GEOTIFF_ANCHOR_DEV_VERIFIED**. 기준 커밋441bb28/0.2.32의 미커밋 후보이며 새 Native38a1ac1c를 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9와 대조했습니다. 원본 Java7파일·Rust·REST/OWS·Admin·검증/미검증 범위를9계약 묶음으로 연결했습니다. STORE-003 전체는 부분 구현입니다.

확인한 제품 결함은 PixelIsPoint의 sample-centre tiepoint를 cell-edge 경계로 바꾸지 않아 발생한 반 픽셀 지리참조 오류입니다. 기본/PixelIsArea를 유지하고 Point를 보정했으며, 0이 아닌 raster tiepoint와 동등한 Area/Point 데이터의 nearest/bilinear/grid 값도 검증했습니다. 실제 HTTP에서 Point32×24의576픽셀 차이가0, 값 조회 불일치5조건이0, WCS2 유효 경계 불일치2조건이0이 됐습니다. 지도 RGB/알파8쌍·GFI 값24쌍·WCS2 원시 값8쌍/경계8쌍은 일치했으며, 변경 없는 기준 응답40개를 바이트/입력 해시 확인 후 재사용했습니다. 전체 PNG/XML/TIFF 메타데이터 바이트 동등성 주장은 아닙니다.

변경 구성 요소 GeoTIFF Debug18/Release18·Clippy와 Server Release 개발 빌드가 통과했습니다. 최초 Debug14성공을 유지하고 loopback 제한 실패2건만 권한 환경에서 재검사한 뒤 미실행 통합/문서 검사부터 이어갔습니다. 변경 없는 Admin380/린트/빌드는 실제 입력·산출물 해시로 재사용했고 새 브라우저 인수로 승격하지 않았습니다. 새 전체 Native 공통 검증은 별도이며 이전 후보 receipt를 새 후보에 맞춰 해시만 바꾸지 않았습니다.

COG는 HTTPS/public-DNS/redirect/proxy 제한과 기존 실제 범위 디코드 검사를 유지했지만 전체 호환이 아닙니다. 현재 선택한 전체 이미지/overview를 읽은 뒤 창을 자르며, 진정한 원본 window I/O와 범위 간 entity identity 고정은 미완료입니다. 고정 런타임에는 ImageIO COG JAR만 있고 community CogSettings/입력 변환기는 없어 설정·인증·클라우드 계약은 실행 비교하지 않았습니다. 넓은 GeoTIFF 메타데이터/CRS/NoData/압축·보간, COG 원본 일관성/설정, 실제 Admin 업무와 원본 생명주기를 명시적 백로그로 남겼습니다. WCS1.0 adapter/식별자 진단도 성공으로 계산하지 않았습니다.

호환성 표는 생성기와 고정 커밋 POM/REST 입력에서 재생성했습니다.221개 ID와 core97/extension57/future67을 유지하고 미해결 버전 placeholder를 동일한3.1.0-SNAPSHOT으로 해소했습니다. 기존 생성기의 canonical tastegeo- crate 접두사와 로드맵 단계 판정 불일치를 수정해 Python회귀21건을 통과했습니다.25언어 사용자 변경 사항을 추가하고 이전 노트를 보존했습니다.

과거 정본1202개·원본/샘플242·초안/복구 키·기존 변경과 이전 실행파일을 보존했습니다. 기존 샘플 TIFF29개는 Point 타입이 아니지만 이를 과거 지도 전체 재검증으로 계산하지 않습니다. 모든 소유 Native2개·GeoServer를 종료했으며 PostGIS/운영 서버는 실행·변경하지 않았습니다. 새 소스 후보의 다음 게이트는 A-REFERENCE3-REVALIDATION입니다. A단계/전체 제품/공식 QA는 미완료이며 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/store003-20261101/{RESULT.ko.md,contract-map.json,assess-store-003-review.json,summary.json,differential-analysis.json,checkpoint.json}.

## 현재 후보의 혼합·다중 저장소 WFS 쓰기 검증 — 2026-11-01

**SCOPED_ROUTED_WRITE_CURRENT_REVALIDATED · A-WFS-ROUTED-WRITE-PROFILES**. 커밋9f2f83a/0.2.32의 Native5f130f7c와 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 사용했습니다. 새 전용 PostGIS DB 두 개·공유 백엔드 두 저장소·SELECT 전용 저장소와 원본 샘플의 사본에서 WFS1.0/1.1/2.0의 실제 대상 선택·CRUD·잠금·해제·권한·커밋·롤백198조건/제품이 통과했습니다. 여섯 스키마의 실제 앱 권한을 확인했고, reader의 정상 조회 성공을 별도로 확인했습니다.

선택 응답은117일치/81차이입니다. 권한 오류 형식72·독립 DB 쓰기 사전 거부3·기존 WFS 오류 형식6이며 완전한 응답 동등성은 아닙니다. 같은 백엔드 두 저장소의 원자성을 확인했고, Native의 독립 DB 변경 요청은 첫 쓰기 전에 거부됐습니다. GeoServer는 독립 DB 양쪽을 변경할 수 있지만 Native에 분산 커밋을 구현했다고 표시하지 않습니다. 응답 FID와 대상 DB18쌍 및 같은FID HTTP조회18건, 두 쓰기 계정의 잠금 소유권33조건도 통과했습니다. 타 계정 잠금 해제에 대한 Native의 보호는 유지했습니다.

현재 복구 안전성17조건을 확인했습니다. 유일한 쓰기 백엔드에서는 데이터/처리 결과 원자성, 동일 키 재시도·조회, 응답 유실·프로세스 재시작, 실패 후 원래 키 재사용과 타 계정 조회 차단이 유지됐습니다. 여러 독립 쓰기 백엔드의 execute/lookup/generation은 키를 나누거나 임의의 DB로 실행하지 않고 차단했습니다. 이는 기존 키 안전성 검증이며 다중 DB 복구·복원 조정 구현 완료가 아닙니다. 과거 원본 키의 역사 근거를 새 후보 실행으로 바꿔 쓰지 않았습니다.

새 제품 실행 소스 결함은 발견되지 않았습니다. 준비 스크립트의 SQL 문자열 구문과 기준 서버 준비 대기만 수정했으며, 완료된 업무 게이트는 반복하지 않았습니다. Rust/TS·25언어 사용자 릴리스 원고를 보존하고 Native Debug436/Release436(각 ignored8), PostGIS50/50, Admin380/린트/빌드의 입력·로그·산출물 해시를 확인해 재사용했습니다. 이전 공통13·생명주기·기본키·전역 수준·레거시 receipt도 유지했습니다.

역사 정본1123개·원본·샘플242·초안/복구 키·캐시·기존 변경을 보존했습니다. 이전 기본키 fixture 데이터 해시는 유지됐고, 실제 쓰기는 새 시험 DB 두 개에만 발생했습니다. feature 잠금/변경 permit0을 확인한 뒤 소유 Native3개·GeoServer·PostGIS를 종료했습니다. 다음 생성 로드맵 항목은 ASSESS-STORE-003(GeoTIFF·COG 계약 검토)입니다. 전체 A단계·제품·외부 QA 인수 완료는 아니며 패키지·설치·운영 배포·버전/태그·커밋/푸시는 수행하지 않았습니다.

근거: resources/verification/wfs-routed-current-20261101/{RESULT.ko.md,summary.json,checkpoint.json,followup-profiles.json}.

## 현재 후보의 WFS 레거시 쓰기 검증 — 2026-11-01

**SCOPED_LEGACY_WRITE_CURRENT_REVALIDATED · A-WFS-LEGACY-WRITE-PROFILES**. 커밋0e9f0d3/0.2.32, Native5f130f7c를 재사용하고 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 새 data_dir로 실행했습니다. 새 전용 PostGIS DB의 독립 스키마와 최소권한 역할에서 WFS1.0/1.1 BASIC·TRANSACTIONAL·COMPLETE의 실제 CRUD·XML 잠금108조건/제품, Capabilities12쌍, GML2/3 좌표·FID 왕복10조건/제품을 확인했습니다. 실제 조회에 성공한 reader와 익명 쓰기/잠금 거부를 확인했습니다.

Capabilities12쌍은 일치했고, 업무 선택 응답108쌍은60일치/48권한 오류 형식 차이입니다. 추가 KVP·두 쓰기 계정·소유권·원자성24조건/제품과 익명 잠금 거부·소유 토큰 저장·커밋 후 잠금 해제16조건/제품을 통과했습니다. Native는 타 계정의 잠금 해제를 차단하지만 GeoServer는 허용하는 기존 보호 차이를 유지했습니다. 이 차이를 동등성으로 계산하거나 Native 권한을 완화하지 않았습니다.

실제 SQL CHECK 실패는 Native/GeoServer 각각4건이며, 두 버전×세 수준×두 제품의 롤백12조건에서 각 요청 전후 DB 스냅샷이 같았습니다. 모든12조건 통과 후 전체 행 대조가 의도된 소유권 보호 차이의 seed 상태와 재투영의 sub-ULP 차이 때문에 실패했습니다. 실패 상태를 보존하고 최종 비교만 의미별로 정정·재개했습니다. 투영 좌표는 명시적1e-7 허용 오차이며 바이트 동등성 주장이 아닙니다. 최초 준비 단계의 sandbox 루프백/프로세스 종료 후에도 소유 cluster만 재시작하고 DB 생성 이전 단계부터 이어갔습니다.

새 제품 실행 소스 결함은 발견되지 않아 Rust/TS·25언어 릴리스 원고를 변경하지 않았습니다. 동일 입력·로그·산출물 해시를 대조해 Native Debug436/Release436(각 ignored8), PostGIS50/50, Admin380/린트/빌드를 재사용했습니다. 기존 공통13·생명주기·기본키·전역 서비스 수준 receipt를 보존하고 이번 레거시 receipt만 갱신했습니다. 전체 GML/출력 형식·오류·라우팅/다중 DB·UI/외부 인수는 완료가 아닙니다.

원본·샘플·초안/복구 키·캐시·역사 정본1025개를 보존했습니다. 기존 기본키 fixture 데이터 해시는 변하지 않았고 실제 변경은 새 시험 DB에만 발생했습니다. 활성 feature 잠금/변경 permit0을 확인하고 소유 Native·GeoServer·PostGIS를 종료했습니다. 다음 로드맵 항목은 A-WFS-ROUTED-WRITE-PROFILES입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/wfs-legacy-current-20261101/{RESULT.ko.md,summary.json,checkpoint.json,followup-profiles.json}.

# TasteGeo release readiness

## 현재 후보의 WFS 전역 서비스 수준 검증 — 2026-11-01

**SCOPED_WFS2_GLOBAL_LEVELS_CURRENT_REVALIDATED · A-WFS-GLOBAL-SERVICE-LEVELS**. 커밋77ef642/0.2.32, Native5f130f7c를 그대로 사용하고 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 새 사본에서 실행했습니다. 기존 소유 cluster 안에 새 전용 DB를 만들고, 관리자/DB/역할/스키마 생성 권한이 없는 앱 역할로 두 제품 각각96개 업무 조건을 확인했습니다. BASIC·TRANSACTIONAL·COMPLETE의 설정·세 버전 Capabilities·실제 추가/수정/삭제·두 잠금 방식·반환·토큰 없는 쓰기 거부·조회 전용/익명 쓰기 거부를 확인했습니다. 조회 전용 사용자가 실제 조회에 성공하는지도 별도로 검증했습니다.

선택 응답은68일치/28차이(권한 오류 형식24·잠금 locator4)이며 전체 응답 동등성을 뜻하지 않습니다. 실제 PostgreSQL CHECK 위반은 Native/GeoServer 각각2건의 SQL 실패를 확인했고, BASIC 사전 거부를 포함한 롤백6조건에서 선행 수정이 남지 않았습니다. 정식 .xml 입력·JSON 조회·부분 갱신/잘못된 입력 보존6조건, Native의 수준별 재시작/권한/가상경로 대체6조건 및 동시60요청도 통과했습니다. 기능 광고와 명시적 잠금 호출의 허용 수준은 기준3.x처럼 별도로 취급했습니다.

검증 준비의 오래된 사용자 REST 경로, 잠금 마이그레이션 누락, 소유권 이전 후 시퀀스 권한 누락을 수정했습니다. 실패 자료를 보존하고 잘못된 DB 권한으로 실패한 업무 게이트만 올바른 최소권한 환경에서 재개했습니다. 서비스 수준 업무의 새 회귀는 없었으며 실행 소스와25언어 변경 사항 원고를 보존했습니다. 유효한 Native Debug436/Release436(각 ignored8), PostGIS50/50, Admin380/린트/빌드는 실제 입력·로그·산출물 해시를 확인해 재사용했습니다.

REST의 추가 미해결 차이는 B-OWS-DATA-MEDIA-PROFILES에 연결했습니다. XML 본문을 .json 경로로 보내면 GeoServer200/Native415이며, 잘못된 XML enum은 GeoServer500/Native400입니다. Native의 기존 명시적 접미사/입력 형식 계약은 유지했고 정식 .xml 경로는 양쪽에서 성공했습니다. 이 두 프로파일이나 기존28차이를 해결 완료로 표시하지 않습니다. 레거시 실제 쓰기·혼합/다중 백엔드 원자성·전체 UI/복구 인수도 별도입니다.

현재 글로벌 수준 receipt만 새 후보에 연결하고 기존 공통13·PostGIS 생명주기·기본키 근거를 유지했습니다. 기존 데이터·원본·샘플·초안/복구 키·역사 정본950개·캐시를 보존했습니다. 기존 기본키 fixture 행 해시는 유지됐고 실제 변경은 새 시험 DB에만 발생했습니다. 모든 소유 프로세스와 활성 잠금/변경 permit을 정리했습니다. 다음 생성 순서는 A-WFS-LEGACY-WRITE-PROFILES입니다. 전체 A단계/제품/공식 QA 완료가 아니며 패키지·설치·운영 배포·버전/태그·커밋/푸시는 수행하지 않았습니다.

근거: resources/verification/wfs-global-current-20261101/{RESULT.ko.md,summary.json,checkpoint.json,followup-profiles.json}.

## 현재 후보의 PostGIS 기본키·WFS 조회 검증 — 2026-11-01

**SCOPED_POSTGIS_PRIMARY_KEY_CURRENT_REVALIDATED · A-POSTGIS-PRIMARY-KEY-DISCOVERY**. 커밋3e7f5f0/0.2.32의 Native5f130f7c를 소스·산출물 해시 확인 후 재사용했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9의 새 사본과 소유 PostGIS에서 WFS1.0·1.1·2.0 전체/FID6조건을 실제로 비교했습니다. FID·전체 속성·좌표·건수와 공통 조회 메타데이터/CRS가 일치했고, 각 버전의 익명 요청도 양쪽401/데이터 비노출로 확인했습니다. 실제 WFS요청18건이며 REST준비4건은 별도입니다.

실제 PK1열+INCLUDE2열 인덱스와 비관리자 DB역할을 확인했습니다. 검증 전후 테이블 행 해시가 같고 소유 Native·GeoServer·PostGIS는 모두 종료했습니다. 현재 소스가 유지된 PostGIS Debug50/Release50·Clippy/빌드, 공통 Debug436/Release436(각 ignored8 별도), Admin380/린트/빌드 및 기존 공통13개 근거는 해시 확인 후 재사용했습니다. 제품 재컴파일·재패키징이나 통과한 전체 검사의 반복은 수행하지 않았습니다.

기존 기본키 수정이 현재 후보에서도 정상 동작했고 새 제품 결함은 발견되지 않아 실행 소스와25언어 사용자 변경 사항 원고를 보존했습니다. 현재 기본키 receipt만 새 근거로 연결합니다. 복합키/키 없는 관계의 전체 FID 지원, WFS2 FEATUREID별칭, 전체 JSON/XML/GML 및 쓰기·복구·관리 UI 인수는 이 결과로 승격하지 않습니다. 기존 변경·원본·샘플·복구 키·역사 근거·운영 데이터를 보존했습니다.

생성된 다음 실행 단위는 A-WFS-GLOBAL-SERVICE-LEVELS의 현재 후보 실제 쓰기 재검증입니다. 이후 레거시·다중 저장소 쓰기, B단계 응답/자료형/복합키 차이, 관리·복구·확장/community·통합 인수가 남습니다. 전체 제품/공식 QA 완료가 아니며 패키지·설치·운영 배포·버전/태그·커밋/푸시는 수행하지 않았습니다.

현재 근거·재개 지점: resources/verification/postgis-primary-current-20261101/{RESULT.ko.md,summary.json,checkpoint.json}. 기존 후보의 역사적 기록은 수정하지 않았습니다.

## 현재0.2.32 후보의 GeoServer3.x 공통 계약 재검증 — 2026-11-01

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. 커밋93b16ca/0.2.32, Native5f130f7c와 Admin Jra2X8n7RyXMt9HfjrTeo의 실제 입력·산출물 해시를 확인해 재사용했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a와 WAR fbf8bbc9의 코어 트리·JAR297·런처를 다시 확인하고 새 격리 사본에서 실행했습니다. 다른 버전/커밋이나 extension/community 전체의 검증으로 확대하지 않습니다.

실제627쌍은597일치/기존차이30, 이전 후보와 선택 판정 변화0입니다. XML/권한/상태 보존9, 공통168·설정117/후속6·가시성126/후속6·워크스페이스282·레거시 기본XML6, 현재 Native/Admin HTTP63·실제 Chromium 응답 격리3을 확인했습니다. 전체 XML/XSD·이미지 RGB 또는 전체 편집 GUI 인수의 성공 수가 아닙니다.

Server·WFS·OGC 공통 구성 전체 Debug436·Release436(각 ignored8 별도), Clippy/Format 통과. 변경되지 않은 Admin380/린트/빌드·PostGIS Debug50/Release50/TLS8쌍과 로드맵 도구20은 입력·로그·산출물 해시를 확인해 재사용했습니다. 새 제품 결함이 확인되지 않아 제품 소스와25언어 사용자 변경 사항 원고는 보존했습니다. 공통13개 단위만 현재 후보로 새로 연결하고 기존 PostGIS 생명주기 receipt의 유효성도 확인했습니다. 역사 정본787개·샘플242·캐시·운영 데이터는 보존했고 소유 프로세스는 모두 종료했습니다.

생성된 다음 실행 단위는 A-POSTGIS-PRIMARY-KEY-DISCOVERY입니다. 현재 PostGIS 직접 저장소 검증50건은 유효하지만 기존 기본키 계약의 전체 Native WFS6조건은 새 후보로 재검증하지 않았으므로 자동 승격하지 않습니다. 실제 WFS 쓰기198·복구·삭제UI10도 미재검증입니다. 전체 A단계/제품/공식 QA 완료가 아니며, 패키지·설치·운영 배포·버전/태그·커밋/푸시는 수행하지 않았습니다.

근거와 재개 지점: resources/verification/reference3-current-20261031/{RESULT.ko.md,summary.json,checkpoint.json}. 기존 기록을 수정하지 않고 현재 판정과 분리했습니다.

## PostGIS 연결 생명주기 — 2026-10-31

**SCOPED_POSTGIS_LIFECYCLE_DEV_VERIFIED · A-POSTGIS-CONNECTION-LIFECYCLE**. e33a5a7에서 시작했고 다른 세션의 출시 준비0134543/0.2.32를 보존했습니다. 새 Native5f130f7c와 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 구분해 검증했습니다. TCP만 제한하던 경로의 TLS·인증 전체 제한, 연결 획득/세션 준비/BEGIN의 요청 취소, 최초 세션 종료 후 직접 저장소 스키마 힌트 실패를 수정했습니다. 프로세스 전용 CA 파일과 검증을 유지한 인증서 교체를 지원합니다. 실제 WFS는 이전에도 상위 스키마 캐시로 복구됐으므로 이 부분은 새 HTTP 결함 수정으로 계산하지 않습니다.

적용 구성 전체 Debug50·Release50, Native/고정 JDBC TLS8쌍·무응답 JDBC2조건, 실제 DB 중단/재시작·요청 종료/재조회14·Native TLS5·GeoServer TLS6을 확인했습니다. Clippy/Format·개발 Release Server 빌드 통과. Admin380/린트는 버전 외 의미·의존성/산출물 해시를 검증해 재사용했고 버전 입력이 바뀐 Admin production-equivalent 빌드는 별도 갱신했습니다. 현재 문서·receipt는 resources/verification/postgis-lifecycle-20261031에 연결했습니다.

GeoTools 풀 대기 제한과 Native 전체 연결 제한, HTTP 연결 종료 뒤 SQL 취소 시점 및 DB 장애 예외 응답은 동등하다고 주장하지 않습니다. Native는 잠금 대기 SQL을 약113ms에 취소했고 GeoServer는 관찰한 약5.7초 동안 유지했습니다. 인증서 오류·호스트 불일치는 실제 TLS 원인으로 거부됨을 확인했습니다. 운영 데이터·원본·복구 키·과거505개 정본·캐시를 보존했고 소유 프로세스만 종료했습니다. 이전 후보의 공통/WFS 쓰기/복구 근거는 역사적 기록이며 현재 후보 전체의 합격으로 재연결하지 않습니다. 전체 STORE-001/A단계/제품/공식 QA 완료가 아니며 패키지·설치·운영 배포는 이번 세션에서 실행하지 않았습니다.

생성된 로드맵의 다음 실행 단위는 A-REFERENCE3-REVALIDATION입니다. 새 전송/저장소 소스와 동시 세션의 버전 변경으로 기존 후보 receipt가 무효화된 상태이며, 확인된 새 공통 회귀 실패를 의미하지 않습니다. 이번 생명주기 receipt만 현재 후보에 연결합니다.

## 새 Native의 GeoServer3.x 공통 계약 재검증 — 2026-10-31

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. 기준 커밋 `2e14c0b`, 버전0.2.31과 Native `81747d8f998558492ee0cc10baeda8b70545fad60c9725c0b781e6df391da057`를 보존했습니다. 소스 입력과 실행 파일 해시가 유지돼 개발 Release 실행 파일을 재빌드하지 않았습니다. GeoServer3.1.0-SNAPSHOT/43aad8a와 WAR fbf8bbc9의297 JAR·코어 트리·런처 바이트를 재확인하고 새 격리 사본에서 비교했습니다. extension/community와 원본 전체의 호환성은 확대하지 않았습니다.

공통627쌍은597일치/기존차이30이며 이전 후보와 선택 판정 차이는0입니다. 전체 XML/XSD·지도 RGB 동등성의 합격 수가 아닙니다. XML/권한/상태 보존9, 공통168·설정117·가시성126/후속6·워크스페이스282·legacy 기본 XML6, 새 Native/Admin HTTP63·응답 주입 실제 브라우저3을 확인했습니다. Windows Node loader URI와 격리 advertised origin 준비 실패는 기록하고 실패 단계만 재개했습니다.

Native 세 구성 요소 전체 Debug436·Release436(각 미실행8건 별도), 해당 전체 Clippy/Format을 현재 소스로 수행했습니다. 이미 유효한 Admin380·린트/빌드와 PostGIS Debug/Release42를 해시 확인 후 재사용했습니다. 실제 PostGIS WFS 쓰기198·FID/DB·잠금/복구 및 연결 삭제 UI10을 이번 실행으로 재인증하지 않았습니다. 이전 기록과 실행 파일은 보존합니다. 공통13개 단위만 새 후보 receipt로 연결하고 나머지 미검증 단위는 남깁니다.

로드맵 검증기가 receipt의 기준 버전·커밋을 검사하지 않던 결함을 재현·수정했습니다. 해시/게이트가 같아도 누락·다른 주버전·동일 버전의 다른 커밋을 거부하고, 기준 근거 파일이 연결된 경우 존재·SHA256·프로젝트 경계를 확인합니다. 도구 회귀20건 통과. 제품 런타임 소스 변경은 없고 사용자 변경 사항 원고도 보존했습니다.

근거: resources/verification/reference3-common-20261031/RESULT.ko.md. 생성된 로드맵의 다음 실행 단위는 A-POSTGIS-CONNECTION-LIFECYCLE입니다. 실제 DB 쓰기의 A-WFS-GLOBAL-SERVICE-LEVELS 및 legacy/routed·복구 재검증도 미완료로 유지하고 생성기의 의존성·위험 순서를 따릅니다. 전체 A단계·제품 완료나 공식 QA 합격은 아닙니다. 소유 Native/Admin/GeoServer를 종료했고 운영 데이터·기존 변경·키·과거 근거·캐시를 보존했습니다. 패키지·설치·운영 배포·버전/태그 변경·커밋/푸시는 수행하지 않았습니다.

## PostGIS 공통 계약 대조·기본키 안전성 — 2026-10-31

**SCOPED_POSTGIS_PRIMARY_KEY_DEV_VERIFIED · ASSESS-STORE-001**. 기준 커밋 `57e1847`에서 STORE-001을15개 외부 계약으로 분해하고 Java ResourcePool·REST 두 Controller의 고정 객체와 GeoTools JDBC JAR 해시를 연결했습니다. 기준 GeoServer3.1.0-SNAPSHOT/43aad8a와 실행 WAR fbf8bbc9는 구분합니다. 전체 STORE-001/제품 완료가 아닙니다.

PostGIS 기본키 탐색이 INCLUDE payload 열을 복합키로 오인하던 문제와 자동 탐색이 복합키 일부를 피처 ID로 사용하던 문제를 수정했습니다. 실제 단일 기본키의 첫 키 열만 사용하며 복합키/키 없는 관계는 현재 프로파일에서 명시적으로 거부합니다. 최소권한 DB 역할에서 단일/카탈로그 조회, 값 변경 후 ID 유지,1행 수정·롤백과 거부를 검증했습니다. 영속 형식·운영 스키마·복구 키 변경은 없습니다.

PostGIS 구성 요소 Debug42·Release42·전체 해당 Clippy/Format·서버 개발 Release build를 확인했습니다. 초기 C 로캘의 Unicode 실패는 남기고 해당1건만 별도 ICU DB에서 재검증했습니다. Debug32건과 나머지 성공 게이트를 재실행하지 않았습니다. 정상 서버 빌드의 오래된 WFS 메타데이터로 발생한 E0425는 소스 바이트/캐시를 보존한 채 해당 의존성만 무효화해 빌드부터 재개했습니다. Native SHA256 `81747d8f998558492ee0cc10baeda8b70545fad60c9725c0b781e6df391da057`입니다. GeoServer WFS1.0/1.1/2.0 조회13건 중 Native의 지원 INCLUDE 경로6쌍이 ID·속성·기하 일치하며 익명 요청1건을 거부했습니다. 앞선5쌍은 재사용하고 마지막 ID 조회는 양쪽에 표준 RESOURCEID를 보냈습니다. WFS2 FEATUREID 별칭은 기준200/Native400으로 원문을 보존하고 B-OWS-DATA-MEDIA-PROFILES에 남겼습니다. 복합키의 원본 동작6건도 미구현 경계로 보존합니다.

Admin631 입력·3869 산출물과 기존380검사의 로그 해시가 같아 재사용했습니다. 새 브라우저 인수는 수행하지 않았습니다. 기존17개 통합 receipt는 이전 후보에 고정된 역사 근거로 보존하며, 새 소스 전체의 합격으로 재연결하지 않습니다. 새 기본키 계약만 현재 후보로 증명합니다. 생성된 로드맵의 첫 실행 단위는 A-REFERENCE3-REVALIDATION 재검증입니다. 이전 후보 통합 기록을 새 후보로 조용히 승격하지 않고, 해당 공통 계약 재검증 이후 A-POSTGIS-CONNECTION-LIFECYCLE과 STORE-003/002 순서로 이어갑니다. 복합 FID·로캘·확장 타입/뷰·다중 DB 복구는 분리된 후속 항목입니다.

근거: resources/verification/store-contract-20261031/RESULT.ko.md 및 ASSESSMENT.ko.md. 격리 Server·GeoServer·PostGIS만 실행·종료했고 기존 변경·원본·운영 데이터·유효한 근거를 보존했습니다. 패키지·설치 시험·운영 배포·버전/태그 변경·커밋/푸시는 수행하지 않았습니다.

## 연결 삭제 — 2026-10-31

**SCOPED_CONNECTION_DELETE_DEV_VERIFIED**. 서버 트리의 삭제 메뉴·Delete 키와 연결 요약의 삭제 단추를 기존 연결 관리 API에 연결했습니다. 확인 창에서 최신 연결 이름·주소·revision을 서버에서 조회하고, 기본 연결과 비관리자의 쓰기는 차단합니다. 중복 클릭과 처리 중 닫기를 막고 실패를 확인 창에 표시합니다. URL 확인 창 취소 후 같은 연결을 다시 열 수 있습니다.

실제 삭제204가 완료된 뒤 공통 브라우저 응답 처리기가 빈 스트림으로 Response를 재생성하며 오류를 내던 결함을 수정했습니다. 204·205·304의 본문 없음과 실행 대상 재검증을 함께 보존합니다. 다른 창의 수정은409로 거부하며, 삭제된 연결을 다른 서버로 대체하지 않고 원래 카탈로그 초안 바이트를 보존했습니다. 연결 대상 서버의 데이터 삭제 요청은0건입니다.

Admin 단위380·린트·타입/운영 모드 빌드, 현재 Native/Admin HTTP63·응답 주입 브라우저3, 실제 두 브라우저 삭제10건과 밝게/어둡게 화면을 확인했습니다. Admin build `t9fRDDEw8gaO6KL46ASzc`. Rust 소스·의존성·Native `3e19eb3df34ef521b32f0ca5bfa0e99edc991da6db9cb27cc325b0b8d90dbc1a`는 해시가 같아 기존 검증·실행 파일을 재사용했으며 재컴파일하지 않았습니다. 이전 정본은 그대로 보존하고 변경된 Admin 후보와 재사용 경계를 분리했습니다.

근거: resources/verification/connection-delete-qualified-20261031/RESULT.ko.md. 기존 변경·운영 데이터·샘플·초안·복구 키·캐시를 보존했습니다. 패키지·설치 시험·운영 배포·버전/태그·커밋/푸시는 수행하지 않았습니다. 전체 제품·공식 QA 완료는 아닙니다.

## 기본·레거시·XML OWS 예외 — 2026-10-31

**SCOPED_OWS_EXCEPTION_PROFILES_DEV_VERIFIED · A-OWS-EXCEPTION-PROFILES**. 소스 기준 `c56fe57` 이후 미커밋 변경이며 버전0.2.31을 보존했습니다. 기준 GeoServer3.1.0-SNAPSHOT/43aad8a, WAR 내장fbf8bbc9의 기존 코어 동등성 경계를 유지합니다. Native SHA256 `3e19eb3df34ef521b32f0ca5bfa0e99edc991da6db9cb27cc325b0b8d90dbc1a`, 재사용 Admin build `m-OAMxlN6W1uFRWyhZRiY`입니다.

XML service·version·operation과 URL/KVP의 선택을 예외 envelope 선택과 분리했습니다. 기본·legacy WMS/WFS/WCS·WMTS 오류의 MIME/HTTP/XML 보고 버전과 선택적 code, XML/query 충돌·불완전 reader, VERSION 생략과 AcceptVersions·비활성 버전 조합을 수정했습니다. Schema 조회도 canonical namespace 권한 검사를 공유하며, 외부 워크스페이스 이름의 존재 여부와 그룹 구성원을 오류로 노출하지 않습니다. HTTP200 XML 예외를 내부 피처 분류에서 성공 JSON으로 해석하던 결함을 수정했습니다.

동일 요청627쌍 중 선택 필드 일치597·차이30입니다. 차이는 보존한 WMTS /ows 확장16, 엄격한 namespace URI 검사4, 유효 WCS 형식 지원6, 정상 JSON charset4로 분류합니다. 이는 XML 전문·XSD·지도·정상 데이터 전체 합격 수가 아닙니다. XML/권한/상태 보존9, legacy 기본·설정6, 실제 최소권한 DB 쓰기198건씩·FID/DB18·HTTP18·소유권33, 기존 OWS168·설정117·워크스페이스282와 Admin 기록66건(HTTP63·브라우저 응답 주입3건)을 현재 후보로 검증했습니다.

Debug506건(미실행8), 변경 관련 Release·Clippy·개발 Release build를 확인했습니다. Admin 실행 입력·산출물 해시가 같은 기존 build와 단위/린트 근거를 재사용했습니다. 상세 수와 입력 경계는 resources/verification/ows-exception-profiles-qualified-20261031/gates-final.json 및 reuse-boundary.json을 확인합니다. 중간 후보와 실패 원문은 보존하며 현재 합격으로 합산하지 않습니다. 실제 XML 루트와 미사용 namespace 선언의 구분3건도 동일 후보에 포함했습니다.

다음 실행 단위는 생성된 전체 백로그의 A단계 ASSESS-STORE-001입니다. 정상 데이터·MIME·스키마 및 legacy WFS payload 동등성은 B단계 후속 격차로 기록했습니다. 다중 DB 복구·확장/community·공식 QA·제품 전체 완료는 남아 있습니다. 원본·기존 변경·운영 데이터·복구 키·샘플242·캐시·과거 정본을 보존했습니다. 패키지·설치 시험·운영 배포·버전/태그 변경·커밋/푸시는 수행하지 않았습니다.

## 혼합·다중 저장소 WFS 쓰기 — 2026-10-31

**SCOPED_WFS_ROUTED_WRITE_DEV_VERIFIED · A-WFS-ROUTED-WRITE-PROFILES**. 초기 `266e536` 및 동시 사용자 출시 커밋 `75dd52a`의 변경·0.2.31을 보존한 미커밋 후보입니다. 고정 GeoServer **3.1.0-SNAPSHOT/43aad8a** 코어와 비교했습니다. WAR의 fbf8bbc9 리비전 및297 JAR·호스트15·클래스 동등성 경계는 유지하며 extension/community로 확대하지 않습니다. Native SHA256 `109bfd57654452a524d1c4012aad42087f17f721d86eb13e2f345591c9fc02fc`, Admin build `m-OAMxlN6W1uFRWyhZRiY`입니다.

읽기 전용 샘플이 있어도 실제 쓰기 대상을 선택하며 같은 백엔드 두 저장소를 원자적으로 커밋·롤백합니다. 서로 다른 DB의 한 요청 변경은 첫 쓰기 전에 차단합니다. 여러 미매핑 PostGIS 원본을 POSTGIS_URL 하나로 합치던 위험을 제거하고 명시적 secretReference를 적용했습니다. 토큰만 해제할 때 쓰기 DB를 열지 않으며 계정 소유권을 유지합니다. 기존 복구 키가 DB별로 분할되지 않도록 복구 API는 유일한 쓰기 백엔드에서만 허용합니다. 최초 복구 응답에만 커밋 뒤 버전 속성이 붙던 결함을 수정하고 기존 저장 결과·원래 키를 보존했습니다.

최소 권한 두 DB·같은 백엔드 두 저장소·SELECT 전용 저장소에서 Native/기준 **각198조건 PASS**입니다. 선택 응답은117일치/81차이이며72건은 인증·권한 봉투,3건은 독립 DB 요청 사전 거부,6건은 기존 WFS2 오류 상태·코드 차이입니다. 성공 수를 완전한 XML 호환성으로 계산하지 않습니다. 응답 FID/실제DB18쌍과 같은FID HTTP조회18건, 잠금 소유권33건, 복구·응답 유실·재시작·기존 키/계정 격리18건을 확인했습니다. 전체 복원 세트/DB중단 인수나 사용자 정의 쓰기 역할 전체는 아닙니다.

현재 회귀: 워크스페이스282·공통OWS168·설정117·WFS2업무96·모드126/수명6·동일 Server/Admin HTTP63/응답주입 브라우저3 PASS. WFS2 선택 응답은68일치/28기존 차이입니다. Debug 고유459·제외11, 관련 Release144, 적용 Clippy·Format·Release 개발 빌드 및 Admin0.2.31 빌드·검사378·린트가 통과했습니다. 소켓 제한 실패1건만 외부 권한으로 재개했습니다. 추가 출시 typecheck 오류는 테스트 fixture의 ArrayBuffer 타입만 수정하고 현재 typecheck·관련9검사·린트를 통과했습니다. 테스트 파일만 바뀌어 기존 Admin 런타임 빌드는 재사용합니다. 단계 전체 완료 게이트가 아닙니다.

다음 로드맵은 **A-OWS-EXCEPTION-PROFILES**입니다. **D-MULTI-BACKEND-EDIT-RECOVERY**에 다중 DB 복구 키 대상 바인딩·세대/유지보수·복원 조정·Admin 차단 안내를, **B-WFS-LEGACY-PAYLOAD-PARITY**에 전체 GML/형식 동등성을 남겼습니다. WFS-004·A단계·전체 제품 및 사용자 설치 인수는 미완료입니다.

과거 정본405파일·샘플242·기존 변경·운영 데이터·원본·초안·복구 키·캐시를 보존했습니다. 소유 격리 PostGIS만 종료하고 최종5엔드포인트의 부재를 확인했으며 DB 자료는 유지했습니다. 운영103 변경·패키지·설치 시험·배포·버전/태그 변경·커푸는 하지 않았습니다. 정본: `resources/verification/wfs-routed-write-qualified-20261031/RESULT.ko.md`. 아래 기록은 당시 후보의 역사입니다.

## WFS 1.0·1.1 쓰기·잠금 — 2026-10-31

**SCOPED_WFS_LEGACY_WRITE_DEV_VERIFIED · A-WFS-LEGACY-WRITE-PROFILES**. main `6dea4c2` 위 기존 변경을 보존한 미커밋 후보입니다. 고정 GeoServer **3.1.0-SNAPSHOT/43aad8a81dec0d5376ad58f7929b3cac60a7dbbb** 코어와 비교했으며 WAR의 fbf8bbc9 리비전·JAR297·호스트15 입력을 재확인했습니다. Native SHA256 `6501a32a923ccf032f94180a748b565bdfcfda03d600cf1c03fb6894febccf77`, Admin build `AUCS_TvrxYrHDIE168ahR`입니다. extension/community 동등성으로 확대하지 않습니다.

지원하는 단일 원자적 쓰기 백엔드에서 1.0·1.1 Insert·Update·Delete, XML/KVP LockFeature·GetFeatureWithLock, 직접 LockId, 분 단위 expiry, 기본 GML2/GML3.1 응답과 서비스 수준별 광고를 구현했습니다. 1.0 실행 실패는 롤백 후 FAILED, 1.1은 OWS 예외를 반환합니다. 1.1의 엄격한 EPSG URN 입력과 GML 출력 축 순서를 수정했습니다. 기존 WFS2 복구 저장 API는 1.x를 실행 전400으로 거부해 기존 복구 키와 결과 형식을 보존합니다.

최소 권한 PostGIS 역할에서 Native/기준 각각 업무108·추가24·FID/재투영10조건이 통과했습니다. Capabilities의 전역/피처 작업·GET/POST 바인딩·MIME12조건은 일치합니다. 기본 일반/잠금 GML8, 복구 API 버전 경계3, 기존 WFS2 업무96, 재시작/동시 설정60을 확인했습니다. legacy 선택 응답60일치/48차이, WFS2는68일치/28차이입니다. legacy48건은 기존 Native401/403 인증·권한 경계와 기준의 HTTP200 예외 차이이며, 기준의 타 쓰기 사용자 토큰 해제 허용도 따라 하지 않았습니다. 전체 XML/메시지/스키마가 같은 것으로 계산하지 않습니다.

회귀는 워크스페이스282·공통OWS168·설정버전117·모드126+생명주기6·동일 Native/Admin HTTP63+응답 주입 브라우저3이 통과했습니다. Debug WFS117·Server294(ignored8), 관련 Release125·적용 Clippy·변경 파일 Format·Release 개발 빌드·Admin 새 생산 설정 빌드·도움말6이 통과했습니다. 소켓 제한으로 실패한 Debug3건만 외부 권한에서 재개했고 나머지 통과 구간을 재사용했습니다. Admin 기존378검사/린트는 코드·설정·의존성 동일 해시 범위로 재사용했습니다. 과거 UI26은 현재 후보의 실제 UI 인수라고 주장하지 않습니다.

다음은 **A-WFS-ROUTED-WRITE-PROFILES**, 이후 **A-OWS-EXCEPTION-PROFILES**입니다. legacy의 전체 GML 스키마·예약 속성 이름·추가 형식/ID 생성 모드는 **B-WFS-LEGACY-PAYLOAD-PARITY**로 남깁니다. 혼합/다중 백엔드 원자성, 완전한 오류·페이로드 동등성 및 외부 인수는 미완료입니다. WFS-004·A단계·전체 제품 완료가 아닙니다.

과거 정본 409파일·샘플242·원본 구성·기존 변경·운영 데이터·초안/복구 키/캐시를 보존했습니다. 소유한 격리 서비스만 종료했고 DB/자료는 유지했습니다. 패키지·설치 시험·운영 배포·버전/태그·커푸는 수행하지 않았습니다. 정본: `resources/verification/wfs-legacy-write-qualified-20261031/RESULT.ko.md`. 아래 이전 섹션은 각 당시 후보의 역사적 기록입니다.

## 전역 WFS 서비스 수준 — 2026-10-31

**SCOPED_WFS2_GLOBAL_LEVELS_DEV_VERIFIED · A-WFS-GLOBAL-SERVICE-LEVELS**. 고정 GeoServer **3.1.0-SNAPSHOT/43aad8a81dec0d5376ad58f7929b3cac60a7dbbb**와 동일 코어 런타임을 사용했습니다. 원본 WAR의 fbf8bbc9 리비전과 JAR297·호스트 입력을 재해시했으며 extension/community 동등성으로 승격하지 않습니다. main `6dea4c2` 위 기존 변경을 포함한 미커밋 후보입니다. Native SHA256 `3bb3bbf9d0c28be868e1bc635d1c88d03fc1ff5067a1873fdff9a9b247ba217b`, Admin build `F7Z6kVSEUNWxyz9FAFZ4K`를 동결했습니다.

기존에는 전역 WFS가 BASIC을 반환/수락하면서 지원 백엔드에서 실제 WFS2 추가를 실행했고 TRANSACTIONAL·COMPLETE 설정을 거부했습니다. 이를 새 격리 PostGIS에서 재현하고, 원본 wfs.xml 가져오기·REST JSON/XML·영속 상태·Capabilities·실제 DML이 같은 수준을 사용하도록 수정했습니다. 잘못된 수준은 저장 전에 거부하고 부분 갱신·재시작 시 수준을 보존합니다. BASIC 가드는 복구 저장 가로채기 이전에도 적용됩니다. 워크스페이스 재정의가 없으면 전역 정책, 있으면 기존 로컬 계약을 사용합니다.

기준3.x의 전역 정책은 낮은 수준에서도 명시적 LockFeature와 GetFeatureWithLock XML 호출을 처리하므로, 잠금 광고와 실제 호출을 분리했습니다. 백엔드 잠금 지원·인증·쓰기 권한·토큰 소유권은 유지합니다. Capabilities에 잠금이 보이지 않는 것만으로 접근 차단을 판단하지 않습니다. 미지원 백엔드나 여러 독립 백엔드의 원자적 쓰기를 새로 허용하지 않습니다. 기존 저장 BASIC이 실제 편집을 차단하므로 쓰기를 의도한 관리자는 권한·백엔드를 확인하고 수준을 명시적으로 변경해야 합니다.

**최소 권한 PostGIS에서 두 제품 각각 업무96조건 통과**: 세 수준 설정/조회, 세 버전 Capabilities, WFS2 추가·수정·삭제, 관리자·조회 전용·익명, 실제 두 잠금 방식·토큰 없는 쓰기 거부·반환, 권한 없는 설정 변경의 DB 보존을 확인했습니다. 별도 수준별 재시작/잘못된 입력/설정 권한/가상 경로 대체와 동시60요청을 통과했습니다. 공개 응답의 선택 필드 비교는 **64일치·32차이**입니다. 24건은 Native 인증 우선401/403과 기준의 WFS 권한 예외 형식, 4건은 잠금 오류 locator, 4건은 기존 WFS1.0/1.1 쓰기·잠금 비지원 광고입니다. 96건 통과를 전체 응답 동등성으로 표시하지 않습니다.

새 후보에서 기존 워크스페이스282/282·공통168/168·전역 버전117/117·모드126/수명주기6을 재검증했습니다. 같은 Native·Admin 쌍의 HTTP63·응답 주입 브라우저3도 통과했습니다. 기존 UI26은 당시 후보의 역사적 근거이며 새 후보에서 전체 화면26을 재실행했다고 주장하지 않습니다. Native 단독 쓰기 카탈로그가 업무 검증 대상이고, 읽기 전용 샘플 혼합 카탈로그에서는 공통 백엔드 원자성 제한이 남아 있습니다.

영향받는 Debug는 Server276 lib(기존 기대값 실패1만 수정/재개)+17 bin=293/제외8, Catalog28 lib+sample1=29/제외3입니다. 구성 요소 전체 Clippy, 최적화 Native 빌드, 관련 Release11을 통과했습니다. 마지막 소스 수정은 기존 테스트 기대값3개뿐이며 Release 런타임 생산 코드는 변경하지 않았습니다. 최종 Release 테스트는 수정된 현재 소스로 실행했습니다. Admin은 TS 코드/경로 목록 불변과 sourceSha 메타데이터만 변경된 경계를 확인해 기존378/lint를 재사용하고 도움말6과 최종 production build/TypeScript를 확인했습니다. 전체 Rust Release/설치/공식 인수 완료가 아닙니다. 기존 vendor/cache 경고, 전체 fmt의 catalog_visibility.rs·strict i18n188/185·standalone 추적 경고는 보존합니다.

다음은 **A-WFS-LEGACY-WRITE-PROFILES**, **A-WFS-ROUTED-WRITE-PROFILES**, 이후 **A-OWS-EXCEPTION-PROFILES**입니다. 미구현1.x 작업을 광고하거나 혼합 백엔드 원자성 검사를 해제하는 방식으로 차이를 숨기지 않았습니다. 권한·locator28건의 응답 차이와 기준 KVP 변환 오류, 0 피처 한도의 원본 스트림 실패를 별도 제한으로 남겼습니다. 지원 WFS2 전역 수준의 범위 검증이며 WFS-004·A단계·전체 제품 완료가 아닙니다.

기존 변경·샘플242·과거 정본·원본 GeoServer·운영 데이터·초안/복구 키/캐시를 보존했습니다. 이번 작업이 시작한 모든 격리 서비스를 종료하고 자료는 유지했습니다. 패키지·설치 시험·운영 배포·버전/태그·커푸는 수행하지 않았습니다. 정본: `resources/verification/wfs-global-levels-qualified-20261031/RESULT.ko.md`. 아래는 역사적 후보 기록입니다.


## 워크스페이스 서비스 설정 — 2026-10-31

**SCOPED_WORKSPACE_SERVICES_DEV_VERIFIED · A-OWS-WORKSPACE-SERVICES**. 고정 GeoServer **3.1.0-SNAPSHOT/43aad8a81dec0d5376ad58f7929b3cac60a7dbbb** 기준입니다. WAR의 fbf8bbc9 리비전은 보존하고 코어 소스/JAR297/호스트 동등성만 재사용합니다. 현재 main `6dea4c2` 위 기존 변경을 포함한 미커밋 후보입니다. 최종 Native SHA256 `fcd924bdea12b9003620127f14dab405b49f068eb2fc3a3c92f4dceccfa1b019`, Admin build `A-fnb3o5y1O-xV_ei7m4z`를 동결했습니다.

전역과 독립된 WMS·WFS·WCS 워크스페이스 enabled·disabledVersions·제목/설명 및 WFS 한도·수준을 원본 XML/REST JSON·XML/원자적 runtime 저장으로 연결했습니다. 로컬 REST 설정 부재는404, OWS 실행은 기존 전역 실행으로 위임합니다. 빈 비활성 목록은 별도 재정의이며 DELETE가 전역 대체를 복구합니다. 잘못된 대상에 대한 설정 쓰기는 전역 쓰기로 바뀌지 않습니다. 기존 schema1의 필드 누락은 빈 재정의로 읽고, 백업·복원·재시작은 catalog.workspace_services를 함께 보호합니다.

신규 부분 생성에 전역 차단 값을 복사하던 결함을 수정했습니다. 실제 GeoServer 역직렬화/파일 재로딩은 enabled=false·빈 비활성 목록·WFS 미지정 수준/한도0이며 생성자 선언값을 그대로 쓰지 않습니다. 설명의 abstrct 입력 별칭, NULL 수준 출력, 기존 정상 COMPLETE 가져오기와 WCS 선택적 설명 검증도 수정했습니다. 요청별 불변 설정과 신뢰한 경로 스코프를 사용하며 질의 WORKSPACE로 대상을 바꾸지 못합니다. 로컬 수준 제한은 피처 저장 가로채기 이전에도 검사하고, 재정의가 없으면 합성된 수준으로 기존 전역 기능을 제한하지 않습니다. Capabilities 작업 주소도 공개 접두 경로와 워크스페이스를 유지합니다.

**282조건 통과**: 기본237(REST57·OWS180), 신규 생성 기본값42, 광고된 주소 추적3. 별도로 원본 XML 누락 필드 재로딩/Native 가져오기3을 확인했습니다. 기존 전역117/117·공통168/168·모드126/수명주기6을 보존했습니다. 최종 동일 Native·Admin 쌍에서 브라우저26/오류0, HTTP63/응답 주입3, 병렬40·권한 거부·잘못된 XML·재시작·삭제 후 대체도 통과했습니다. 브라우저는 실제 두 제품의 연결을 사용했으며 새 UI 흐름은 WMS 도움말 저장/조회/삭제/404 조회입니다. WFS/WCS는 실제 HTTP와 유형별 샘플 테스트로 검증했습니다. 전체 XML/JSON·오류 원문·지도 RGB·전체 가상 서비스 데이터 동등성 판정은 아닙니다.

최종 Server 전체 Debug291/제외8, Catalog28/제외3·REST28·WCS10을 통과했고 변경 없는 OGC15·WMS70을 유효한 범위에서 재사용했습니다. 전체 workspace Clippy 후 변경 구성 요소 재검사, 최종 Release 빌드·관련 Release32, Admin378 고유 테스트/lint/최종 production build를 확인했습니다. 중간 후보/오류/산출물은 보존하고 신규 기본값·WCS12차이·전역 위임·주소 수정으로 무효화된 게이트만 재개했습니다. 전체 fmt의 기존 catalog_visibility.rs 실패·strict i18n188/185·standalone 추적 경고는 남습니다.

**다음은 A-WFS-GLOBAL-SERVICE-LEVELS**입니다. 전역 WFS가 BASIC을 보고/수락하지만 실행은 별도 쓰기·잠금 플래그를 사용하는 소스 격차를 발견했습니다. 쓰기 가능한 격리 백엔드에서 실제 정책을 측정해야 하며 현재 데이터 우회 재현으로 주장하지 않습니다. 이후 A-OWS-EXCEPTION-PROFILES의 기본/구버전/XML/가상 오류·별칭을 진행합니다. WMTS/GWC 워크스페이스 정책과 전체 가상 데이터 동등성도 미완료입니다. OWS-001·A단계·A~F·전체 제품 완료가 아닙니다.

과거 정본600개·샘플242·기존 변경/운영 데이터·초안/복구 키/캐시를 보존했습니다. 패키지·설치·운영 배포·버전/태그·커푸는 수행하지 않았습니다. 정본: `resources/verification/ows-workspace-services-qualified-20261031/RESULT.ko.md`. 사용 안내: `resources/guides/ows-workspace-services-20261031/README.ko.md`. 아래는 역사적 후보 기록입니다.

## 전역 서비스 비활성 버전 계약 — 2026-10-31

**A-OWS-CONFIGURED-VERSIONS · 전역 범위 개발 검증 완료**. 기준은 GeoServer **3.1.0-SNAPSHOT/43aad8a81dec0d5376ad58f7929b3cac60a7dbbb**이며, 원본 WAR의 fbf8bbc9 리비전은 그대로 보존하고 코어 소스·JAR297·호스트 입력의 동등성만 적용합니다. 현재 소스는 main `6dea4c2` 위 기존 변경을 포함한 미커밋 후보입니다. Native SHA256 `2e7b02614e0a70dbe7ceacea750848eca2a7c4b2fd43b16da7e6df7c68d1d999`, Admin build `l7UzGMvvnU9FlmMIjM9IE`에 실행 근거를 연결했습니다.

WMS·WFS·WCS의 전역 `disabledVersions`를 원본 XML에서 가져오고 REST JSON/XML로 읽기·부분 갱신·초기화하며 재시작 후 유지합니다. 기존 schema1의 필드 누락은 빈 목록으로 읽습니다. 잘못된 제어 XML·JSON은 거부하고, 제목 누락으로 서비스 차단 설정이 사라지지 않게 했습니다. KVP 협상과 XML 명시 버전 오류를 측정된 GeoServer 계약에 맞췄습니다. 확장자 없는 설정 PUT의 XML Content-Type 처리 결함도 수정했습니다. Admin 서비스·대시보드는 실제 협상 버전과 HTTP200 오류 문서를 구분합니다.

새 비교 **117/117**(KVP72·XML16·REST 상태/목록29), 기존 **168/168**, 공개 모드126·수명주기6, HTTP63·응답 주입 브라우저3, **실제 Native·GeoServer 두 연결 브라우저18**, 원본 설정 가져오기5 및 권한·비정상 입력·재시작 확인을 통과했습니다. 비교 범위는 HTTP/Content-Type/XML 루트·버전/예외 code·locator와 설정 목록이며 전체 문서·메시지 원문·지도 RGB 동등성 판정은 아닙니다. 잘못된 참조 XML 객체 모양으로 얻은 최초101건은 진단 기록으로만 보존하고 올바른 객체 모양으로 다시 측정했습니다.

Debug·Clippy·Release 빌드·관련 Release12 및 Admin377개 고유 테스트·lint·최종 production build를 변경 범위와 입력 유효성에 따라 검증·재사용했습니다. 상세 실행·재사용 경계는 정본 `gates-final.json`에 기록합니다. 전체 rustfmt의 기존 catalog_visibility.rs 실패는 남고 변경7파일은 통과했습니다. strict i18n188/185·standalone 추적 경고도 남습니다.

**다음: A-OWS-WORKSPACE-SERVICES** — 원본의 워크스페이스별 서비스·버전 정책과 전역 대체 동작을 실제 측정하고 구현해야 합니다. 현재는 전역만 지원하며 WMTS/GWC의 비활성 버전 설정은 지원으로 간주하지 않습니다. 관측된 WFS/WCS XML의 VERSION 생략 동작은 버전 비활성 목록을 따르지 않을 수 있으므로 접근 차단에는 서비스 enabled·인증·레이어 권한을 사용해야 합니다. 이후 A-OWS-EXCEPTION-PROFILES의 미측정 기본/구버전/XML 예외를 진행합니다. OWS-001·A단계·A~F·제품 전체 완료가 아닙니다.

기존 변경·샘플242·원본 구성/WAR·과거 정본471개·운영 데이터·초안·복구 키를 보존했습니다. 패키지·설치 시험·운영 배포·버전/태그 변경·커푸는 수행하지 않았습니다. 정본: `resources/verification/ows-configured-versions-qualified-20261031/RESULT.ko.md`. 아래는 당시 후보의 역사적 기록입니다.

## GeoServer3 공통 예외 계약 — 2026-10-30

**SCOPED_REFERENCE3_EXCEPTION_CONTRACT_DEV_VERIFIED · A-OWS-EXCEPTION-CONTRACT · 3.1.0-SNAPSHOT/43aad8a · Native d1276c0eb6de**. 서비스 선택 전 SERVICE·REQUEST·VERSION·WMTVER 중복은 HTTP200/OWS1.0/소문자 locator로 반환합니다. WFS2의 ACCEPTVERSIONS·UPDATESEQUENCE 중복은 서비스 읽기 단계의 HTTP400/OWS1.1 보고서2.0/대문자 locator로 구분합니다. WMS1.3·WFS2·WCS2·WMTS의 REQUEST 누락과 알 수 없는 작업에 대한 상태·Content-Type·네임스페이스·보고서 버전·locator를 실제3.x 계약에 맞췄습니다. WCS2 알 수 없는 작업은501이며 실행 권한 확인 뒤 진단합니다.

기존3.x136조건의125성공을 보존하고11차이를 해소했습니다. 동일한 검증된 런타임 입력·JAR297·컨테이너·호스트 클래스 해시를 확인해 기존 응답을 재사용했고, 추가 GET/폼 POST32조건을 새 격리 GeoServer에서 측정했습니다. 최종 단일 Native에서 **168/168일치**, 공개 모드126/수명주기6, Admin HTTP63·응답 주입 브라우저3·일반 브라우저11 및 익명 실행 차단을 확인했습니다. 비교는 HTTP/Content-Type/XML 루트·버전/예외 code·locator이며 메시지 원문·전체 XML·RGB 동등성 합격이 아닙니다. 일반 브라우저는 두 Native 연결을 사용했고 GeoServer 비교는 별도 HTTP입니다.

전체 Server Debug283/제외8·전체 workspace Clippy와 마지막 Server Clippy·Release 빌드·관련 Release7을 검증했습니다. 변경 없는 다른 Rust 구성 요소와 Admin375/마지막16/lint/build/순수HTTP11은 입력·산출물 해시로 재사용했습니다. 중간 테스트의 이전 기대값·잘못된 WMTS 테스트 경로·실행 중 테스트 EXE 링크 잠금 실패를 보존하고 수정/종료 후 해당 게이트부터 재개했습니다. 전체 rustfmt의 기존 catalog_visibility.rs 실패는 남아 있으며 변경3파일 검사만 통과했습니다. strict i18n188/185·standalone 추적 경고도 미해결입니다.

다음은 **A-OWS-CONFIGURED-VERSIONS**입니다. 구성·기본/구버전 조합·XML 협상 및 나머지 예외 프로필을 실제3.x 기준으로 검토해야 합니다. OWS-001·A단계·A~F·제품 전체는 미완료입니다. 기존 변경·샘플242·원본 WAR·과거 근거·운영 데이터·초안·복구 키를 보존했습니다. 패키지·설치 시험·운영 배포·버전/태그·커푸는 수행하지 않았습니다.

정본: `resources/verification/ows-exceptions-qualified-20261030`. 아래 내용은 당시 후보의 역사적 기록입니다.

## GeoServer 3.x 코어 재검증・버전 협상 — 2026-10-30

**REFERENCE3_CORE_REQUALIFIED_VERSION_PROFILE_DEV_VERIFIED · 기준3.1.0-SNAPSHOT/43aad8a · Native 2a4c494fdcc6**. 원본 WAR의 내장 커밋fbf8bbc9는 보존했습니다. 현재43aad8a와의 전체 변경8개 및 루트 의존성 변경을 대조하고, 변경된 모듈·의존성이 WAR에 없으며 코어 입력이 같음을 확인한 범위에서만 재사용합니다. extension/community 및 전체 제품 동등성은 판정하지 않습니다.

실제3.x 응답으로 HTTP KVP GetCapabilities의 VERSION·ACCEPTVERSIONS·WMTVER 선택, WFS 두 단계 협상, WMTS 게이트웨이 동작, WCS2 갱신 순서(같으면 빈 Capabilities, 미래·잘못된 값은 오류)를 구현했습니다. XML·데이터 요청의 기존 읽기 경로와 명시적으로 활성화한 Native WFS2.0.2 확장은 보존했습니다.

기존118조건은65일치/53차이에서107일치/11차이로 개선했고, 새 판별18조건을 포함한136조건은125일치/11차이입니다. 비교는 HTTP·Content-Type·XML 루트/버전·예외 코드/locator 및 갱신 순서의 빈 결과 여부입니다. 전체 Capabilities 리소스·RGB·데이터 값·설정별 버전 목록·XML 협상·공식 적합성 합격이 아닙니다. 카탈로그 공개 모드126조건·수명주기6, 실제 Admin HTTP와 Chromium 검증은 동일한 최종 Native 후보에 결합했습니다.

현재 서버 Debug280건과 마지막 MIME 경계1건, 전체 Clippy·Release 빌드 및 관련 Release 테스트를 검증했습니다. 변경 없는 타 crate와 Admin375/마지막16/lint/build/순수HTTP11은 입력·산출물 해시 확인 후 유효 범위에서 재사용했습니다. 샌드박스 파일 교체/소켓 거부 실패와 실패한 중간 후보는 보존했습니다. 전체 rustfmt의 기존 catalog_visibility.rs 실패는 보존하며 변경 파일 검사만 통과했습니다.

다음은 **A-OWS-EXCEPTION-CONTRACT**의 실제3.x 예외11차이입니다. 구성별 서비스 버전·XML 협상은 별도 미검증 계약이며 기본 프로필 검증으로 완료 처리하지 않습니다. 기존2.27.1 수치는 역사적 비교로만 보존합니다. A~F 및 제품 전체는 미완료입니다. 패키지·설치 시험·운영 배포·버전/태그·커푸는 수행하지 않았습니다.

정본: `resources/verification/reference3-runtime-qualified-20261030`. 아래 내용은 당시 기준의 역사적 기록입니다.

## GeoServer 3.x reference correction — 2026-10-30

**REFERENCE_SOURCE_ALIGNED_RUNTIME_REVALIDATION_PENDING · active GeoServer3.1.0-SNAPSHOT / 43aad8a81dec0d5376ad58f7929b3cac60a7dbbb**. 사용자 정정과 원본 프로젝트 TARGET_VERSION, 현재 src/pom.xml 및 Git blob을 대조했습니다. TASTEGEO는 GeoServer3.x 기반입니다. 앞서2.27.1/c7e6e87을 제품의 현재 호환 기준으로 고정한 판단을 정정합니다. 현재 소스 기준은3.1.0-SNAPSHOT/43aad8a이며 원본 checkout은 변경하지 않았습니다.

기존2.27.1 비교의60조건40일치·버전9/예외11 차이와251/48/29 등의 과거 성공 수치는 당시 비교 기록으로 보존합니다. 이 숫자들을3.x 성공 또는 현재 결함 수로 사용하지 않습니다. Native 구현·단위/컴파일·Admin 동작 근거와 특정 GeoServer 버전의 동등성 근거를 분리합니다. 기존 구현은 되돌리지 않으며3.x 계약에 맞는지 다시 확인해야 합니다.

로드맵 생성기는 review의 참조 버전과 커밋까지 활성 기준과 대조하도록 수정했습니다. 로컬 개발 게이트가 유효하더라도 참조가 다르면 **reference_revalidation_required**이며 현재3.x 호환성 합격이 아닙니다. 같은 SNAPSHOT 버전명에 다른 커밋도 통과시키지 않습니다. 기존 CAT/SEC/OWS 검토는3.x 재검증 대상입니다.

기존 원본 경로의 WAR는3.1.0-SNAPSHOT이지만 내장 Git-Revision은fbf8bbc9e2c82271c1129fc77effbb09b1f20ae3입니다. 활성43aad8a와 달라 matching reference로 채택하지 않았습니다. 실제3.x 동등성 검증은 아직 실행하지 않았습니다. 다음 선행 작업은 **A-REFERENCE3-REVALIDATION**: 소스 커밋에 맞는 격리3.x 런타임을 결합하고 CAT/SEC/OWS의 실제 응답을 재확보한 뒤 버전 협상·예외 수정을 재개합니다.

이번 정정은 도구·문서·근거 메타데이터 변경입니다. 제품 Native/Admin 코드·실행 파일·샘플·운영 데이터·기존 검증 원본을 변경하지 않았고 Rust/Admin 재컴파일·패키지 생성·설치·운영 배포·버전/태그·커푸는0입니다. 사용자용 동작 변경이 없어 docs/releases/next.md에 내부 기준 정정 항목을 추가하지 않았습니다. 전체 A~F 및 제품 완료는 미완료입니다.

정본: `resources/verification/reference3-alignment-qualified-20261030/source-binding.json`, `RESULT.ko.md`, `checkpoint.json`. 아래는 당시 기준의 역사적 기록입니다.

## OWS common contract assessment and fixes — 2026-10-30

**SCOPED_DEV_VERIFIED_WITH_BASELINE_FORMAT_FAILURE · ASSESS-OWS-001 · baseline6dea4c2 / 0.2.30 / Rust1.99.1 / Node24.22.2**. OWS KVP·디스패치·버전 협상·예외·전송·권한 계약을 Java 원본, Native 경로, Admin 연계와 검증 방법으로 분해했습니다. 기준은 GeoServer2.27.1/c7e6e87입니다. 원본 checkout의 현재 HEAD43aad8a가 다른 점을 확인해 고정 커밋의 Dispatcher·KvpUtils·RequestUtils·WCS RequestUtils blob을 추출하고 실제2.27.1 런타임의 JAR 해시·응답에 결합했습니다. 기준 버전을 현재 HEAD로 바꾸지 않았습니다.

Java String.trim 범위로 SERVICE·REQUEST·VERSION 앞뒤 공백을 처리하고 비공통 레이어/필터 원문과 중복 거부를 보존했습니다. WMTS 게이트웨이 REQUEST 공백의 별도 동작은 실측대로 유지합니다. WCS2의 빈/공백/소문자 SERVICE가 성공하던 결함은 권한 승인 뒤 검증하고 OWS2.0 네임스페이스·보고서 버전·locator·HTTP400으로 거부합니다. 검증 과정에서 발견한 익명401보다400이 먼저 나오던 순서 결함도 수정해 익명401·정책 거부403·허가된 진단400을 분리했습니다.

새 격리 GeoServer의 동일60조건에서 상태·Content-Type·루트 네임스페이스/버전·예외 code/locator 일치는 **23→40**, 확인된 차이17개를 해소했고 이전 일치23개의 회귀는0입니다. 부가7검사(실제 HTTP6+상태 해시1)에서 읽기·폼 POST·쓰기 거부·익명 거부와 데이터 보존을 확인했습니다. 최종 Native에서 기존 공개 모드126+수명주기6, Native/Admin HTTP63+응답 주입 브라우저3, 두 연결 실제 브라우저11을 재검증했습니다. 순수 Admin HTTP11은 변경 없는 입력/production 산출물 해시를 확인해 재사용하므로 기존 HTTP74의 현재 범위는 fresh63+reuse11입니다. 서로 다른 Native 후보 결과를 합친 전체 합격이 아닙니다.

공통 변경 뒤 전체 Rust Debug1134/제외28·전체 Clippy·workspace Release 빌드가 통과했습니다. 마지막 권한 순서 수정은 Server 전체 Debug275/제외8·Server Clippy·Release 빌드·관련 Release2로 재검증했고, 변경 없는 공통 crate Release15는 재사용했습니다. 다른 crate는 Server crate에 의존하지 않습니다. 변경 파일 포맷은 통과했지만 전체 rustfmt는 시작 때와 바이트가 같은 catalog_visibility.rs의 기존 서식 차이로 실패했습니다. 이를 전체 포맷 합격으로 표시하지 않습니다. Admin375·마지막 helper16·lint/production은 컴파일 입력과 실제 산출물 해시 확인 후 재사용했으며 Admin 재컴파일은0입니다.

남은 실측 차이는 **버전 협상9·예외 응답11, 총20개**입니다. 다음 공통 실행 단위는 **A-OWS-VERSION-NEGOTIATION**, 다음은 A-OWS-EXCEPTION-CONTRACT입니다. 짧은 버전·VERSION/ACCEPTVERSIONS/WMTVER 우선순위·WMTS 협상과 서비스별 파싱/실행 단계의 오류 봉투를 원본대로 맞춰야 합니다. XML/query+body 우선순위, 모든 OGC 버전·중복 변형·잘못된 escape, Capabilities 전체 자원/작업 목록·RGB·값 조회·성능·공식 적합성은 이번60조건의 합격 범위가 아닙니다. OWS-001 전체·A단계·A~F·제품 전체는 미완료입니다.

기존 변경·샘플242·이전 정본·실행 파일/심볼·초안·복구 키를 보존했습니다. .env 부재를 기록하고 이번에는 명시적인 격리 런타임·샘플·localhost 입력만 사용했습니다. 운영 endpoint·운영 DB·103서버를 접촉하지 않았습니다. 기존 i18n188/185·standalone 추적 경고는 미해결입니다. 패키지·설치·배포·QA·버전/태그·커푸는 수행하지 않았습니다.

정본: `resources/verification/ows-common-qualified-20261030/RESULT.ko.md`, `contract-review.json`, `differences.json`, `checkpoint.json`. 아래는 당시 후보의 역사적 기록입니다.

## Admin response resource bounds — 2026-10-30

**SCOPED_DEV_VERIFIED · A-RESPONSE-RESOURCE-BOUNDS · baseline6dea4c2 / 0.2.30 / Node24.22.2**. 일반 성공 응답은 실제 압축 해제 바이트16MiB와 연결의 수신 시간 한도를 적용합니다. 지정된 인쇄·피처 다운로드·추출·타일 패키지 경로만512MiB까지 허용하며 임시 파일에 저장한 뒤 EOF와 연결 버전을 확인합니다. MIME/첨부 헤더로 한도를 높일 수 없습니다. 다운로드는 프로세스 공통4개 슬롯과 소비자 유휴30초 한도를 적용하고 취소·오류·정상 종료 때 파일과 슬롯을 반환합니다. 비밀 데이터를 쓰기 전에 열린 파일을 unlink하고 빈 디렉터리를 제거합니다. 원래409 충돌이 임시 저장의 I/O502로 바뀌던 결함도 수정했습니다.

전체 Admin375(일반371+server4)·전체 lint가 통과했고, 마지막 충돌 수정은 관련16건·변경 파일 lint로 재검증했습니다. 마지막 단일 production build에서 실제 HTTP74(이전 보안·입력57+응답17), 두 격리 Native 연결 브라우저11+응답 주입 브라우저3이 통과했습니다. 20MiB SHA·206 범위 헤더·압축 해제 한도·느린/잘린 응답·위조 다운로드 헤더·다른 경로 간 슬롯·취소·전송 중 연결 변경을 확인했습니다. Windows 자체 프로세스 강제 종료 후 이름 있는 데이터 파일0도 검증했습니다.

Native472 입력·실행 파일/PDB2 및 이전 정본을 해시로 확인해 해당 범위의 Native/GeoServer126 근거를 재사용합니다. Rust 재컴파일·새 GeoServer 실행은 없습니다. 샘플242·운영 데이터·기존 변경·초안·복구 키는 보존합니다. strict i18n 기존 누락188/185와 standalone 소스 추적의 기존 경고는 미해결로 남습니다. 이 경고는 앞선 두 후보에도 동일하게 존재합니다.

전송 후 연결 변경은 이미 전달된 접두부를 회수할 수 없어 스트림을 실패시킵니다. 큰 저장 응답의 거부는 이미 커밋된 쓰기를 롤백하지 않으며 자동 재시도하지 않습니다. 브라우저 Blob 다운로드의512MiB 한도는 전체 메모리 SLO가 아닙니다. Linux 파일 정리는 소스 검토 범위이며 이번 Windows 실행 증거와 구분합니다. CAT/SEC 전체·A단계·A~F·제품 전체는 미완료입니다. 다음 실행 순서는 생성된 백로그의 **ASSESS-OWS-001**입니다. 패키지·설치·배포·외부 QA·버전/태그·커푸는 수행하지 않았습니다.

정본: `resources/verification/response-resource-bounds-qualified-20261030/RESULT.ko.md`, `contract-review.json`, `checkpoint.json`. 아래는 당시 후보의 역사적 기록입니다.

## Admin request resource bounds — 2026-10-30

**SCOPED_DEV_VERIFIED · A-REQUEST-RESOURCE-BOUNDS · baseline 6dea4c2 / 0.2.30 / Node24.22.2**. 인증·역할·계정·연결 확인 뒤 실제 스트림 바이트 수와30초 읽기 시간을 제한합니다. 일반 관리/복원16MiB, 로그인·비밀번호8KiB, 인쇄16KiB, REST 샘플4KiB, 발행 요청8KiB이며 Native 복원 기본 한도1MiB는 유지합니다. 최대16MiB 허용은 로컬 연결 선택에서 검증했으며 Native 복원 용량 확대가 아닙니다. 감사용 clone/tee와 인증 전 본문 읽기를 제거하고 조각 수에 비례하는 배열/대기 콜백 누적 없이 단일 제한 버퍼와 전체 읽기1회 deadline으로 읽고 본문을 NextRequest로 재생합니다. 거부·초과·중단·지연 요청은 upstream 전달/데이터 변경 전에 끝나며, 감사에는 초과·불완전 JSON을 남기지 않습니다. 감사 생략 표시의 재처리 오류와 취소/reader 오류 도착 순서 경합도 수정했습니다. upstream 오류 진단은4KiB만 읽고 입력408과 gateway504/503을 구분합니다.

Admin 고유361(전체 일반356·추가 조각 입력1·기존 server2·신규 server2), 전체 lint와 후속 변경 파일 lint, production/TypeScript를 검증했습니다. 마지막 변경의 본문9·timeout1·감사12·도움말17 재검사는 고유 사례 수에 더하지 않습니다. 최종 단일 production build에서 실제 Native/Admin HTTP57(기존 보안36+입력 경계21) 및 실제 브라우저11이 통과했습니다. 관측 프록시는 요청 도착 즉시 계수하며 차단14조건의 upstream 시도0·Native 상태 해시 불변, 인증/권한401/403 선행·초과413·지연408·정상 최대 경계·multipart·접속 중단·비밀 접두부 미기록을 확인했습니다. 브라우저는 두 격리 Native 연결을 사용했고 이번에 새 GeoServer 프로세스를 실행하지 않았습니다.

Native 소스·샘플·툴체인472 입력과 기존 실행 파일/PDB2가 같음을 확인해 Native/GeoServer126 성공 근거를 해당 범위에서 재사용했습니다. Rust 재컴파일/재검사0, 이전 근거77 불변, 샘플242·운영 데이터·기존 변경·초안·복구 키를 보존했습니다. strict i18n 기존 누락188(대부분)·185(영어), placeholder0은 그대로 남습니다. 실패한 EPERM·TypeScript·검증기303/307 기대값·감사 표시·취소 순서 기록은 보존하고 실패 또는 변경으로 무효화된 단계만 재개했습니다.

현재 완료는 요청 입력 경계의 개발 검증입니다. 정상 upstream 응답을 목표 재검증 전에 arrayBuffer로 전부 모으는 별도 소스 격차를 **A-RESPONSE-RESOURCE-BOUNDS**에 등록했으며 이것이 다음 공통 실행 단위입니다. 성공 응답/대용량 스트리밍/전체 동시성·메모리 SLO나 CAT/SEC·A단계·A~F·제품 전체 완료를 주장하지 않습니다. 패키지·설치 시험·운영 배포·외부 QA·버전/태그·커푸는 수행하지 않았습니다.

정본: `resources/verification/request-resource-bounds-qualified-20261030/RESULT.ko.md`, `contract-review.json`, `checkpoint.json`. 아래는 당시 후보의 역사적 기록입니다.

## Catalog visibility modes and embedded Node — 2026-10-30

**SCOPED_DEV_VERIFIED · A-CATALOG-VISIBILITY-MODES · baseline 6dea4c2 / 0.2.30 / Rust1.99.1 / Node24.22.2**. 새 런타임은 HIDE를 저장하고, 모드 없는 기존 보안 상태·백업은 CHALLENGE로 읽습니다. HIDE·CHALLENGE·MIXED의 목록/메타데이터/실제 데이터 접근을 분리하며 모드는 영속 저장 성공 후에만 적용합니다. 전역 레이어 REST 조회, 연결·버전에 고정된 Admin 공개 모드 변경·저장 후 재조회와 관리자 전용 도움말 샘플을 추가했습니다. 탭의 도움말이 전역 선택 연결을 대신 사용하던 결함, 보안 관리 별칭·인코딩 경로의 권한 우회, HIDE DescribeFeatureType 예외 항목 및 HTTP200 XML 범례 오류 처리를 수정했습니다.

기준 GeoServer2.27.1/c7e6e87은 그대로 고정했습니다. 최종 Native 동일 조건126과 재시작·XML·기존 백업 등6, 실제 두 연결 브라우저11, 기존 공통 보안 계약36을 현재 후보로 검증했습니다. 비교 범위는 HTTP/인증 challenge/예외 코드·locator/목록 식별자/REST 주요 필드/피처 ID/PNG·TIFF 서명입니다. 전체 RGB·알파나 모든 OGC 버전의 동등성 판정은 아닙니다. Native Debug290의 범위 결과와 마지막 수정 관련4 재검사, 관련 Release 검사, Clippy·Release 빌드가 통과했습니다. Admin 고유350은 전체 검사에서349 통과와 부하 시간 초과 lease1의 단독 통과로 확인했으며, 전체 lint·production/TypeScript 및 로드맵16 검사가 통과했습니다. 별도 검사의 재시도를 고유 사례 수에 더하지 않았습니다.

Windows·macOS의 기존 Node24.22.2 pin을 보존하고 Linux tar.gz·AppImage 입력의 누락을 수정했습니다. 모든 Linux 페이로드에 동일 런타임·LICENSE·VERSION을 포함하고 tar 설치는 시스템 Node 대신 내장24.22.2를 확인해 사용합니다. shell 문법·pin·기존 실행 파일 버전/해시를 확인한 소스 검증이며 패키지·설치 결과를 생성하거나 합격 처리하지 않았습니다.

이전 근거74와 샘플·운영 데이터·복구 키·기존 변경은 보존했습니다. 디스크 부족으로 실패한 링크는 대체된 동일 컴파일 단위 캐시2만 독점 잠금 확인 후 정리하고 재개했습니다. 실행 파일·심볼·검증 근거는 보존했습니다. strict i18n 기존 누락(대부분188, 영어185)은 남아 있고 새 모드 문구는24개 번역에 추가했습니다. 공통 upstream 자격 증명을 사용하는 연결의 사용자별 투명 위임, 모든 카탈로그·보안 기능이나 A단계 전체 완료를 주장하지 않습니다. A~F 및 전체 제품 완료는 미완료입니다. 다음 실행 단위는 **A-REQUEST-RESOURCE-BOUNDS**, 이후 OWS 계약 검토입니다. 패키지·설치 시험·운영 배포·버전/태그 변경·커푸는 수행하지 않았습니다.

근거: `resources/verification/catalog-visibility-qualified-20261030/RESULT.ko.md`, `contract-review.json`, `checkpoint.json`. 아래는 당시 후보의 역사적 기록입니다.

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
