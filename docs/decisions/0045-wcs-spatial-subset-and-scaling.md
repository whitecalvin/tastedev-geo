# ADR 0045: WCS spatial subset and scaling query boundary

## 상태

구현 및 HTTP GeoTIFF 공간 metadata 검증

## 결정

- WCS 2.0 KVP `SUBSET`은 advertised `x`/`y` axis의 `axis(lower,upper)` trim만 허용한다. 각 axis는 최대 한 번이며 유한한 `lower < upper`와 native envelope 내부 범위를 요구한다.
- 생략된 axis는 native extent를 유지한다. 명시 scale이 없으면 선택 extent와 native resolution 비율에서 최소 1 pixel인 출력 크기를 계산한다.
- `SCALESIZE`는 `x(size)`/`y(size)`를 axis별 최대 한 번 허용한다. 양의 u32만 허용하고 생략 axis는 proportional size를 유지한다.
- `SCALEFACTOR`는 정확히 하나의 유한한 양수 값으로 양 axis에 적용한다. `SCALESIZE`와 동시에 사용할 수 없다.
- 최종 width×height는 공통 pixel 한도를 넘을 수 없고 routed raster query의 schema validation을 다시 통과해야 한다.
- GeoTIFF dimensions, ModelPixelScale과 ModelTiepoint는 원본 schema가 아니라 최종 subset query의 envelope와 dimensions에서 계산한다.

## 검증

- x/y subset과 SCALESIZE가 예상 envelope 및 20×10 query를 만드는 planner 회귀
- partial x subset과 SCALEFACTOR 0.5가 proportional 25×25 query를 만드는 회귀
- native bounds 이탈, duplicate axis, SCALESIZE/SCALEFACTOR 충돌 거부
- 실제 GeoTIFF data directory HTTP 요청에서 left-half subset을 1×1 sample로 조회하고 pixel scale, tiepoint와 값 round-trip 검증
- workspace format, all-target/all-feature Clippy `-D warnings`, 전체 단위·문서 시험과 Phase 0 gate 통과

## 남은 범위

slice subset, axis aliases/UCUM/quoted coordinates, scaling extension의 broader syntax, output/subsetting CRS와 reprojection, bilinear/cubic resampling, streaming response 및 기준 서버 차등은 미완료다.
