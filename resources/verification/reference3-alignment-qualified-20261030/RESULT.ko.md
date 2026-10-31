# GeoServer3.x 활성 기준 정정

## GeoServer 3.x reference correction — 2026-10-30

**REFERENCE_SOURCE_ALIGNED_RUNTIME_REVALIDATION_PENDING · active GeoServer3.1.0-SNAPSHOT / 43aad8a81dec0d5376ad58f7929b3cac60a7dbbb**. 사용자 정정과 원본 프로젝트 TARGET_VERSION, 현재 src/pom.xml 및 Git blob을 대조했습니다. TASTEGEO는 GeoServer3.x 기반입니다. 앞서2.27.1/c7e6e87을 제품의 현재 호환 기준으로 고정한 판단을 정정합니다. 현재 소스 기준은3.1.0-SNAPSHOT/43aad8a이며 원본 checkout은 변경하지 않았습니다.

기존2.27.1 비교의60조건40일치·버전9/예외11 차이와251/48/29 등의 과거 성공 수치는 당시 비교 기록으로 보존합니다. 이 숫자들을3.x 성공 또는 현재 결함 수로 사용하지 않습니다. Native 구현·단위/컴파일·Admin 동작 근거와 특정 GeoServer 버전의 동등성 근거를 분리합니다. 기존 구현은 되돌리지 않으며3.x 계약에 맞는지 다시 확인해야 합니다.

로드맵 생성기는 review의 참조 버전과 커밋까지 활성 기준과 대조하도록 수정했습니다. 로컬 개발 게이트가 유효하더라도 참조가 다르면 **reference_revalidation_required**이며 현재3.x 호환성 합격이 아닙니다. 같은 SNAPSHOT 버전명에 다른 커밋도 통과시키지 않습니다. 기존 CAT/SEC/OWS 검토는3.x 재검증 대상입니다.

기존 원본 경로의 WAR는3.1.0-SNAPSHOT이지만 내장 Git-Revision은fbf8bbc9e2c82271c1129fc77effbb09b1f20ae3입니다. 활성43aad8a와 달라 matching reference로 채택하지 않았습니다. 실제3.x 동등성 검증은 아직 실행하지 않았습니다. 다음 선행 작업은 **A-REFERENCE3-REVALIDATION**: 소스 커밋에 맞는 격리3.x 런타임을 결합하고 CAT/SEC/OWS의 실제 응답을 재확보한 뒤 버전 협상·예외 수정을 재개합니다.

이번 정정은 도구·문서·근거 메타데이터 변경입니다. 제품 Native/Admin 코드·실행 파일·샘플·운영 데이터·기존 검증 원본을 변경하지 않았고 Rust/Admin 재컴파일·패키지 생성·설치·운영 배포·버전/태그·커푸는0입니다. 사용자용 동작 변경이 없어 docs/releases/next.md에 내부 기준 정정 항목을 추가하지 않았습니다. 전체 A~F 및 제품 완료는 미완료입니다.

정본: `resources/verification/reference3-alignment-qualified-20261030/source-binding.json`, `RESULT.ko.md`, `checkpoint.json`. 아래는 당시 기준의 역사적 기록입니다.
