# ADR 0046: WMTS GetFeatureInfo through shared WMS execution

## 상태

구현 및 vector/raster-store 수직 검증

## 결정

- WMTS layer summary는 public identifier/title과 별도로 catalog layer의 명시적 queryable opt-in을 보존한다. active feature resource는 Streaming+Bbox+Paging과 native CRS→EPSG:3857 변환을 실제 지원해야 하며, coverage는 `RasterFeatureInfo` capability와 EPSG:3857 schema를 제공해야 queryable로 분류한다.
- queryable layer가 하나 이상 있을 때만 GetFeatureInfo operation을 광고하고, 각 queryable layer에 reference와 실행이 일치하는 application/json, application/vnd.ogc.gml, application/vnd.ogc.gml/3.1.1, text/html, text/plain, text/xml 고유 형식을 광고한다.
- GetFeatureInfo는 GetTile과 동일한 `EPSG:900913` level 0–24 matrix, style, PNG tile format, row/column bounds를 사용한다.
- I/J는 0–255, INFOFORMAT은 광고한 allowlist, FEATURE_COUNT는 양수, vendor BUFFER는 0–16의 단일값만 허용한다.
- typed plan은 tile BBOX, 256×256 map context, query layer, pixel, info format/count/buffer를 parameterized WMS 1.3 GetFeatureInfo query로 낮추고 공용 WMS feature executor를 호출한다.
- WMS vector loader는 output BBOX 경계를 native store CRS로 bounded 역변환하고, feature-info click envelope를 원본 CRS에서 먼저 검사한 뒤 교차하는 geometry만 output CRS로 재투영한다.
- SLD parser는 DTD와 사용자 정의 entity를 계속 금지하되 XML predefined entity와 표준 TextSymbolizer placement/font 컨테이너를 bounded capture로 수용한다.
- GetFeatureInfo는 tile cache가 없어도 실행 가능하다. GetTile도 shared WMS renderer를 직접 사용하며 cache가 구성된 경우에만 bounded read-through/write-through 경로를 추가한다.

## 검증

- queryable layer만 InfoFormat을 받고 GetFeatureInfo가 level 24 matrix 정의와 함께 광고되는 serializer 회귀
- tile/pixel/info/count/buffer의 WMS lowering과 non-queryable/out-of-range 거부 단위 시험
- 실제 in-memory vector store의 Web Mercator level-0 pixel 요청이 application/json으로 동일 feature ID를 반환하는 수직 시험
- catalog opt-in, feature resource, raster capability와 schema CRS 조합을 검증해 opt-out, capability 미지원 또는 EPSG:3857 비호환 coverage가 InfoFormat을 광고하지 않는 회귀
- 동일 external WMS store의 queryable EPSG:3857 coverage 두 개가 production catalog handler에서 InfoFormat을 광고하고 WMTS→WMS lowering→bounded upstream GetFeatureInfo JSON 실행까지 이어지는 무네트워크 수직 시험
- configured `topp:states`의 JSON/GML/GML3.1.1/text-XML reference/candidate status, media type 및 normalized body 4/4 exact 차등
- workspace format, all-target/all-feature Clippy `-D warnings`, 전체 단위·문서 시험 및 Phase 0 gate 통과

## 남은 범위

RESTful WMTS resource URL, dimension/time/elevation, cross-upstream 또는 vector/raster mixed feature-info 의미 합성, property-name vendor parameters, non-empty GML 3.1.1 전체 application-schema 의미와 외부 OGC conformance는 미완료다.
