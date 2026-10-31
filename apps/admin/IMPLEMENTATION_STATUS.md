# TasteGeo Admin Implementation Status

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
