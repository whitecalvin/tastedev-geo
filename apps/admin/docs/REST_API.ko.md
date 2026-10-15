# TASTEGEO 0.2.8 REST API

Admin 도움말의 새 [REST 레이어 발행 흐름](REST_PUBLICATION.ko.md)은 PostGIS 등록부터 스타일 적용·피처 조회·지도 확인까지 단계별 실행, 충돌 처리 및 재로그인 복구를 제공합니다. 아래 기본 API 참고와 구분되는 업무 시나리오입니다.

선택한 서버의 기본 URL 아래 경로입니다. JSON 요청은 Content-Type: application/json, 응답은 Accept: application/json을 사용합니다.

인증: Server에서 설정한 Basic 또는 Bearer. Admin 로그인 쿠키는 Server API 인증 토큰이 아닙니다.

| 그룹 | 메서드 | 경로 |
| --- | --- | --- |
| 시스템 | GET | `/rest` |
| 시스템 | GET | `/rest.html` |
| 시스템 | GET | `/rest/index` |
| 시스템 | GET | `/rest/index.html` |
| 시스템 | GET | `/rest/about/status` |
| 시스템 | GET | `/rest/about/status.json` |
| 시스템 | GET | `/rest/about/status.xml` |
| 시스템 | GET | `/rest/about/status/{target}` |
| 시스템 | GET | `/rest/about/version` |
| 시스템 | GET | `/rest/about/version.json` |
| 시스템 | GET | `/rest/about/version.xml` |
| 시스템 | GET | `/rest/about/manifest` |
| 시스템 | GET | `/rest/about/manifest.json` |
| 시스템 | GET | `/rest/about/manifest.xml` |
| 시스템 | GET | `/rest/about/system-status` |
| 시스템 | GET | `/rest/about/system-status.json` |
| 시스템 | GET | `/rest/about/system-status.xml` |
| 시스템 | GET | `/rest/about/system-status.html` |
| 시스템 | GET | `/rest/crs.json` |
| 시스템 | GET | `/rest/crs/authorities` |
| 시스템 | GET | `/rest/crs/{definition}` |
| 시스템 | GET | `/rest/fonts` |
| 시스템 | GET | `/rest/fonts.json` |
| 시스템 | GET | `/rest/fonts.xml` |
| 시스템 | GET | `/rest/logging` |
| 시스템 | GET | `/rest/logging.html` |
| 시스템 | GET | `/rest/logging.json` |
| 시스템 | GET | `/rest/logging.xml` |
| 시스템 | GET | `/rest/settings` |
| 시스템 | GET | `/rest/settings.html` |
| 시스템 | GET | `/rest/settings.json` |
| 시스템 | GET | `/rest/settings.xml` |
| 시스템 | GET | `/rest/templates` |
| 시스템 | GET | `/rest/templates.html` |
| 시스템 | GET | `/rest/templates.json` |
| 시스템 | GET | `/rest/templates.xml` |
| 시스템 | GET | `/rest/templates/{template}` |
| 시스템 | POST, PUT | `/rest/reload` |
| 시스템 | POST, PUT | `/rest/reset` |
| 타일 | GET | `/gwc/rest/layers` |
| 타일 | GET | `/gwc/rest/layers.json` |
| 타일 | GET, PUT, POST | `/gwc/rest/layers/{layer}` |
| 시스템 | GET | `/rest/sldservice/{layer}/{file}` |
| 타일 | GET, POST | `/rest/tilepackages` |
| 보안 | GET, PUT, DELETE | `/rest/security/jwt.json` |
| 보안 | POST | `/rest/security/jwt/test.json` |
| 작업 | POST | `/rest/print` |
| 타일 | GET | `/rest/tilepackages.json` |
| 타일 | GET, DELETE | `/rest/tilepackages/{file}` |
| 타일 | DELETE | `/rest/tilepackages/jobs/{id}` |
| 작업 | GET | `/rest/wps/executions` |
| 작업 | GET | `/rest/wps/executions.json` |
| 작업 | GET, DELETE | `/rest/wps/executions/{id}` |
| 타일 | GET, POST | `/gwc/rest/seed` |
| 타일 | GET | `/gwc/rest/seed.json` |
| 타일 | GET, POST | `/gwc/rest/seed/{layer}` |
| 타일 | POST | `/gwc/rest/masstruncate` |
| 타일 | GET | `/gwc/rest/diskquota` |
| 타일 | GET | `/gwc/rest/diskquota.json` |
| 타일 | GET | `/gwc/rest/gridsets` |
| 타일 | GET | `/gwc/rest/gridsets.json` |
| 타일 | GET, PUT, POST, DELETE | `/gwc/rest/gridsets/{name}` |
| 시스템 | GET, HEAD | `/rest/resource` |
| 시스템 | GET, HEAD | `/rest/resource/{*resource_path}` |
| 보안 | GET, PUT | `/rest/security/acl/catalog` |
| 보안 | GET, PUT | `/rest/security/acl/catalog.json` |
| 보안 | GET, PUT | `/rest/security/acl/catalog.xml` |
| 보안 | GET, POST, PUT | `/rest/security/acl/layers` |
| 보안 | GET, POST, PUT | `/rest/security/acl/layers.json` |
| 보안 | GET, POST, PUT | `/rest/security/acl/layers.xml` |
| 보안 | DELETE | `/rest/security/acl/layers/{rule}` |
| 보안 | POST, DELETE | `/rest/security/roles/role/{role}` |
| 보안 | POST, DELETE | `/rest/security/roles/role/{role}/user/{user}` |
| 보안 | POST, DELETE | `/rest/security/roles/role/{role}/group/{group}` |
| 보안 | GET | `/rest/security/roles/group/{group}` |
| 보안 | POST, DELETE | `/rest/security/usergroup/user/{user}` |
| 보안 | POST, DELETE | `/rest/security/usergroup/user/{user}/authkey` |
| 보안 | POST, DELETE | `/rest/security/usergroup/user/{user}/group/{group}` |
| 보안 | POST, DELETE | `/rest/security/usergroup/group/{group}` |
| 보안 | GET | `/rest/security/roles` |
| 보안 | GET | `/rest/security/roles.json` |
| 보안 | GET | `/rest/security/roles.xml` |
| 보안 | GET | `/rest/security/roles/user/{user}` |
| 보안 | GET, POST | `/rest/security/usergroup/users` |
| 보안 | GET, POST | `/rest/security/usergroup/users.json` |
| 보안 | GET, POST | `/rest/security/usergroup/users.xml` |
| 보안 | GET | `/rest/security/usergroup/groups` |
| 보안 | GET | `/rest/security/usergroup/groups.json` |
| 보안 | GET | `/rest/security/usergroup/groups.xml` |
| 보안 | GET, POST | `/rest/urlchecks` |
| 보안 | GET | `/rest/urlchecks.json` |
| 보안 | GET | `/rest/urlchecks.xml` |
| 보안 | GET | `/rest/urlchecks.html` |
| 보안 | GET, PUT, DELETE | `/rest/urlchecks/{name}` |
| 보안 | GET | `/rest/security/usergroup/user/{user}/groups` |
| 보안 | GET | `/rest/security/usergroup/user/{user}/groups.json` |
| 보안 | GET | `/rest/security/usergroup/user/{user}/groups.xml` |
| 보안 | GET | `/rest/security/usergroup/group/{group}/users` |
| 보안 | GET | `/rest/security/usergroup/group/{group}/users.json` |
| 보안 | GET | `/rest/security/usergroup/group/{group}/users.xml` |
| 서비스 | GET, PUT | `/rest/services/wms/settings.json` |
| 서비스 | GET, PUT | `/rest/services/wms/settings.xml` |
| 서비스 | GET, PUT | `/rest/services/wms/settings` |
| 서비스 | GET, PUT | `/rest/services/wfs/settings.json` |
| 서비스 | GET, PUT | `/rest/services/wfs/settings.xml` |
| 서비스 | GET, PUT | `/rest/services/wfs/settings` |
| 서비스 | GET, PUT | `/rest/services/wmts/settings.json` |
| 서비스 | GET, PUT | `/rest/services/wmts/settings.xml` |
| 서비스 | GET, PUT | `/rest/services/wmts/settings` |
| 서비스 | GET, PUT | `/rest/services/wcs/settings.json` |
| 서비스 | GET, PUT | `/rest/services/wcs/settings.xml` |
| 서비스 | GET, PUT | `/rest/services/wcs/settings` |
| 카탈로그 | GET, POST | `/rest/workspaces.json` |
| 카탈로그 | GET, POST | `/rest/workspaces.xml` |
| 카탈로그 | GET, PUT, DELETE | `/rest/workspaces/{name}` |
| 카탈로그 | GET, POST | `/rest/namespaces.json` |
| 카탈로그 | GET, POST | `/rest/namespaces.xml` |
| 카탈로그 | GET, PUT, DELETE | `/rest/namespaces/{prefix}` |
| 카탈로그 | GET, POST | `/rest/workspaces/{workspace}/datastores.json` |
| 카탈로그 | GET, POST | `/rest/workspaces/{workspace}/datastores.xml` |
| 카탈로그 | GET, PUT, DELETE | `/rest/workspaces/{workspace}/datastores/{name}` |
| 카탈로그 | GET, POST | `/rest/workspaces/{workspace}/datastores/{store}/featuretypes.json` |
| 카탈로그 | POST | `/rest/workspaces/{workspace}/datastores/{store}/sqlview-preview.json` |
| 카탈로그 | GET, POST | `/rest/workspaces/{workspace}/datastores/{store}/featuretypes.xml` |
| 카탈로그 | GET, PUT, DELETE | `/rest/workspaces/{workspace}/datastores/{store}/featuretypes/{name}` |
| 카탈로그 | GET | `/rest/workspaces/{workspace}/layers.json` |
| 카탈로그 | GET | `/rest/workspaces/{workspace}/layers.xml` |
| 카탈로그 | GET, PUT, DELETE | `/rest/workspaces/{workspace}/layers/{name}` |
| 카탈로그 | POST | `/rest/styles` |
| 카탈로그 | GET | `/rest/styles.json` |
| 카탈로그 | GET | `/rest/styles.xml` |
| 카탈로그 | GET, PUT, DELETE | `/rest/styles/{name}` |
| 카탈로그 | GET | `/rest/workspaces/{workspace}/styles.json` |
| 카탈로그 | GET | `/rest/workspaces/{workspace}/styles.xml` |
| 카탈로그 | POST | `/rest/workspaces/{workspace}/styles` |
| 카탈로그 | GET, PUT, DELETE | `/rest/workspaces/{workspace}/styles/{name}` |
| 카탈로그 | GET, POST | `/rest/layergroups.json` |
| 카탈로그 | GET, POST | `/rest/layergroups.xml` |
| 카탈로그 | GET, PUT, DELETE | `/rest/layergroups/{name}` |
| 카탈로그 | GET, POST | `/rest/workspaces/{workspace}/layergroups.json` |
| 카탈로그 | GET, POST | `/rest/workspaces/{workspace}/layergroups.xml` |
| 카탈로그 | GET, PUT, DELETE | `/rest/workspaces/{workspace}/layergroups/{name}` |
| 카탈로그 | GET | `/rest/workspaces/{workspace}/settings` |
| 카탈로그 | GET | `/rest/workspaces/{workspace}/settings.json` |
| 카탈로그 | GET | `/rest/workspaces/{workspace}/settings.xml` |
| 카탈로그 | GET | `/rest/workspaces/{workspace}/settings.html` |
| 카탈로그 | GET | `/rest/workspaces/{workspace}/templates` |
| 카탈로그 | GET | `/rest/workspaces/{workspace}/templates.html` |
| 카탈로그 | GET | `/rest/workspaces/{workspace}/templates.json` |
| 카탈로그 | GET | `/rest/workspaces/{workspace}/templates.xml` |
| 카탈로그 | GET | `/rest/workspaces/{workspace}/templates/{template}` |
| 카탈로그 | GET, POST | `/rest/workspaces/{workspace}/coveragestores.json` |
| 카탈로그 | GET, POST | `/rest/workspaces/{workspace}/coveragestores.xml` |
| 카탈로그 | GET, PUT, DELETE | `/rest/workspaces/{workspace}/coveragestores/{name}` |
| 카탈로그 | GET, POST | `/rest/workspaces/{workspace}/coveragestores/{store}/coverages.json` |
| 카탈로그 | GET, POST | `/rest/workspaces/{workspace}/coveragestores/{store}/coverages.xml` |
| 카탈로그 | GET, PUT, DELETE | `/rest/workspaces/{workspace}/coveragestores/{store}/coverages/{name}` |
| 카탈로그 | GET, POST | `/rest/workspaces/{workspace}/wmsstores.json` |
| 카탈로그 | GET, POST | `/rest/workspaces/{workspace}/wmsstores.xml` |
| 카탈로그 | GET, PUT, DELETE | `/rest/workspaces/{workspace}/wmsstores/{name}` |
| 카탈로그 | GET, POST | `/rest/workspaces/{workspace}/wmslayers.json` |
| 카탈로그 | GET, POST | `/rest/workspaces/{workspace}/wmslayers.xml` |
| 카탈로그 | GET, PUT, DELETE | `/rest/workspaces/{workspace}/wmslayers/{name}` |
| 카탈로그 | GET, POST | `/rest/workspaces/{workspace}/wmsstores/{store}/wmslayers.json` |
| 카탈로그 | GET, POST | `/rest/workspaces/{workspace}/wmsstores/{store}/wmslayers.xml` |
| 카탈로그 | GET, PUT, DELETE | `/rest/workspaces/{workspace}/wmsstores/{store}/wmslayers/{name}` |
| 카탈로그 | GET, POST | `/rest/workspaces/{workspace}/wfsstores.json` |
| 카탈로그 | GET, POST | `/rest/workspaces/{workspace}/wfsstores.xml` |
| 카탈로그 | GET, PUT, DELETE | `/rest/workspaces/{workspace}/wfsstores/{name}` |
| 카탈로그 | PUT | `/rest/workspaces/{workspace}/datastores/{store}/{file}` |
| 카탈로그 | PUT | `/rest/workspaces/{workspace}/coveragestores/{store}/{file}` |

