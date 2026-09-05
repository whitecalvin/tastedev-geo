# ADR 0067: WMS Capabilities operation endpoints and root metadata

## 상태

승인 — core profile implemented and live-captured

## 결정

- WMS GetCapabilities는 서버가 제공하는 GET과 POST binding을 모두 광고한다. GetMap, GetFeatureInfo, DescribeLayer와 GetLegendGraphic은 현재 구현된 GET binding만 광고한다.
- operation endpoint는 configured online resource를 보존하면서 `SERVICE=WMS&` KVP prefix를 추가한다. 기존 query가 있으면 `&`, 없으면 `?`를 사용하고 XML attribute에서 안전하게 escape한다.
- root Layer에는 service title과 abstract를 함께 발행한다. untrusted metadata는 기존 bounded validation과 XML escape를 그대로 통과한다.
- 구현되지 않은 reference GeoServer 출력 포맷, exception mode, CRS 또는 extension operation은 차등 결과를 맞추기 위해 광고하지 않는다.

## 검증

WMS 단위 회귀는 GET/POST binding, query가 있거나 없는 endpoint 조합, escaped KVP separator와 root Layer metadata를 검증한다. 현재 data_dir의 loopback live capture에서도 세 구조 marker가 모두 확인됐다.

## 제한

전체 WMS Capabilities body는 기준 catalog의 비활성/미발견 store, 전체 EPSG 목록, provider/contact/keywords, 추가 출력 포맷과 extension 차이 때문에 아직 일치하지 않는다. 이 증분은 WMS-001 부분 지원을 유지한다.
