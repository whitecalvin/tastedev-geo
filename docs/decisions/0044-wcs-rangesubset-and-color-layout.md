# ADR 0044: WCS range subset and color layout boundary

## 상태

구현 및 typed round-trip 검증

## 결정

- `RANGESUBSET`은 정확히 하나의 KVP 값에서 comma로 구분된 published band 이름을 받는다. 이름은 schema와 정확히 일치해야 하며 빈 이름, 미존재 이름, 중복 band와 중복 KVP를 거부한다.
- 요청에 `RANGESUBSET`이 없으면 native band 순서를 사용하고, 있으면 요청 순서를 GeoTIFF sample 순서로 보존한다.
- 단일 band는 모든 datastore scalar type을 grayscale TIFF로 인코딩한다.
- 3/4 band는 동일 자료형일 때 RGB/RGBA로 인코딩한다. TIFF color type이 명확한 UInt8/UInt16/UInt32/Float32/Float64만 허용하며 signed RGB/RGBA, 2 band 및 기타 임의 band 수는 명시적으로 지원하지 않는다.
- backend의 band별 planar chunk는 pixel·요청 band 순서로 interleave한다. 모든 pixel/band sample의 범위, 중복, 완전성, 자료형과 output byte 한도를 검증한다.
- 전체 native layout이 직접 지원되지 않더라도 단일 band `RANGESUBSET`으로 실행 가능한 active EPSG coverage가 있으면 GetCoverage operation은 광고한다.

## 검증

- blue/green/red 요청 순서가 RGB TIFF의 interleaved sample 순서로 정확히 보존되는 round-trip
- `RANGESUBSET` 이름을 public schema band index로 변환하고 duplicate를 거부하는 parser 회귀
- 2-band layout 미지원 회귀와 기존 모든 scalar endian/value 회귀
- workspace format, all-target/all-feature Clippy `-D warnings`, 전체 단위·문서 시험 및 Phase 0 gate 통과

## 남은 범위

임의 multi-band TIFF extra samples, signed color layout, WCS range component 문법 전체, range metadata 직렬화, spatial subset·scale·reprojection, response streaming과 기준 서버 차등은 미완료다.