## 실행 샘플
- GET /rest/about/version.json: 서버 버전 — JSON 문서를 조회합니다.
- GET /rest/about/status.json: 서버 상태 — JSON 문서를 조회합니다.
- GET /rest/workspaces.json: 워크스페이스 목록 — workspaces.workspace 배열을 반환합니다.
- GET /rest/workspaces/{workspace}.json: 워크스페이스 상세 — JSON 문서를 조회합니다.
- GET /rest/namespaces.json: 네임스페이스 목록 — JSON 문서를 조회합니다.
- GET /rest/workspaces/{workspace}/datastores.json: 데이터스토어 목록 — JSON 문서를 조회합니다.
- GET /rest/workspaces/{workspace}/datastores/{store}/featuretypes.json: 피처 타입 목록 — JSON 문서를 조회합니다.
- GET /rest/workspaces/{workspace}/layers.json: 레이어 목록 — JSON 문서를 조회합니다.
- GET /rest/workspaces/{workspace}/layers/{name}.json: 레이어 상세 — JSON 문서를 조회합니다.
- GET /rest/workspaces/{workspace}/styles.json: 스타일 목록 — JSON 문서를 조회합니다.
- GET /rest/styles.json: 전역 스타일 목록 — JSON 문서를 조회합니다.
- GET /rest/workspaces/{workspace}/layergroups.json: 레이어 그룹 목록 — JSON 문서를 조회합니다.
- GET /rest/workspaces/{workspace}/coveragestores.json: 커버리지스토어 목록 — JSON 문서를 조회합니다.
- GET /rest/workspaces/{workspace}/coveragestores/{store}/coverages.json: 커버리지 목록 — JSON 문서를 조회합니다.
- GET /rest/workspaces/{workspace}/wmsstores.json: 원격 WMS 저장소 목록 — JSON 문서를 조회합니다.
- GET /rest/workspaces/{workspace}/wfsstores.json: 원격 WFS 저장소 목록 — JSON 문서를 조회합니다.
- GET /rest/services/wms/settings.json: WMS 설정 — JSON 문서를 조회합니다.
- GET /rest/services/wfs/settings.json: WFS 설정 — JSON 문서를 조회합니다.
- GET /rest/services/wmts/settings.json: WMTS 설정 — JSON 문서를 조회합니다.
- GET /rest/services/wcs/settings.json: WCS 설정 — JSON 문서를 조회합니다.
- GET /rest/settings.json: 전역 설정 — JSON 문서를 조회합니다.
- GET /rest/logging.json: 로깅 설정 — JSON 문서를 조회합니다.
- GET /rest/crs.json: 좌표계 목록 — JSON 문서를 조회합니다.
- GET /rest/tilepackages.json: 타일 패키지 목록 — JSON 문서를 조회합니다.
- GET /rest/wps/executions.json: WPS 작업 목록 — JSON 문서를 조회합니다.
- POST /rest/workspaces.json: 샘플 워크스페이스 생성 — workspace.name으로 새 워크스페이스를 생성합니다. 같은 이름이 있으면 409이며 덮어쓰지 않습니다.
- PUT /rest/workspaces/{workspace}.json: 샘플 워크스페이스 이름 변경 — 기존 이름과 새 이름을 지정합니다. 참조 중인 리소스 등 서버 제약에 따라 409가 발생할 수 있습니다.
- DELETE /rest/workspaces/{workspace}.json: 샘플 워크스페이스 삭제 — 지정한 워크스페이스를 삭제합니다. 소속 리소스가 남아 있으면 409입니다. 재귀 삭제는 하지 않습니다.

