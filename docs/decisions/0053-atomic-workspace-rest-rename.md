# ADR 0053: Atomic workspace REST rename

## 상태

승인 — process-local JSON profile

## 결정

- `/rest/workspaces/{name}.json` PUT은 기준 GeoServer와 같이 workspace 이름 변경을 허용한다.
- workspace create는 동일 prefix namespace가 없으면 기준 GeoServer처럼 함께 만들고, 빈 workspace delete는 그 workspace를 가리키는 namespace를 같은 snapshot에서 제거한다.
- 이름이 바뀌면 workspace key/name, namespace의 workspace 참조, 해당 workspace의 qualified store key/name과 resource의 store 참조를 하나의 복제 snapshot에서 함께 갱신한다.
- resource와 layer의 공개 이름은 namespace identity이므로 workspace rename만으로 prefix를 변경하지 않는다. namespace prefix 변경은 별도 namespace 계약이다.
- 대상 workspace 충돌, 빈 이름, catalog graph validation 실패에서는 현재 snapshot과 generation을 유지한다.

## 검증

기준 `WorkspaceController`와 `WorkspaceTest.testPutNameChange`에서 rename과 빈 이름 거부 계약을 확인했다. catalog 회귀는 namespace/store/resource 참조가 함께 이동하고 충돌 요청에서 generation이 유지됨을 검증한다. HTTP 수직 회귀는 `roads` 생성, `transport`로 PUT, 새 경로 GET, 새 경로 DELETE와 generation 1→2→3을 검증한다.

## 제한

ADR 0063/0064의 별도 durable state, restart recovery와 live handler transaction에 포함되며 원본 data_dir 디렉터리는 rename하지 않는다. default workspace alias, metadata/isolated 속성, XML/HTML 및 인증된 기준 서버 live rename 차등은 미완료다.
