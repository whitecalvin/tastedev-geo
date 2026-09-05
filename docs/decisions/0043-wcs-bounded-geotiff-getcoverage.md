# ADR 0043: bounded GeoTIFF WCS GetCoverage profile

## 상태

부분 프로파일 구현 및 수직 통합 검증

## 결정

- WCS 2.0.1 GetCoverage는 active raster route 중 EPSG CRS, 단일 band인 coverage의 전체 native extent 프로파일부터 활성화한다. datastore의 UInt8, UInt16, Int16, UInt32, Int32, Float32, Float64를 각각 동일한 TIFF scalar sample type으로 보존한다.
- 실행 가능한 coverage가 하나 이상 있을 때만 GetCoverage를 capabilities에 광고한다. 다른 sample layout은 존재 자체를 숨기지 않지만 요청 시 명시 `OperationNotSupported`로 거부한다.
- `COVERAGEID`는 단일 public identifier만 허용한다. FORMAT은 생략 또는 GeoTIFF MIME 두 형식만 허용한다.
- SUBSET, SCALESIZE, SCALEFACTOR, RANGESUBSET은 아직 구현되지 않았으며 조용히 무시하지 않고 명시적으로 거부한다.
- routed raster store의 native query는 공통 pixel/cancellation 한도를 적용한 `BoundedRasterStream`으로 소비한다. chunk는 범위·자료형·band·중복·완전성을 다시 검증한 뒤에만 조립한다.
- GeoTIFF는 native envelope에서 pixel scale/tiepoint를 계산하고 EPSG GeoKey를 기록한다. 예상 pixel buffer와 최종 encoded response 모두 output byte 한도를 통과해야 한다.

## 검증

- runtime flag가 꺼진 capabilities는 GetCoverage를 광고하지 않고 켜진 경우에만 광고하는 회귀
- 실제 data directory의 UInt8 GeoTIFF를 HTTP GetCoverage로 조회해 MIME, TIFF signature, dimensions와 sample `[0, 255]` round-trip 검증
- UInt16/Int16/UInt32/Int32/Float32/Float64 little-endian chunk를 typed TIFF로 변환한 뒤 decoder 값이 정확히 보존되는 회귀
- 지원하지 않는 subset 요청이 `OperationNotSupported`로 실패하는 HTTP 회귀
- workspace format, all-target/all-feature Clippy `-D warnings`, 전체 단위·문서 시험 및 Phase 0 gate 통과

## 남은 범위

RGB/RGBA 및 임의 multi-band layout, band range selection, subset·scale·reprojection, 압축/BigTIFF, 진정한 streaming encoder/HTTP body, COG output, cancellation 중 encoder 중단, 기준 GeoServer GeoTIFF metadata·값 차등 및 WCS 적합성 시험은 미완료다.
