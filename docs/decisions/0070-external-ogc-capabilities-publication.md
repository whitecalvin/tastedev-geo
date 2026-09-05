# ADR 0070: 외부 OGC capabilities 발견과 원자적 카탈로그 게시

## 상태

승인 — 발견·파싱·카탈로그 게시, WFS/WMS 자동 조립, WMSStore/WFSStore REST와 환경 참조 Basic/Bearer 인증 검증 완료

## 결정

- 외부 WMS/WFS capabilities는 공용 outbound HTTP 정책을 통과한 HTTPS GET으로만 읽는다. DNS 전체 응답 검사, 주소 고정, 프록시·자동 redirect 차단, hop별 재검증과 응답 상한은 `outbound-http` 경계에서 적용한다.
- 안전한 GET은 DNS/transport failure와 HTTP 429/502/503/504만 최대 2회 재시도한다. 정책·인증 형식·metadata/body ceiling 오류와 다른 status는 재시도하지 않는다. 각 시도는 URL-check, DNS 전체 answer와 socket pinning을 처음부터 다시 검증한다. 동일 runtime client에서 연속 transient failure 5회면 30초 circuit을 열어 즉시 실패하고 cooldown 뒤 half-open 성격의 새 요청이 성공하면 초기화한다.
- 성공 상태와 XML media type만 수용하며 본문은 4 MiB로 제한한다. XML 파서는 DTD, processing instruction, 일반 entity reference, 과도한 깊이·노드·속성·텍스트를 거부한다.
- WMS 1.1.1/1.3.0의 이름 있는 layer, queryable 상속, CRS와 GetMap format, WFS 1.0/1.1/2.0의 feature type, 기본 CRS와 output format만 bounded 모델로 승격한다. 중복 이름과 모호한 핵심 구조는 실패 처리한다.
- 발견 결과는 기존 snapshot을 복제하고 workspace·이름 충돌·endpoint 종류·전체 참조 그래프를 검증한 뒤 새 catalog 값으로 반환한다. 오류 시 입력 snapshot은 변경하지 않는다.
- 외부 endpoint는 HTTPS URL과 선택적 secret reference만 보존하며 credential literal은 허용하지 않는다. native QName과 공개 catalog 이름을 분리한다.
- 구성 단계가 검증된 native schema를 제공한 경우에 한해 WFS 2.0 GetFeature를 `GeoJSON`으로 읽는 어댑터를 제공한다. projection·paging·취소·BBOX·sort와 typed feature 검증을 지원한다. BBOX는 WFS 2.0 authority axis order로 KVP를 만들고 sort property는 schema 검증 후 explicit A/D KVP로 내린다. ResourceId, scalar comparison, between, SQL-style LIKE, null, BBOX와 bounded logical composition은 FES 2.0 XML KVP로 내리고 Filter capability를 광고한다. Add·Sub·Mul·Div typed arithmetic comparison과 `strToLowerCase`·`strToUpperCase`·`strLength` 단항 함수 비교도 공통 typed AST가 검증한 피연산자를 그대로 내린다. 별도 query BBOX와 predicate가 함께 있으면 상호 배타적인 `bbox`/`filter` KVP를 동시에 보내지 않고 geometry attribute의 GML 3.2 Envelope BBOX를 predicate와 `And`로 결합해 의미를 보존한다. 검증된 비어 있지 않은 XY Point·LineString·Polygon·MultiPoint·MultiLineString·MultiPolygon·GeometryCollection의 Intersects·Disjoint·Within·Contains와 DWithin·Beyond는 WFS 2.0 축 순서의 GML 3.2 geometry로 내린다. 공간 geometry는 좌표 256개·collection 깊이 8·최종 URL 8 KiB 상한을 적용하고 Z 좌표·잘못된 geometry·음수 또는 비유한 거리를 upstream 요청 전에 거부한다. transaction은 동등성이 확보될 때까지 fail-closed 거부한다. 원격 과잉 반환이나 schema 불일치는 실패 처리한다.
- WFS 2.0 runtime schema는 Capabilities의 모든 허용 feature type에 대한 DescribeFeatureType XSD가 성공해야 한 번에 반환한다. XSD namespace와 QName을 해석하고 scalar/GML geometry type, nullability, 단일값 cardinality, 유일 속성과 CRS를 datastore schema로 검증한다. namespace 재바인딩, foreign wrapper, 두 geometry, list/custom type과 모호한 선언은 거부한다.
- server assembly는 credential이 없고 catalog URL-check가 매 capabilities/schema/feature URL을 승인하는 외부 WFS만 활성화한다. endpoint의 단일 canonical host/port만 DNS·redirect allowlist로 사용하고 전체 schema 발견을 30초로 제한한다. 하나라도 실패하면 해당 store route를 전혀 게시하지 않고 안정적인 진단만 남긴다.
- WMS 1.1.1/1.3.0 layer BoundingBox와 geographic fallback을 상속하고 버전별 EPSG:4326 축 순서를 내부 east/north envelope로 정규화한다. 선택한 layer에 지원 CRS extent와 PNG 또는 JPEG가 있을 때만 256x256 가상 RGBA raster schema를 게시한다. PNG를 우선 선택하고 없을 때 JPEG로 fallback하며 JPEG 요청은 `TRANSPARENT=FALSE`, decode 결과 Alpha=255로 정규화한다. 실제 요청 크기·extent는 `RasterQuery`에서 결정하며 최대 4,194,304 pixel과 16 MiB decode ceiling을 적용한다.
- 외부 WMS GetFeatureInfo는 queryable raster layer를 별도 bounded `RasterFeatureInfoQuery`로 실행한다. 동일 catalog WMS store의 sibling layer는 최대 64개까지 같은 backend identity와 완전히 동일한 map/pixel/format/projection/limit 문맥을 확인한 뒤 `LAYERS`와 `QUERY_LAYERS`를 원래 순서대로 한 upstream 요청에 전달해 opaque 응답을 재작성하지 않는다. 중복 layer, 서로 다른 문맥, 서로 다른 store/backend와 vector/raster 혼합은 upstream 전에 거부한다. WMS 1.3.0은 CRS/I/J, 1.1.1은 SRS/X/Y를 사용하고 EPSG:4326 축 순서를 GetMap과 동일하게 보존한다. capabilities가 정확히 광고한 text/plain, JSON/GeoJSON 또는 GML만 허용하며 feature count, buffer, projection, 8 KiB URL, cancellation과 최대 16 MiB 출력 상한을 적용한다. JSON은 구문을, GML은 DTD·PI·entity를 거부하는 공용 bounded XML profile을 검증한다. untrusted HTML을 그대로 중계하지 않으며 HTML-only upstream에는 이 capability를 광고하지 않는다.
- server assembly는 credential이 없고 catalog URL-check가 capabilities/GetMap URL을 승인하는 외부 WMS만 활성화한다. 선택된 모든 resource가 발견 metadata와 일치해야 routed raster snapshot을 한 번에 게시하며 하나라도 실패하면 해당 store 전체를 비활성화한다.
- 외부 인증은 catalog와 REST에 환경 `credentialReference`만 보존한다. 해석된 secret은 4 KiB 이하의 ASCII `Basic ` 또는 `Bearer ` Authorization 전체 값이어야 하며 zeroizing wrapper에서만 유지한다. outbound transport는 이를 sensitive header로 표시해 동일 정책이 승인한 redirect 모든 hop에 적용한다. 누락·잘못된 reference나 malformed header는 store를 활성화하지 않는다.
- WMSStore REST는 bounded JSON/XML만 받으며 unknown field를 거부해 username/password literal을 수용하지 않는다. list/get 응답의 capabilities 위치는 항상 redacted한다. create/update는 workspace mutation gate 안에서 URL-check preflight와 bounded capabilities discovery를 수행하고, 발견된 전체 layer graph와 재구성한 OWS runtime을 동일 generation에 persist-before-publish한다. 실패 시 이전 catalog/runtime을 유지한다. delete는 기본적으로 참조 충돌이며 명시적 `recurse=true`에서만 store/resource/layer를 함께 제거한다.
- WFSStore REST도 동일한 strict/redacted/atomic 계약을 사용하되 create/update는 Capabilities에 광고된 모든 feature type의 DescribeFeatureType XSD가 검증된 뒤에만 graph와 runtime을 게시한다. 하나의 XSD라도 namespace/QName/schema/cardinality/CRS 검증에 실패하면 store는 생성되거나 갱신되지 않는다.
- 첫 프로파일은 capabilities/schema를 reload 사이에 캐시하지 않는다. 시작·REST create/update·reload는 upstream metadata를 새로 검증하고 실패하면 이전 immutable catalog/runtime snapshot을 유지한다. stale metadata로 성공을 가장하지 않는다. 외부 WMS가 WMTS를 통해 사용될 때의 rendered tile만 기존 bounded tile-cache의 revision/invalidation/corruption-recovery 정책을 따르며 direct WMS/WFS 응답은 별도 캐시하지 않는다.
- GetMap/GetFeature 본문은 transport의 청크 stream으로 읽고 각 청크 사이에 request cancellation과 checked aggregate byte ceiling을 적용한다. Content-Length가 없거나 잘못 작아도 실제 누적 크기가 한계를 넘는 즉시 stream을 중단한다. WMS와 WFS의 한계 초과는 각각 raster/feature limit 오류로 분리한다. 현재 PNG·JPEG·GeoJSON decoder 입력은 bounded buffer이므로 transport streaming이 decoder-level constant-memory parsing을 의미하지는 않는다.
- 각 outbound runtime client는 endpoint label이 없는 포화 `u64` 누적 카운터로 logical request, DNS/redirect/retry를 포함한 실제 transport attempt, accepted response, transient failure, circuit rejection, delivered stream byte, stream completion/failure와 consumer abandonment를 제공한다. body limit/transport 오류는 첫 terminal error에서 한 번만 failure로 세고 끝까지 `None`을 관찰한 경우만 completion, terminal 전에 drop된 경우만 abandonment로 센다. discovery client와 여기서 생성한 sibling route는 같은 counter handle을 공유한다. active OWS handler가 handle snapshot을 label 없이 포화 합산해 `/metrics`에 게시하며 reloadable handler 교체와 함께 원자적으로 바뀌므로 이전 runtime 값이 섞이지 않는다. URL·host·store 이름·상태 본문·credential은 metric dimension이나 값에 넣지 않는다.

