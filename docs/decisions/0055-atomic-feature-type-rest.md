# ADR 0055: Atomic feature type REST resource and layer publication

## 상태

승인 — configured feature type JSON core profile

## 결정

- `/rest/workspaces/{workspace}/datastores/{store}/featuretypes.json`과 개별 `.json` 경로에 configured list, get, create, update, delete를 제공한다.
- workspace 생성은 기준 GeoServer처럼 동일 prefix namespace를 함께 생성한다. 빈 workspace 삭제는 연결된 namespace도 같은 snapshot에서 제거한다.
- feature type create는 `ResourceKind::Feature` resource와 queryable publishing layer를 한 validated snapshot에서 함께 생성한다. store/namespace가 path scope와 다르면 거부하고 SRS identifier를 canonical form으로 저장한다.
- update는 public name과 store/namespace identity 변경을 금지하고 native name과 SRS metadata만 갱신한다. 기본 delete는 publishing layer가 있으면 거부하며 `recurse=true`에서 layer와 resource를 함께 제거한다. layer group이 layer를 참조하면 recurse도 거부한다.
- 권한은 `REST`, 요청 workspace, `featuretypes` collection의 교차 scope로 평가한다.

## 검증

기준 `FeatureTypeController`와 `FeatureTypeControllerTest`에서 envelope, store/namespace scope, resource와 layer 동시 생성, identity update 및 recursive delete 계약을 확인했다. contract 시험은 JSON parse와 datastore-scoped link를 검증한다. HTTP 수직 시험은 workspace/namespace와 typed datastore 준비, create, get, SRS update, identity 변경 거부, non-recursive conflict와 recursive delete를 검증하고 generation 5에서 종료한다.

## 제한

현재 create는 physical schema creation을 수행하지 않으므로 nativeName과 SRS를 명시해야 하며 ADR 0064 rebuild에서 backend availability를 재평가한다. ADR 0063이 durable persistence/restart를 제공한다. attributes, nativeCRS WKT, bounding boxes, projection policy, metadata, enabled toggle, `list=available/all`, reset/recalculate, workspace-only alias route, XML/HTML과 인증된 기준 live CRUD 차등은 미완료다.