## 워크스페이스 응답
```json
{"workspaces":{"workspace":[{"name":"rest_sample"}]}}
{"workspace":{"name":"rest_sample"}}
```

## 워크스페이스
목록 응답: workspaces.workspace / 상세 응답: workspace
```json
{
  "workspace": {
    "name": "sample"
  }
}
```
## 네임스페이스
목록 응답: namespaces.namespace / 상세 응답: namespace
```json
{
  "namespace": {
    "prefix": "sample",
    "uri": "https://example.com/sample"
  }
}
```
## 데이터스토어
목록 응답: dataStores.dataStore / 상세 응답: dataStore
```json
{
  "dataStore": {
    "name": "postgis",
    "workspace": {
      "name": "rest_sample"
    },
    "type": "PostGIS",
    "connectionParameters": {
      "secretReference": {
        "string": "POSTGIS_URL"
      }
    }
  }
}
```
## 피처 타입
목록 응답: featureTypes.featureType / 상세 응답: featureType
```json
{
  "featureType": {
    "name": "roads",
    "nativeName": "roads",
    "srs": "EPSG:4326",
    "store": {
      "name": "postgis"
    }
  }
}
```
## 레이어
목록 응답: layers.layer / 상세 응답: layer
```json
{
  "layer": {
    "queryable": true,
    "defaultStyle": {
      "name": "default"
    }
  }
}
```
## 스타일
목록 응답: styles.style / 상세 응답: style
```xml
<?xml version="1.0" encoding="UTF-8"?>
<StyledLayerDescriptor version="1.0.0" xmlns="http://www.opengis.net/sld" xmlns:ogc="http://www.opengis.net/ogc"><NamedLayer><Name>sample</Name><UserStyle><Title>Sample</Title><FeatureTypeStyle /></UserStyle></NamedLayer></StyledLayerDescriptor>
```
## 전역 스타일
목록 응답: styles.style / 상세 응답: style
```xml
<?xml version="1.0" encoding="UTF-8"?>
<StyledLayerDescriptor version="1.0.0" xmlns="http://www.opengis.net/sld" xmlns:ogc="http://www.opengis.net/ogc"><NamedLayer><Name>sample</Name><UserStyle><Title>Sample</Title><FeatureTypeStyle /></UserStyle></NamedLayer></StyledLayerDescriptor>
```
## 레이어 그룹
목록 응답: layerGroups.layerGroup / 상세 응답: layerGroup
```json
{
  "layerGroup": {
    "name": "transport",
    "workspace": {
      "name": "rest_sample"
    },
    "publishables": {
      "published": []
    },
    "styles": {
      "style": []
    }
  }
}
```
## 전역 레이어 그룹
목록 응답: layerGroups.layerGroup / 상세 응답: layerGroup
```json
{
  "layerGroup": {
    "name": "overview",
    "publishables": {
      "published": [
        {
          "name": "workspace:layer"
        }
      ]
    },
    "styles": {
      "style": [
        null
      ]
    }
  }
}
```
## 커버리지스토어
목록 응답: coverageStores.coverageStore / 상세 응답: coverageStore
```json
{
  "coverageStore": {
    "name": "elevation",
    "workspace": {
      "name": "rest_sample"
    },
    "type": "GeoTIFF",
    "url": "file:data/elevation.tif"
  }
}
```
## 커버리지
목록 응답: coverages.coverage / 상세 응답: coverage
```json
{
  "coverage": {
    "name": "elevation",
    "nativeName": "elevation",
    "srs": "EPSG:4326",
    "store": {
      "name": "postgis"
    }
  }
}
```

