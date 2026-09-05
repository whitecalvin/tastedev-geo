# ADR 0057: GeoTIFF coverage REST lifecycle

## 상태

승인 — JSON core profile

## 결정

- `/rest/workspaces/{workspace}/coveragestores.json`과 개별 `.json` 경로에 GeoTIFF store list, get, create, update, delete를 제공한다.
- create/update source는 기존 `file:data/...` 파일을 canonicalize한 결과가 startup data directory 안에 있을 때만 허용한다. catalog 발행 전에 512 MiB 한도의 GeoTIFF decoder로 실제 파일을 검증한다.
- GET은 source URL과 canonical host path를 반환하지 않고 `url`을 `[redacted]`로 고정한다. workspace/identity 변경은 403, 지원하지 않는 store type과 안전하지 않거나 잘못된 GeoTIFF는 400으로 구분한다.
- `/rest/workspaces/{workspace}/coveragestores/{store}/coverages.json`과 개별 `.json` 경로에 configured coverage list, get, create, update, delete를 제공한다. create는 coverage resource와 non-queryable publishing layer를 한 catalog snapshot에서 발행한다.
- coverage update는 identity와 store binding을 보존하고 native name과 canonical CRS만 변경한다. 기본 delete는 publishing layer가 있으면 거부하고 `recurse=true`일 때 layer와 resource를 함께 제거한다. layer-group 참조는 삭제를 거부한다.
- 권한은 `REST`, 요청 workspace, `coveragestores` 또는 `coverages` collection의 교차 scope로 평가하고 모든 mutation은 full catalog validation 뒤 generation을 발행한다.

## 검증

contract 시험은 coverage-store/coverage JSON envelope와 workspace-scoped link를 검증한다. HTTP 수직 시험은 실제 최소 GeoTIFF 두 개를 data directory 안에 생성해 store create/get/redacted representation/update/delete, sibling path escape 거부와 generation 보존을 검증한다. coverage 시험은 raster store 위에 resource/layer를 발행하고 canonical SRS update, non-recursive conflict와 recursive delete를 검증한다.

## 제한

ADR 0063/0064가 durable persistence/restart와 GeoTIFF route 재발견·즉시 OWS graph 갱신을 제공한다. remote COG, WorldImage/ImageMosaic, file upload/configure, title/bounds/nativeCRS/grid/bands metadata, XML/HTML과 인증된 기준 live CRUD 차등은 미완료다.
