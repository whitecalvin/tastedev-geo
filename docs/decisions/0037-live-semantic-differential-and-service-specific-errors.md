# ADR 0037: live semantic differential과 서비스별 오류 의미

## 상태

구현 및 부분 검증

## 결정

- 동일한 14개 비파괴 GET manifest를 실제 configured data_dir 기반 Rust candidate에 전송하는 `capture-candidate.ps1`을 제공한다. 임시 loopback 프로세스는 anonymous core-read만 명시 활성화하고 inherited bearer 변수를 child environment에서 제거한다.
- `capture-reference.ps1`은 URL과 선택적 bearer를 환경변수 이름으로만 받으며 값은 fixture redaction 목록에 포함한다.
- `compare-live-captures.ps1`은 status, base Content-Type, XML 또는 OGC exception 의미를 비교하고 값·본문·URL을 포함하지 않는 기계 판독형 보고서를 생성한다.
- WMS handler 오류는 WMS 1.x `ServiceExceptionReport`로 직렬화하고 operation별 기준 code/locator/message category를 보존한다. 공통 KVP parse 오류는 기존 OWS envelope를 유지한다.
- WFS DescribeFeatureType은 기준 media type을 사용하고, 빈 GetFeature selection은 기준의 MissingParameterValue/GetFeature 의미로 반환한다.
- WMTS Capabilities는 기준 text/xml media type을 사용한다.

## 현재 증거

- live status: 14/14
- base Content-Type: 13/14
- 오류 의미(code, locator, message category): 4/4
- 전체 body semantic equality: 4/14. 나머지는 성공 Capabilities/XSD 9개와 REST 401 container representation 1개다.

성공 문서의 불일치는 승인된 차이가 아니며, 광고 범위·서비스 메타데이터·스키마 구조를 확장한 뒤 재검증해야 한다. REST 401의 servlet-container HTML을 그대로 복제하는 것은 보안 및 서버 구현 종속성이 있어 별도 호환성 결정을 요구한다.