SLD 생성은 /rest/styles 또는 /rest/workspaces/{workspace}/styles?name=sample에 application/vnd.ogc.sld+xml을 사용합니다. layers 목록에는 POST가 없으며 피처 타입/커버리지 게시로 레이어를 만듭니다.

## 오류
- 400: 형식·이름·요청 본문 오류
- 401: 인증 필요 또는 세션 만료
- 403: 역할·서버 권한 부족
- 404: 경로 또는 리소스 없음
- 405: 지원하지 않는 HTTP 메서드
- 409: 이름 중복·참조 중인 리소스·카탈로그 충돌
- 413: 요청 크기 한도 초과
- 415: Content-Type 불일치
- 429: 요청 속도 제한
- 503 / 504: 서버·카탈로그 이용 불가 또는 응답 시간 초과

읽기 기본 샘플은 데이터를 변경하지 않습니다. 생성·이름 변경·삭제 샘플은 실제 선택한 서버를 변경하며 편집자 이상과 명시적인 변경 확인이 필요합니다. 취소는 이미 도착한 쓰기의 롤백을 의미하지 않습니다.

## 재시도 가능한 발행 작업 (0.2.7)

`POST /rest/publication-operations/{key}`는 UUID 키와 JSON `{step, config: {workspace, store, layer, schema, table, geometry}, etag?}`를 받습니다. step은 workspace/datastore/featuretype/style/apply, geometry는 point/line/polygon입니다. 식별자는 영문/밑줄로 시작하는 영숫자/밑줄 63자 이하입니다. apply의 etag는 최초 승인한 강한 레이어 ETag입니다. 기존 REST 인증과 쓰기 권한에 더해 64자리 16진수 `x-tastegeo-publication-owner` 범위를 요구합니다. Admin은 비밀 키로 계정/연결 HMAC을 계산해 서버에서만 전달합니다. 직접 호출자는 인증 주체와 이 범위를 안정적으로 유지해야 합니다.

