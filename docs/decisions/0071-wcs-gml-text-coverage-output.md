# ADR 0071: WCS GML 및 text coverage 출력 계약

## 상태

승인 — 실행 경로·상한·기준 서버 형식 및 고정 크기 샘플 차등 검증 완료

## 결정

- WCS 2.0.1 `GetCoverage`는 기존 두 GeoTIFF media type 외에 `application/gml+xml`과 `text/plain`을 실행하고 Capabilities에 광고한다.
- 두 형식은 GeoTIFF와 동일한 coverage lookup, range subset, spatial subset, scaling, interpolation, output CRS, pixel ceiling, cancellation 및 typed sample assembly를 재사용한다.
- GML 출력은 bounded `RectifiedGridCoverage`로 envelope, grid limits, origin, offset vectors, SWE range fields, grid function 및 typed `tupleList`를 제공한다. XML text와 band name은 escape하며 DTD/entity를 생성하지 않는다.
- text 출력은 CRS, bounds, grid extent, affine transform과 band별 typed samples를 제공한다. 각 행 뒤에 누적 byte ceiling을 검사한다.
- 두 형식은 응답을 메모리에 구성하지만 기존 `max_output_bytes`보다 커질 수 없으며, 원본 sample assembly도 동일 ceiling 아래에 있다. GeoTIFF의 anonymous-file/cancellation-aware streaming 계약은 변경하지 않는다.
- KVP `SCALESIZE`와 `SCALEAXES`는 `x/y`와 표준 grid axis `i/j`를 모두 수용하며, 쉼표로 묶은 두 axis와 반복 KVP를 동일하게 bounded parsing한다. 중복·누락 axis 및 잘못된 크기/계수는 계속 fail-closed한다.
- 기준 서버가 광고하는 `image/png`와 `image/jpeg`는 configured RGB 및 scalar coverage 모두 실제 실행 시 내부 writer 누락으로 HTTP 500을 반환했다. 후보는 실행할 수 없는 형식을 광고하지 않고 안정적인 FORMAT 오류로 거부한다.

## 검증

- configured reference에서 RGB/scalar 각각 GML/text가 HTTP 200과 요청 media type으로 실행됨을 비식별 캡처했다.
- 동일 8×8 요청의 후보 RGB/scalar GML/text 4건도 HTTP 200과 media type이 일치한다. grid extent는 모두 8×8이다.
- GeoTools `ScaleToSize`의 inverse affine warp와 overview-aligned virtual grid 범위를 별도 `NearestWarp` 정책으로 모델링했다. 일반 nearest 및 factor scaling의 overview 정책은 바꾸지 않으며 정수 근접 좌표는 부동소수점 오차로 다음 pixel로 넘어가지 않게 안정화한다.
- RGB와 scalar 8×8 text sample은 기준과 전 행 exact다. 전용 게이트는 실행·media type·필수 구조 4/4와 fixed-size sample parity를 모두 PASS로 판정한다.
- 기존 GeoTIFF live differential 6건은 총 sample·공간 metadata를 exact/numeric tolerance로 다시 비교해 모두 통과했다.
- server integration은 GML root/grid/tuple과 text grid/band/sample, Capabilities 네 format, i/j comma scaling을 고정한다.

## 제한

GML의 GeoServer별 식별자·whitespace·range metadata 완전 동일성, text WKT/문구 완전 동일성, constant-memory GML/text scanline writer, PNG/JPEG coverage writer는 미완료다. 기준 서버에서 실패하는 PNG/JPEG는 실행 가능성이 확인되기 전까지 지원하지 않는다.
