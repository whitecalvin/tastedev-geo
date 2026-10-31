# OWS 예외 프로필 검증 결과

## 기본·레거시·XML OWS 예외 — 2026-10-31

**SCOPED_OWS_EXCEPTION_PROFILES_DEV_VERIFIED · A-OWS-EXCEPTION-PROFILES**. 소스 기준 `c56fe57` 이후 미커밋 변경이며 버전0.2.31을 보존했습니다. 기준 GeoServer3.1.0-SNAPSHOT/43aad8a, WAR 내장fbf8bbc9의 기존 코어 동등성 경계를 유지합니다. Native SHA256 `3e19eb3df34ef521b32f0ca5bfa0e99edc991da6db9cb27cc325b0b8d90dbc1a`, 재사용 Admin build `m-OAMxlN6W1uFRWyhZRiY`입니다.

XML service·version·operation과 URL/KVP의 선택을 예외 envelope 선택과 분리했습니다. 기본·legacy WMS/WFS/WCS·WMTS 오류의 MIME/HTTP/XML 보고 버전과 선택적 code, XML/query 충돌·불완전 reader, VERSION 생략과 AcceptVersions·비활성 버전 조합을 수정했습니다. Schema 조회도 canonical namespace 권한 검사를 공유하며, 외부 워크스페이스 이름의 존재 여부와 그룹 구성원을 오류로 노출하지 않습니다. HTTP200 XML 예외를 내부 피처 분류에서 성공 JSON으로 해석하던 결함을 수정했습니다.

동일 요청627쌍 중 선택 필드 일치597·차이30입니다. 차이는 보존한 WMTS /ows 확장16, 엄격한 namespace URI 검사4, 유효 WCS 형식 지원6, 정상 JSON charset4로 분류합니다. 이는 XML 전문·XSD·지도·정상 데이터 전체 합격 수가 아닙니다. XML/권한/상태 보존9, legacy 기본·설정6, 실제 최소권한 DB 쓰기198건씩·FID/DB18·HTTP18·소유권33, 기존 OWS168·설정117·워크스페이스282와 Admin 기록66건(HTTP63·브라우저 응답 주입3건)을 현재 후보로 검증했습니다.

Debug506건(미실행8), 변경 관련 Release·Clippy·개발 Release build를 확인했습니다. Admin 실행 입력·산출물 해시가 같은 기존 build와 단위/린트 근거를 재사용했습니다. 상세 수와 입력 경계는 resources/verification/ows-exception-profiles-qualified-20261031/gates-final.json 및 reuse-boundary.json을 확인합니다. 중간 후보와 실패 원문은 보존하며 현재 합격으로 합산하지 않습니다. 실제 XML 루트와 미사용 namespace 선언의 구분3건도 동일 후보에 포함했습니다.

다음 실행 단위는 생성된 전체 백로그의 A단계 ASSESS-STORE-001입니다. 정상 데이터·MIME·스키마 및 legacy WFS payload 동등성은 B단계 후속 격차로 기록했습니다. 다중 DB 복구·확장/community·공식 QA·제품 전체 완료는 남아 있습니다. 원본·기존 변경·운영 데이터·복구 키·샘플242·캐시·과거 정본을 보존했습니다. 패키지·설치 시험·운영 배포·버전/태그 변경·커밋/푸시는 수행하지 않았습니다.


재현할 때 raw-evidence.zip의 원문을 사용합니다. 공개 검토본의 공백 정리는 public-copy-normalization.json으로 구분합니다. 인증·DB·원래 키는 공개하지 않습니다.
