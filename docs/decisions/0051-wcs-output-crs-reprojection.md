# ADR 0051: Bounded WCS subsetting and output CRS reprojection

## 상태

승인 — built-in EPSG nearest-neighbor profile

## 결정

- WCS 2.0 GetCoverage는 단일 `OUTPUTCRS`를 받아 built-in CRS transform이 실제 지원하는 EPSG pair만 실행한다.
- `SUBSETTINGCRS`는 built-in EPSG transform pair를 허용한다. native coverage envelope를 요청 CRS로 densify 변환해 trim을 검증하고, 선택 envelope를 native CRS로 다시 densify 변환한 뒤 원 native bounds로 clamp하여 datastore query로 낮춘다.
- datastore에는 계속 native CRS `RasterQuery`만 전달한다. bounded chunk의 범위, 중복, 완전성과 byte limit를 검증한 뒤 서버가 output grid 픽셀 중심을 output→native로 역변환해 nearest-neighbor로 재표본화한다.
- output envelope는 source envelope 경계 네 변을 각각 16구간으로 densify해 변환한 좌표의 min/max로 계산한다. GeoTIFF grid dimensions, pixel scale, tie point와 EPSG GeoKey는 output schema를 사용한다.

## 검증

planner 회귀는 EPSG:3857 native/non-native subsetting과 EPSG:4326 output을 허용하고 duplicate output, CRS84와 unsupported pair를 거부한다. 실제 2×1 UInt8 GeoTIFF HTTP 수직 시험은 EPSG:3857 전체 extent를 EPSG:4326으로 출력해 dimensions, longitude/latitude scale, EPSG 4326 GeoKey와 `[0,255]` 값을 확인한다. 별도 요청은 EPSG:4326 longitude left-half trim을 native EPSG:3857 1×1 window로 낮춰 tiepoint와 첫 sample `0`을 확인한다.

## 제한

현재 resampling은 nearest-neighbor이며 bilinear/cubic, nodata-aware interpolation, slice, axis alias/order, rotated grids, grid-shift/vertical CRS, arbitrary band layout과 true HTTP response streaming은 미완료다. 이 증거를 전체 WCS conformance나 기준 GeoServer numeric differential 완료로 확대하지 않는다.
