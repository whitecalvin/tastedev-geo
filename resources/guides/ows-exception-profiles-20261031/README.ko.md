# 기본·레거시·XML OWS 예외 계약

기준은 GeoServer 3.1.0-SNAPSHOT 소스 43aad8a81dec0d5376ad58f7929b3cac60a7dbbb입니다. 재사용 WAR의 내장 리비전 fbf8bbc9와 구분합니다. 코어 실행 동등성은 기존 core-equivalence 및 이번 reference-reuse-proof에 한정하며 extension/community 전체를 대표하지 않습니다.

## 요청 선택과 예외 형식

XML 루트의 service·version·operation과 KVP/경로 힌트의 우선순위를 구분합니다. 유효한 본문 읽기 요청을 URL의 Transaction으로 실행하지 않습니다. 지원하지 않는 XML에서 URL의 쓰기 작업으로 넘어가지 않으며 프로토콜 reader 실패는 실행 가능한 컨텍스트가 아닙니다. 인증·권한·서비스 설정을 확인한 뒤 보존한 reader 오류를 반환합니다. DTD·외부 엔터티·중복 루트·깊이/요소/본문 제한은 유지합니다.

실제 XML 루트의 네임스페이스로 reader·예외 처리기를 선택하며, 사용하지 않는 선언은 이를 바꾸지 않습니다. WCS2 루트 네임스페이스는 예외 처리기 선택에 영향을 주지만 다른 service의 실제 실행 권한을 WCS로 바꾸지 않습니다. HTTP 상태 하나만으로 성공을 판단하지 않습니다. 특히 WFS1.0/1.1 및 WMS의 HTTP200 XML 예외는 데이터 성공이 아니며 피처 분류의 내부 소비자도 이를 구분합니다.

| 요청 프로필 | 예외 응답 |
|---|---|
| WMS1.1.1 | ServiceExceptionReport, application/vnd.ogc.se_xml;charset=UTF-8, HTTP200 |
| WMS1.3 | WMS 예외 XML, HTTP200 |
| WFS1.0 | 레거시 ServiceExceptionReport, text/xml;charset=UTF-8, HTTP200 |
| WFS1.1 | OWS1.0 예외 XML, HTTP200 |
| WFS2.0 | OWS1.1/보고 버전2.0.0, 오류별 상태 |
| WCS2 | OWS2.0, OperationNotSupported501·NoSuchCoverage404·XML reader NoApplicableCode500 등 |
| 공통 dispatcher/잘못된 service | 선택된 서비스의 reader 오류와 별도의 공통 OWS1.0 프로필 |

선택적 legacy code는 NoApplicableCode일 때 생략하고 OWS 필수 exceptionCode는 유지합니다. XML 특수 문자 escaping과 출력 한도는 보존합니다. DescribeFeatureType도 실제 피처 조회와 같은 canonical 이름·namespace 해석으로 권한을 검사합니다. 가상 워크스페이스의 외부 이름은 존재 여부와 무관한 오류가 되어야 하며 WMS 오류에 외부 그룹 구성원 이름을 노출하지 않습니다.

## 검증 해석과 보존 범위

627개의 동일 GET·form POST·XML 요청은 HTTP 상태, 정규화 MIME, XML 루트·네임스페이스·보고 버전, 예외 코드·locator만 비교합니다. 전문 XML·오류 문구·XSD·정상 데이터·지도 픽셀 전체 동등성 판정이 아닙니다. 성공 대조군과 진단 사례를 예외 합격 건수로 합산하지 않습니다.

Native의 기존 /ows WMTS 별칭, URI가 맞지 않는 namespace spoof 차단은 유지합니다. Java WCS AcceptFormats binding 오류를 정상 기능의 기준으로 삼아 Native의 유효한 XML 형식 지원을 제거하지 않습니다. 참조 WAR에 없는 WCS1.x 모듈의 기존 Native 기능도 제거하지 않습니다. 정상 JSON Content-Type의 charset 차이와 정상 데이터 본문 동등성은 B단계 과제입니다. Native401/403, 사용자·연결·잠금 소유권을 참조의 느슨한 실패 방식에 맞춰 완화하지 않습니다.

최종 합격 수·실행 파일 해시·개발 게이트·재사용 경계는 같은 후보의 verification/ows-exception-profiles-qualified-20261031/RESULT.ko.md와 gates-final.json을 확인합니다. 중간 후보 결과는 최종 후보 합격으로 합치지 않습니다. 원문 요청·응답과 로그는 raw-evidence.zip, 공개 검토본의 공백 정리는 public-copy-normalization.json으로 연결합니다. 개인 인증·DB·복구 키·원본 샘플은 공개 아카이브에 넣지 않습니다.

패키지 생성·설치 시험·운영 배포는 수행하지 않습니다. 전체 A단계·전체 제품·공식 QA 완료를 의미하지 않습니다.
