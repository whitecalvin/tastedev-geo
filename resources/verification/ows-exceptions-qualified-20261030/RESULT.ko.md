# GeoServer3 공통 예외 계약 수정

## GeoServer3 공통 예외 계약 — 2026-10-30

**SCOPED_REFERENCE3_EXCEPTION_CONTRACT_DEV_VERIFIED · A-OWS-EXCEPTION-CONTRACT · 3.1.0-SNAPSHOT/43aad8a · Native d1276c0eb6de**. 서비스 선택 전 SERVICE·REQUEST·VERSION·WMTVER 중복은 HTTP200/OWS1.0/소문자 locator로 반환합니다. WFS2의 ACCEPTVERSIONS·UPDATESEQUENCE 중복은 서비스 읽기 단계의 HTTP400/OWS1.1 보고서2.0/대문자 locator로 구분합니다. WMS1.3·WFS2·WCS2·WMTS의 REQUEST 누락과 알 수 없는 작업에 대한 상태·Content-Type·네임스페이스·보고서 버전·locator를 실제3.x 계약에 맞췄습니다. WCS2 알 수 없는 작업은501이며 실행 권한 확인 뒤 진단합니다.

기존3.x136조건의125성공을 보존하고11차이를 해소했습니다. 동일한 검증된 런타임 입력·JAR297·컨테이너·호스트 클래스 해시를 확인해 기존 응답을 재사용했고, 추가 GET/폼 POST32조건을 새 격리 GeoServer에서 측정했습니다. 최종 단일 Native에서 **168/168일치**, 공개 모드126/수명주기6, Admin HTTP63·응답 주입 브라우저3·일반 브라우저11 및 익명 실행 차단을 확인했습니다. 비교는 HTTP/Content-Type/XML 루트·버전/예외 code·locator이며 메시지 원문·전체 XML·RGB 동등성 합격이 아닙니다. 일반 브라우저는 두 Native 연결을 사용했고 GeoServer 비교는 별도 HTTP입니다.

전체 Server Debug283/제외8·전체 workspace Clippy와 마지막 Server Clippy·Release 빌드·관련 Release7을 검증했습니다. 변경 없는 다른 Rust 구성 요소와 Admin375/마지막16/lint/build/순수HTTP11은 입력·산출물 해시로 재사용했습니다. 중간 테스트의 이전 기대값·잘못된 WMTS 테스트 경로·실행 중 테스트 EXE 링크 잠금 실패를 보존하고 수정/종료 후 해당 게이트부터 재개했습니다. 전체 rustfmt의 기존 catalog_visibility.rs 실패는 남아 있으며 변경3파일 검사만 통과했습니다. strict i18n188/185·standalone 추적 경고도 미해결입니다.

다음은 **A-OWS-CONFIGURED-VERSIONS**입니다. 구성·기본/구버전 조합·XML 협상 및 나머지 예외 프로필을 실제3.x 기준으로 검토해야 합니다. OWS-001·A단계·A~F·제품 전체는 미완료입니다. 기존 변경·샘플242·원본 WAR·과거 근거·운영 데이터·초안·복구 키를 보존했습니다. 패키지·설치 시험·운영 배포·버전/태그·커푸는 수행하지 않았습니다.

정본: `resources/verification/ows-exceptions-qualified-20261030`. 아래 내용은 당시 후보의 역사적 기록입니다.
