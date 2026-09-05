# ADR 0054: Redacted typed datastore REST

## 상태

승인 — PostGIS core JSON profile, intentional secret-input divergence

## 결정

- `/rest/workspaces/{workspace}/datastores.json`과 `/rest/workspaces/{workspace}/datastores/{name}.json`에 list, get, create, update, delete를 제공한다.
- list/get envelope와 `dataStores`/`dataStore`, name, workspace, type, enabled 필드는 기준 GeoServer 구조를 따른다. `connectionParameters`는 존재하지만 실제 값과 secret reference 이름을 모두 숨기고 `{ "redacted": true }`만 반환한다.
- PostGIS create/update는 literal connection string을 받지 않는다. `connectionParameters.secretReference.string`에 portable 환경변수 이름을 받아 `SecretReference`로만 catalog에 저장한다. Shapefile/GeoPackage create는 `connectionParameters.url.string`의 `file:data/...` 참조만 받고 기존 target을 canonicalize한 뒤 configured data_dir 내부인지 확인한다. workspace/path identity와 document identity가 다르면 거부한다.
- mutation은 전체 catalog validation 후 snapshot과 generation을 원자 발행한다. resource가 참조하는 store 삭제는 거부한다. 권한은 `REST`, 요청 workspace, `datastores` collection의 교차 범위로 평가한다.

## 검증

기준 `DataStoreControllerTest`와 `DataStoreController`에서 envelope, workspace scope, identity update와 참조 삭제 계약을 확인했다. contract 시험은 typed secret-reference input과 list link를 검증한다. HTTP 수직 시험은 PostGIS create/get/update/delete, workspace-scoped grant, identity 변경 거부, schema 갱신과 응답 본문에 secret reference 이름이 없고 redacted marker만 있음을 검증한다. 별도 파일-store 수직 시험은 내부 directory 생성 성공, `..` escape 거부, generation 비발행과 canonical host 경로 비노출을 검증한다. catalog 회귀는 참조 store 삭제에서 snapshot과 generation이 유지됨을 확인한다.

## 제한

기준 GeoServer는 provider별 literal connection parameter map을 허용하지만 이는 현재 보안 프로파일에서 의도적으로 받거나 반환하지 않는다. ADR 0063/0064가 typed secret reference와 catalog를 durable/live graph에 반영한다. 파일 datastore update와 file upload/configure, enabled toggle, connection test/reset, recurse/purge, XML/HTML 및 인증된 기준 live CRUD 차등은 미완료다. schema 제거도 현재 typed PUT 범위에 포함하지 않는다.
