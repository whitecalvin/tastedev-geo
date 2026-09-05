# ADR 0059: Workspace layer-group REST lifecycle

## 상태

승인 — workspace JSON core profile

## 결정

- `/rest/workspaces/{workspace}/layergroups.json`과 개별 `.json` 경로에 list, get, create, update, delete를 제공한다.
- JSON core envelope는 name, workspace, ordered `publishables.published`와 positionally aligned optional `styles.style`을 사용한다. 빈 publishable 목록과 non-empty style count 불일치는 거부한다.
- local layer 이름은 요청 workspace로 qualify하고, 이미 qualify된 layer도 같은 workspace만 허용한다. style은 요청 workspace style을 우선하고 global style을 fallback으로 사용하며 다른 workspace style은 거부한다.
- create/update는 모든 layer/style 참조를 먼저 해석한 뒤 full catalog graph validation과 함께 한 snapshot으로 발행한다. PUT은 name/workspace 이동을 허용하지 않는다. 잘못된 참조나 충돌은 기존 snapshot과 generation을 보존한다.
- 권한은 `REST`, 요청 workspace, `layergroups` collection의 교차 scope로 평가한다.

## 검증

기준 `LayerGroupController`와 `LayerGroupControllerTest`에서 workspace list/get, ordered publishables/styles, empty group, calculated graph validation, identity-fixed PUT과 delete 계약을 확인했다. contract 시험은 canonical JSON envelope와 workspace link를 검증한다. HTTP 수직 시험은 두 layer와 두 style을 준비하고 missing member 원자 거부, create/get ordering과 null style, identity-change 거부, member/style replacement와 delete를 검증한다.

## 제한

ADR 0063/0064가 durable persistence/restart와 즉시 OWS graph 갱신을 제공한다. global layer groups, nested groups, SINGLE/OPAQUE/CONTAINER/NAMED/EO modes, root layer/style, bounds/CRS 자동 계산, title/abstract/keywords/metadata, alternate output properties and links, XML/HTML과 인증된 기준 live CRUD 차등은 미완료다.
