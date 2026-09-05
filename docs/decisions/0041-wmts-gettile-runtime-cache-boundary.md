# ADR 0041: WMTS GetTile runtime and cache activation boundary

## 상태

구현 및 수직 통합 검증

## 결정

- WMTS GetTile은 `EPSG:900913`의 level 0–24, 256×256 PNG, default style 핵심 프로파일만 허용하고 typed plan을 공용 WMS 1.3 GetMap 렌더링 문맥으로 낮춘다.
- GetTile과 TileMatrixSet은 파일 캐시와 공용 WMS 렌더러가 모두 조립된 snapshot에서만 capabilities에 광고한다. 캐시가 없으면 기존의 명시적 `OperationNotSupported` 경계를 유지한다.
- 파일 캐시 루트는 운영자가 미리 만든 절대 디렉터리여야 하며 canonical data directory 내부를 거부한다. 원본 data directory는 읽기 전용으로 유지한다.
- 초기 부트스트랩과 원자적 data directory 재적재가 동일한 cache `Arc`를 공유한다. 캐시 miss는 blocking 파일 I/O를 Tokio blocking pool로 격리하고 렌더 후 원자 게시하며, hit는 렌더러를 호출하지 않고 검증된 PNG를 반환한다.
- WMTS layer identifier는 catalog map의 public qualified name을 사용한다. 내부 layer 표시 이름을 실행 식별자로 사용하지 않는다.
- 현재 운영 기본 한도는 tile당 4 MiB, cache 전체 1 GiB이며 한도 초과와 저장소 오류는 경로를 노출하지 않는 안정 OGC 오류로 변환한다.

## 검증

- 캐시 비활성 capabilities가 GetTile을 광고하지 않는 회귀
- 캐시 활성 capabilities의 GetTile operation, layer link 및 level 0–24 matrix 정의 회귀
- 실제 GeoTIFF data directory 부트스트랩, HTTP GetTile PNG 렌더, 동일 바이트 cache hit, cache entry 검증 및 재적재 후 backend 유지 수직 시험
- 상대 경로, 누락 디렉터리 및 data directory 내부 cache 경로 거부 binary parser 시험
- workspace format, all-target/all-feature Clippy `-D warnings`, 전체 단위·문서 시험과 Phase 0 gate 통과

## 남은 범위

동시 miss stampede 조정, metatile 절단, dimension 프로파일, LRU/운영 quota 구성, cache invalidation과 catalog/style 변경의 자동 연결, WMTS GetFeatureInfo, 기준 GeoServer body/image 차등 및 다중 프로세스 캐시는 아직 완료되지 않았다.
