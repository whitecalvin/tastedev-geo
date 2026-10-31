# GeoServer3 코어 재검증과 버전 협상

## GeoServer 3.x 코어 재검증・버전 협상 — 2026-10-30

**REFERENCE3_CORE_REQUALIFIED_VERSION_PROFILE_DEV_VERIFIED · 기준3.1.0-SNAPSHOT/43aad8a · Native 2a4c494fdcc6**. 원본 WAR의 내장 커밋fbf8bbc9는 보존했습니다. 현재43aad8a와의 전체 변경8개 및 루트 의존성 변경을 대조하고, 변경된 모듈·의존성이 WAR에 없으며 코어 입력이 같음을 확인한 범위에서만 재사용합니다. extension/community 및 전체 제품 동등성은 판정하지 않습니다.

실제3.x 응답으로 HTTP KVP GetCapabilities의 VERSION·ACCEPTVERSIONS·WMTVER 선택, WFS 두 단계 협상, WMTS 게이트웨이 동작, WCS2 갱신 순서(같으면 빈 Capabilities, 미래·잘못된 값은 오류)를 구현했습니다. XML·데이터 요청의 기존 읽기 경로와 명시적으로 활성화한 Native WFS2.0.2 확장은 보존했습니다.

기존118조건은65일치/53차이에서107일치/11차이로 개선했고, 새 판별18조건을 포함한136조건은125일치/11차이입니다. 비교는 HTTP·Content-Type·XML 루트/버전·예외 코드/locator 및 갱신 순서의 빈 결과 여부입니다. 전체 Capabilities 리소스·RGB·데이터 값·설정별 버전 목록·XML 협상·공식 적합성 합격이 아닙니다. 카탈로그 공개 모드126조건·수명주기6, 실제 Admin HTTP와 Chromium 검증은 동일한 최종 Native 후보에 결합했습니다.

현재 서버 Debug280건과 마지막 MIME 경계1건, 전체 Clippy·Release 빌드 및 관련 Release 테스트를 검증했습니다. 변경 없는 타 crate와 Admin375/마지막16/lint/build/순수HTTP11은 입력·산출물 해시 확인 후 유효 범위에서 재사용했습니다. 샌드박스 파일 교체/소켓 거부 실패와 실패한 중간 후보는 보존했습니다. 전체 rustfmt의 기존 catalog_visibility.rs 실패는 보존하며 변경 파일 검사만 통과했습니다.

다음은 **A-OWS-EXCEPTION-CONTRACT**의 실제3.x 예외11차이입니다. 구성별 서비스 버전·XML 협상은 별도 미검증 계약이며 기본 프로필 검증으로 완료 처리하지 않습니다. 기존2.27.1 수치는 역사적 비교로만 보존합니다. A~F 및 제품 전체는 미완료입니다. 패키지·설치 시험·운영 배포·버전/태그·커푸는 수행하지 않았습니다.

정본: `resources/verification/reference3-runtime-qualified-20261030`. 아래 내용은 당시 기준의 역사적 기록입니다.