생성 성공은 HTTP 201, apply는 200이며 `{status, revision, replayed, resultFingerprint}`를 반환합니다. 동일 키·동일 범위·동일 본문은 원래 결과를 반환하고 replayed=true입니다. 원래 ETag가 현재와 달라도 이미 커밋된 결과를 먼저 확인합니다. 새 apply의 조건 불일치는 412, 키의 다른 본문은 409, 다른 범위/없는 조회 키는 404입니다. `GET /rest/publication-operations/{key}`는 자신의 결과를 200으로 조회합니다. 응답은 no-store이며 소유 해시·요청 digest를 노출하지 않습니다. 권한 거부는 403, 유효한 영속 저장소 부재는 503입니다.

영수증과 카탈로그는 한 파일에 원자적으로 커밋됩니다. 최대 4096개 결과를 자동 삭제하지 않으며 저장 실패/한도 도달 시 변경을 거부합니다. 단계마다 별도 커밋이고 전체 발행을 하나의 DB 트랜잭션으로 만들지 않습니다. 복구 절차와 버전/저장소 제한은 [발행 도움말](REST_PUBLICATION.ko.md)을 참조하세요.

## 피처 편집 저장 결과 복구 (0.2.8)

`POST /rest/feature-edit-operations/{key}`는 인증·쓰기 정책·레이어 ACL을 유지한 WFS Transaction XML broker입니다. generation/lookup/execute 모드로 복구 세대를 검증하고 같은 PostGIS 트랜잭션의 결과를 복구합니다. Admin 저장 API는 `operationKey` UUID와 `generation`을 요구하며 계정·연결·본문을 먼저 영속 기록합니다. lookup은 lockId 없는 동일 변경 XML을 사용합니다. 준비되지 않은 저장소에 기존 WFS 쓰기로 자동 대체하지 않습니다. [프로토콜과 DB 준비](../../../resources/guides/feature-save-recovery-20261015/PROTOCOL.ko.md), [사용 안내](FEATURE_SAVE_RECOVERY.ko.md)를 참조하세요.

현재 복구 세대 준비·백업 복원 및 본인 작업 읽기 전용 조회는 [복원 보호 계약](../../../resources/guides/feature-restore-guard-20261016/PROTOCOL.ko.md)을 따릅니다.
