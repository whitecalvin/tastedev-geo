# GeoServer 호환성 기능 매트릭스

이 문서는 `tools/generate-feature-inventory.ps1`로 생성된다. 수동 편집하지 않는다.

## 요약

- 전체 기능/발견 항목: 221
- 프로파일 `core`: 97
- 프로파일 `extension`: 57
- 프로파일 `future`: 67

| 범주 | 항목 수 |
|---|---:|
| Caching | 1 |
| Catalog | 1 |
| Data store | 3 |
| Extension | 1 |
| Migration | 1 |
| Module | 146 |
| OGC common | 2 |
| Rendering | 1 |
| REST | 1 |
| REST controller | 52 |
| Security | 1 |
| Style | 1 |
| WCS | 1 |
| WFS | 4 |
| WMS | 4 |
| WMTS | 1 |

## 핵심 계약 기능

| ID | 기능 | 우선순위 | Rust crate | 상태 | 호환 수준 |
|---|---|---|---|---|---|
| CACHE-001 | Tile cache | P0 | tile-cache | 검증 | 부분 지원 |
| CAT-001 | Catalog and configuration model | P0 | catalog | 검증 | 부분 지원 |
| MIG-001 | Read-only data_dir analyzer and migration | P0 | config | 검증 | 부분 지원 |
| OWS-001 | OWS KVP parsing and version negotiation | P0 | ogc-common | 검증 | 부분 지원 |
| OWS-002 | OWS exception reports | P0 | ogc-common | 검증 | 부분 지원 |
| PLUGIN-001 | Versioned extension API | P1 | plugin-api | 검증 | 부분 지원 |
| RENDER-001 | Map rendering pipeline | P0 | render | 검증 | 부분 지원 |
| REST-001 | Catalog and service configuration REST API | P0 | rest-api | 검증 | 부분 지원 |
| SEC-001 | Authentication and resource authorization | P0 | security | 검증 | 부분 지원 |
| STORE-001 | PostGIS vector store | P0 | store-postgis | 검증 | 부분 지원 |
| STORE-002 | GeoPackage and Shapefile stores | P1 | store-geopackage;store-shapefile | 검증 | 부분 지원 |
| STORE-003 | GeoTIFF and COG raster stores | P0 | store-geotiff | 분석 | 부분 지원 |
| STYLE-001 | SLD and SE parsing | P0 | style | 검증 | 부분 지원 |
| WCS-001 | WCS capabilities and coverage operations | P0 | wcs | 검증 | 부분 지원 |
| WFS-001 | WFS GetCapabilities | P0 | wfs | 검증 | 부분 지원 |
| WFS-002 | WFS DescribeFeatureType | P0 | wfs | 검증 | 부분 지원 |
| WFS-003 | WFS GetFeature | P0 | wfs | 검증 | 부분 지원 |
| WFS-004 | WFS Transaction and LockFeature | P1 | wfs | 검증 | 부분 지원 |
| WMS-001 | WMS GetCapabilities | P0 | wms | 검증 | 부분 지원 |
| WMS-002 | WMS GetMap | P0 | wms | 검증 | 부분 지원 |
| WMS-003 | WMS GetFeatureInfo | P0 | wms | 검증 | 부분 지원 |
| WMS-004 | WMS DescribeLayer and GetLegendGraphic | P1 | wms | 검증 | 부분 지원 |
| WMTS-001 | WMTS capabilities and tile operations | P0 | wmts | 검증 | 부분 지원 |

## 해석 규칙

- `core`: 첫 릴리스 핵심 필수 프로파일의 분석 대상
- `extension`: 공식 확장 모듈이며 핵심 의존성이 있는 경우 우선순위를 재평가
- `future`: community 모듈로 첫 릴리스 완료 조건에서 제외하되 누락 없이 추적
- 자동 발견 행은 구현 완료를 의미하지 않으며 계약 단계에서 기능 단위로 분해
- 전체 제품 완료에는 extension 및 future/community도 포함한다. 첫 릴리스 프로파일과 전체 완료는 구분한다.
- 현재 소스 기준 전체 격차·실행 순서는 product-roadmap.md 및 product-roadmap.json을 사용한다. 과거 verified 문구는 현재 후보의 검증 증명이 아니다.
