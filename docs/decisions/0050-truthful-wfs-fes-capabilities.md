# ADR 0050: Truthful WFS 2.0 FES capability advertisement

## 상태

승인 — 구현된 filter profile만 광고

## 결정

WFS 2.0 Capabilities는 실행 가능한 filter AST와 일치하는 다음 FES 구조를 광고한다.

- `ResourceId` identifier capability
- logical operators
- equality/ordering 6종과 Like, Null, Between 비교 연산자
- Envelope와 Point geometry operand
- BBOX, Intersects, Disjoint, Within, Contains, DWithin, Beyond 공간 연산자
- 기존 allowlist 문자열 함수 3종

Temporal FES operator와 구현되지 않은 vendor 함수는 기준 GeoServer 문서에 존재하더라도 광고하지 않는다. 단순 literal temporal 비교 지원을 FES temporal operator 구현으로 확대 해석하지 않는다.

## 검증과 결과

serializer 시험은 ResourceIdentifier, PropertyIsBetween과 DWithin을 확인하고 Temporal_Capabilities 부재를 확인한다. 실제 configured data_dir candidate 문서에는 ResourceIdentifier 1, Scalar_Capabilities 1, ComparisonOperator 9, Spatial_Capabilities 1, GeometryOperand 2, SpatialOperator 7이 생성됐다. 14-request live baseline은 status 14/14, base Content-Type 13/14, body 5/14를 유지했다.

기준의 19 FeatureType과 provider/contact metadata, temporal capabilities 및 수백 vendor function은 여전히 차이다. 현재 candidate에 실행 가능한 vector type이 없으므로 성공 GetFeature body 증거 없이 FeatureType을 광고하지 않는다.
