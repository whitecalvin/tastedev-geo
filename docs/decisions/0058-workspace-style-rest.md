# ADR 0058: Workspace SLD style REST lifecycle

## 상태

승인 — workspace SLD JSON/raw core profile

## 결정

- `/rest/workspaces/{workspace}/styles.json`과 개별 `.json` 경로는 workspace style list와 name, filename, workspace 메타데이터를 제공한다.
- raw SLD는 개별 `.sld` GET/PUT으로 제공하고 collection POST는 명시적인 `name` query parameter를 요구한다. SLD/XML 미디어 유형만 허용하고 그 외는 415로 거부한다.
- 모든 raw body는 공통 HTTP body limit와 style parser의 1 MiB, depth, element, text 제한을 통과해야 한다. DOCTYPE/entity, malformed/unsupported SLD/SE와 UTF-8이 아닌 본문은 catalog mutation 전에 거부한다.
- create/update는 원문을 보존하면서 full catalog validation 뒤 원자 snapshot으로 발행한다. 기본 delete는 layer default style 또는 layer-group style 참조가 있으면 거부한다. `recurse=true`는 참조를 `None`으로 전환한 동일 snapshot에서 style을 제거한다.
- 권한은 `REST`, 요청 workspace, `styles` collection의 교차 scope로 평가하고 성공 mutation은 generation을 발행한다.

## 검증

기준 `StyleController`와 `StyleControllerTest`에서 workspace list/get, JSON metadata, raw SLD create/get/put, identity와 referenced delete 계약을 확인했다. contract 시험은 workspace link를 검증한다. HTTP 수직 시험은 XXE 거부와 generation 보존, valid SLD create, metadata/raw retrieval, parsed replacement, layer binding, non-recursive conflict와 recursive reference clear/delete를 검증한다.

## 제한

ADR 0063/0064가 별도 durable state의 persistence/restart와 즉시 renderer graph 갱신을 제공하며 원본 data_dir는 변경하지 않는다. global styles, layer alternate-style association, JSON/XML metadata create/update, SLD 1.1 content negotiation, ZIP/image resource package, raw serialization normalization, YSLD/CSS/Mapbox extensions, purge와 인증된 기준 live CRUD 차등은 미완료다.
