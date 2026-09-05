# ADR 0049: WFS live boundary validation order

## 상태

승인 — 오류 경계 프로파일만 검증됨

## 기준 관찰

동일 configured data_dir에서 비파괴 WFS 2.0 GET 6건을 기준 GeoServer와 Rust candidate에 실행했다. unknown Describe/GetFeature type, COUNT=0, 음수 STARTINDEX, 미지원 OUTPUTFORMAT과 UTF-8 CQL 미종결 요청은 모두 HTTP 400과 동일 base Content-Type을 반환했지만 최초 OGC code/locator/message category는 0/6만 일치했다.

## 결정

- GetFeature adapter는 CQL/FES filter syntax를 먼저 검증하고, 그 다음 qualified type namespace를 확인한 뒤 paging/output 등 나머지 typed plan을 만든다.
- malformed filter syntax는 `NoApplicableCode`, unknown qualified prefix는 `InvalidParameterValue`/`namespace`로 변환한다.
- selected DescribeFeatureType의 unknown type은 `InvalidParameterValue`/`DescribeFeatureType`로 변환한다.
- 기준에서 관찰된 COUNT=0 unknown-namespace message category를 별도 회귀로 고정하되 사용자 입력값이나 namespace 이름은 오류 본문에 반사하지 않는다.

## 검증과 제한

수정 후 6건 모두 status, base Content-Type, OGC code, locator와 안정 message category가 일치했다. unit regression은 malformed filter가 namespace보다 먼저 실패하고 namespace가 STARTINDEX보다 먼저 실패함을 검증한다.

configured data_dir의 candidate에는 실행 가능한 vector type이 없어 성공 GetFeature 동일-body 차등을 만들 수 없었다. 별도 PostGIS 통합 시험은 현재 연결 설정에 명시적 비다운그레이드 SSL mode가 없어 fail-closed 되었다. TLS 정책을 완화하거나 오류 경계 성공을 feature-body/Unicode 함수 호환 증거로 확대하지 않는다.
