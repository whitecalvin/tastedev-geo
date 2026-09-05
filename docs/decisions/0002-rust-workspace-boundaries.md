# ADR 0002: Rust workspace 경계와 의존 방향

- 상태: 승인됨
- 기능 ID: `P1-01`

## 결정

Workspace를 다음 계층으로 분리하고 의존은 아래 방향으로만 흐르게 한다.

1. 기반 값/정책: `geometry`, `crs`, `filter`, `ogc-common`, `config`, `observability`
2. 도메인/API: `catalog`, `security`, `datastore-api`, `style`, `plugin-api`
3. 어댑터: `store-postgis`, `store-geopackage`, `store-shapefile`, `store-geotiff`
4. 실행 계층: `render`, `tile-cache`, `wms`, `wfs`, `wmts`, `wcs`, `rest-api`
5. 조립 계층: `server`
6. 검증 도구: `compat-tests`

프로토콜 crate는 특정 저장소 구현에 의존하지 않고 `datastore-api`만 사용한다. `server`만 서비스·보안·관측성·REST 구현을 조립한다. `compat-tests`는 제품 crate의 내부 API에 의존하지 않고 공개 HTTP/fixture를 비교한다.

## 오류 경계

- 기반 crate는 구조화된 도메인 오류를 정의하며 HTTP 상태를 알지 못한다.
- OGC 서비스는 도메인 오류를 OGC exception code와 locator로 변환한다.
- REST API는 동일 오류를 REST 상태와 안전한 응답으로 변환한다.
- 저장소 어댑터는 공급자 오류와 비밀정보를 외부로 그대로 전달하지 않는다.
- `unsafe`는 workspace lint로 금지하며 불가피한 FFI crate는 별도 ADR과 격리 crate 없이는 추가하지 않는다.

## 호환성과 버전 정책

- 안정 Rust와 workspace MSRV를 사용한다.
- 공개 crate API는 프로젝트 내부 semver 정책을 따르고 breaking change는 ADR을 요구한다.
- 동적 플러그인은 Rust ABI를 직접 노출하지 않으며 `plugin-api`의 버전·capability 계약을 사용한다.

## 결과

순환 의존성은 허용하지 않는다. CI는 metadata 기반 의존 그래프 검사와 전체 feature clippy/test를 실행한다.
