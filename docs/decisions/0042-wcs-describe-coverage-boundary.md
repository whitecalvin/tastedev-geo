# ADR 0042: WCS DescribeCoverage publication boundary

## 상태

구현 및 수직 통합 검증

## 결정

- 실행 가능한 active raster route가 하나 이상 있을 때만 WCS 2.0.1 `DescribeCoverage`를 capabilities에 광고한다.
- `COVERAGEID`는 정확히 한 값만 허용하며 public coverage identifier와 일치해야 한다. 중복·누락·제어 문자는 안정 `InvalidParameterValue`, 미존재 identifier는 `NoSuchCoverage`로 반환한다.
- description은 저장소에서 검증된 CRS URI, native envelope, width/height로 bounded envelope와 rectified-grid 범위를 만든다. pixel-center origin, X/Y resolution과 north-up 음수 Y offset을 계산하고 geographic CRS에는 degree, projected CRS에는 metre unit을 사용한다. 경로나 저장소 내부 식별자는 노출하지 않는다.
- `GetCoverage`는 GeoTIFF 인코딩, subset/scale, 출력 한도와 차등 증거가 없으므로 계속 광고하지 않는다.

## 검증

- 빈 catalog에서는 DescribeCoverage를 광고하지 않고 active coverage가 있으면 광고하는 serializer 회귀
- 공개 coverage의 CRS, bounds, grid high, unit, pixel-center origin과 offset vector 직렬화 및 unknown/control-character identifier 거부 단위 시험
- 실제 GeoTIFF data directory에서 HTTP Capabilities와 DescribeCoverage 응답을 잇는 서버 수직 시험
- workspace format, all-target/all-feature Clippy `-D warnings`, 전체 단위·문서 시험과 Phase 0 gate 통과

## 남은 범위

range field 상세 metadata, 비정방·회전 grid와 전체 axis-order semantics, subset·scale, GeoTIFF/COG GetCoverage streaming, WCS 1.0 호환 및 기준 서버 XML 차등은 미완료다.