## 검증

- WMS 두 버전의 layer 상속과 WFS feature/output-format 파싱, DTD·중복·자원 상한 거부를 단위 시험으로 검증했다.
- 실제 outbound 정책을 거치는 무네트워크 transport 시험에서 상태·media type·body 제한 경계를 검증했다.
- WMS/WFS catalog publication 성공, unsafe URL·이름 충돌 시 원본 snapshot 불변, server assembly 비활성 진단을 회귀 시험으로 고정했다.
- WFS 2.0 어댑터가 SSRF-safe transport를 통해 projection·paging 요청을 만들고 bounded typed `GeoJSON` feature를 반환하며 요청 count를 넘긴 응답을 거부함을 검증했다.
- namespace-validated DescribeFeatureType 정상 XSD와 namespace spoofing·재바인딩·중복 sequence·list/custom type 거부를 검증했다. Capabilities→XSD 전체 발견 후 server public route 조립→GetFeature 실행을 무네트워크 수직 시험으로 고정했다.
- WMS 1.3.0 axis-order bounds를 정규화하고 capabilities→server public raster route→policy-checked GetMap→bounded PNG RGBA/band selection 실행을 무네트워크 수직 시험으로 고정했다. 픽셀 상한과 미지원 resampling은 서로 다른 안정적 오류로 거부한다.
- JPEG-only capabilities가 runtime으로 활성화되고 GetMap이 `image/jpeg`, `TRANSPARENT=FALSE`를 사용하며 exact dimension의 bounded RGB decode를 불투명 RGBA band로 변환하는지 무네트워크 수직 시험으로 고정했다. PNG와 JPEG가 함께 있으면 무손실·투명도 보존을 위해 PNG를 우선한다.
- queryable WMS 1.3.0 layer의 capabilities→public raster route→GetFeatureInfo JSON 응답을 실제 server HTTP dispatch까지 무네트워크로 고정했다. 같은 external WMS store의 두 public coverage가 한 grouped backend를 공유하고 upstream `LAYERS/QUERY_LAYERS`에 native layer 두 개를 순서대로 보내며 응답을 그대로 반환함을 검증했다. duplicate/mismatched/65-layer 요청과 cross-store HTTP 조합은 transport 전에 안정적으로 거부한다. EPSG:4326 north/east BBOX, I/J, projection과 output ceiling을 검증한다. WMS 1.1.1은 east/north BBOX와 SRS/X/Y를 사용하고 정상 text 및 bounded GML을 수용함을 별도로 고정했다. HTML-only 광고는 transport 전에 capability 오류로 거부하며 GML DTD/entity 응답은 backend 오류로 폐기한다.
- WMTS publication은 catalog layer가 queryable로 opt-in했고 해당 raster store가 `RasterFeatureInfo`를 광고하며 discovered coverage schema가 고정 lowering CRS인 EPSG:3857일 때만 coverage별 InfoFormat과 operation을 노출한다. queryable external WMS EPSG:3857 coverage 두 개를 production catalog handler로 조립해 Capabilities 광고와 WMTS→WMS→단일 upstream JSON 실행을 고정하고, capability 미지원, EPSG:3857 비호환 또는 catalog opt-out coverage는 광고하지 않음을 검증했다.
- WMSStore JSON/XML의 credential field 거부와 redacted 응답, workspace authorization, list/get, 참조 충돌·recursive delete, URL-check 거부 시 generation/catalog 불변을 controller 시험으로 고정했다. 실제 discovery 성공 후 runtime route 실행은 외부 서비스 수직 시험과 catalog rebuild 시험의 조합으로 검증하며 live 기준 서버 차등은 별도 HOLD다.
- WFSStore JSON/XML도 credential field 거부, redacted 응답, list/get, 참조 충돌·recursive delete와 URL-check 거부 시 generation/catalog 불변을 controller 시험으로 고정했다. Capabilities→전체 XSD→typed GetFeature public route는 별도 무네트워크 수직 시험으로 검증했다.
- outbound 인증 시험은 opaque scheme, 빈 Basic/Bearer와 control 문자를 거부하고 승인된 secret header가 매 redirect hop에 적용되는지만 관찰한다. 실제 값은 assertion·로그·fixture에 포함하지 않는다. 전체 code-only gate와 보안 자동 23개가 통과했다.
- 외부 WFS EPSG:4326 BBOX가 WFS 2.0 north/east KVP 순서로 변환되고 validated descending sort가 bounded URL에 포함되며 Bbox/Sort capability만 정확히 광고됨을 단위 시험으로 고정했다.
- FES 2.0 scalar predicate가 bounded depth 16/node 128 XML로 직렬화되고 property/literal/resource ID가 XML escaped되며 LIKE wildcard·case 계약과 논리 조합을 보존하는지 검증했다. 미지원 산술 predicate는 upstream 요청 전에 `InvalidQuery`로 거부한다.
- scalar predicate와 EPSG:4326 query BBOX를 함께 넣었을 때 별도 `bbox` KVP가 없고 FES `And` 아래 GML 3.2 Envelope가 north/east lower·upper corner로 결합되는지 검증했다.
- EPSG:4326 XY Point Intersects가 GML 3.2 north/east `pos`로 내려가며 Z Point는 URL 생성 전에 `InvalidQuery`로 거부되는지 검증했다.
- EPSG:4326 MultiPoint Contains가 표준 `MultiPoint/pointMember`와 north/east 좌표로 내려가고 257좌표 LineString이 고정 256좌표 상한에서 거부되는지 검증했다. MultiLineString과 MultiPolygon은 각각 GML 3.2 `MultiCurve/curveMember`, `MultiSurface/surfaceMember`로 직렬화한다.
- EPSG:3857 DWithin kilometre 거리와 음수 거리 거부, Add 비교와 allowlisted lowercase 함수 비교가 typed FES 2.0 expression으로 내려가는지 검증했다.
- transient 503→200 재시도, transport failure 임계치 후 circuit 즉시 거부, cooldown 후 정상 응답 회복과 비재시도 오류 경계를 fake transport 시험으로 고정했다. 요청 URL이나 인증 값은 evidence에 기록하지 않는다.
- redirect 재검증을 거친 multi-chunk 응답이 aggregate body ceiling을 넘는 즉시 `ResponseLimit`으로 종료되는 transport 시험과 WMS/WFS bounded collection 수직 시험을 고정했다.
- transient 503 재시도와 circuit open/cooldown 회복 시험이 logical request/transport attempt/accepted/transient/circuit counter의 정확한 누적값도 검증한다.
- 정상 stream 완전 소비의 byte/completion과 poll 전 drop의 abandonment, aggregate limit terminal failure가 서로 배타적인 카운터로 기록되는지 검증한다.
- 두 client snapshot의 포화 합산과 label 부재, reload 전후 Router `/metrics`가 새 active handler 값만 노출하는 수직 시험을 고정한다.
- `catalog`, `external-services`, `server`의 단위·문서 시험과 all-target/all-feature Clippy `-D warnings`를 고정 Rust 툴체인에서 통과시킨다.

## 제한

Capabilities namespace의 더 엄격한 profile 검증, XSD import/include·복합/반복 속성, 원격 스타일 해석, OAuth refresh/mTLS/다른 인증 scheme, 서로 다른 upstream 및 vector/raster mixed-layer GetFeatureInfo·HTML sanitization과 추가 map format, WFS Z/M 공간 좌표·추가 함수와 transaction, per-store health 상세/metadata conditional cache와 기준 GeoServer 차등은 후속 작업이다. 외부 store disabled 상태는 활성화하지 않는다. network download는 증분식이지만 PNG·JPEG·GeoJSON decoder와 feature-info body는 bounded body를 모아 처리하므로 decoder/parser-level constant-memory 처리는 미완료다. 이 ADR은 외부 서비스 전체 호환 완료를 의미하지 않는다.
