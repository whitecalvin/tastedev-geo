# ADR 0056: Workspace-scoped layer REST lifecycle

## 상태

승인 — JSON core profile

## 결정

- `/rest/workspaces/{workspace}/layers.json`과 개별 `.json` 경로에 list, get, update, delete를 제공한다.
- update는 layer identity와 resource binding을 변경하지 않고 queryable flag와 이미 catalog에 존재하는 default style만 변경한다. workspace-qualified style을 먼저 찾고 global style을 다음으로 찾는다.
- 기본 delete는 layer만 제거해 resource를 유지한다. `recurse=true`는 같은 resource를 게시하는 다른 layer가 없을 때 resource도 함께 제거한다. layer group 참조가 있으면 두 삭제 형태 모두 거부한다.
- 권한은 `REST`, 요청 workspace, `layers` collection의 교차 scope로 평가하고 모든 mutation은 full catalog validation 후 generation을 발행한다.

## 검증

기준 `LayerController`와 `LayerControllerTest`에서 workspace alias, default style JSON update, non-destructive PUT, layer-only delete와 recursive resource delete 계약을 확인했다. contract 시험은 layer envelope와 workspace link를 검증한다. HTTP 수직 시험은 workspace/namespace, typed datastore, feature resource/layer와 style을 준비한 뒤 default style/queryable update, GET representation, recursive layer/resource delete와 generation 5를 검증한다.

## 제한

ADR 0063/0064가 durable persistence/restart와 즉시 OWS graph 갱신을 제공한다. global `/rest/layers` alias, alternate styles, advertised/enabled/opaque, attribution, metadata, default style clear, layer-group cascade removal, XML/HTML과 인증된 기준 live CRUD 차등은 미완료다.
