# ADR 0039: source namespace schema 집계와 active 실행 경계

## 상태

구현 및 실제 기준 서버 차등 검증

## 결정

- typename 없는 WFS 2.0 DescribeFeatureType는 원본 data_dir의 source feature resource를 namespace별로 집계해 import-only XSD를 만든다. backend가 현재 활성화되지 않았다는 이유로 구성 스키마 발견 자체를 삭제하지 않는다.
- typename이 지정된 요청과 GetFeature 실행은 계속 active catalog 및 실제 schema route만 사용한다. source metadata가 실행 가능성을 암시하지 않도록 두 경계를 분리한다.
- `featuretype.xml`의 이름, native name, CRS 등은 문서 루트의 직계 자식에서만 추출한다. `defaultStyle/name`만 명시적으로 별도 허용하며 다른 중첩 `name`을 합치지 않는다.
- import `schemaLocation` query는 기준 GeoServer와 같은 RFC 3986 `%20` 공백 표기를 사용한다. endpoint와 query 의미는 유지한다.

## 검증

- 실제 configured data_dir에서 namespace import 수, namespace 집합, typename 집합과 schemaLocation query 의미를 값 비노출 방식으로 비교했다.
- live 14-request 차등에서 status 14/14, base Content-Type 13/14, 오류 의미 4/4를 유지했고 전체 body 의미 일치는 4/14에서 5/14로 증가했다.
- default DescribeFeatureType는 양쪽 모두 5개 XML element이며 semantic comparator를 통과한다.

## 남은 차이

WMS/WFS/WMTS/WCS Capabilities와 REST 401 표현은 여전히 기준과 다르다. source schema 발견 성공을 전체 WFS 또는 Phase 3 완료 근거로 사용하지 않는다.
