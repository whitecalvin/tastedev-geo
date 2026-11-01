# GeoTIFF·COG 검토 및 지리참조 결함 수정

## GeoTIFF·COG 계약 검토와 PixelIsPoint 수정 — 2026-11-01

**ASSESS-STORE-003 · SCOPED_GEOTIFF_ANCHOR_DEV_VERIFIED**. 기준 커밋441bb28/0.2.32의 미커밋 후보이며 새 Native38a1ac1c를 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9와 대조했습니다. 원본 Java7파일·Rust·REST/OWS·Admin·검증/미검증 범위를9계약 묶음으로 연결했습니다. STORE-003 전체는 부분 구현입니다.

확인한 제품 결함은 PixelIsPoint의 sample-centre tiepoint를 cell-edge 경계로 바꾸지 않아 발생한 반 픽셀 지리참조 오류입니다. 기본/PixelIsArea를 유지하고 Point를 보정했으며, 0이 아닌 raster tiepoint와 동등한 Area/Point 데이터의 nearest/bilinear/grid 값도 검증했습니다. 실제 HTTP에서 Point32×24의576픽셀 차이가0, 값 조회 불일치5조건이0, WCS2 유효 경계 불일치2조건이0이 됐습니다. 지도 RGB/알파8쌍·GFI 값24쌍·WCS2 원시 값8쌍/경계8쌍은 일치했으며, 변경 없는 기준 응답40개를 바이트/입력 해시 확인 후 재사용했습니다. 전체 PNG/XML/TIFF 메타데이터 바이트 동등성 주장은 아닙니다.

변경 구성 요소 GeoTIFF Debug18/Release18·Clippy와 Server Release 개발 빌드가 통과했습니다. 최초 Debug14성공을 유지하고 loopback 제한 실패2건만 권한 환경에서 재검사한 뒤 미실행 통합/문서 검사부터 이어갔습니다. 변경 없는 Admin380/린트/빌드는 실제 입력·산출물 해시로 재사용했고 새 브라우저 인수로 승격하지 않았습니다. 새 전체 Native 공통 검증은 별도이며 이전 후보 receipt를 새 후보에 맞춰 해시만 바꾸지 않았습니다.

COG는 HTTPS/public-DNS/redirect/proxy 제한과 기존 실제 범위 디코드 검사를 유지했지만 전체 호환이 아닙니다. 현재 선택한 전체 이미지/overview를 읽은 뒤 창을 자르며, 진정한 원본 window I/O와 범위 간 entity identity 고정은 미완료입니다. 고정 런타임에는 ImageIO COG JAR만 있고 community CogSettings/입력 변환기는 없어 설정·인증·클라우드 계약은 실행 비교하지 않았습니다. 넓은 GeoTIFF 메타데이터/CRS/NoData/압축·보간, COG 원본 일관성/설정, 실제 Admin 업무와 원본 생명주기를 명시적 백로그로 남겼습니다. WCS1.0 adapter/식별자 진단도 성공으로 계산하지 않았습니다.

호환성 표는 생성기와 고정 커밋 POM/REST 입력에서 재생성했습니다.221개 ID와 core97/extension57/future67을 유지하고 미해결 버전 placeholder를 동일한3.1.0-SNAPSHOT으로 해소했습니다. 기존 생성기의 canonical tastegeo- crate 접두사와 로드맵 단계 판정 불일치를 수정해 Python회귀21건을 통과했습니다.25언어 사용자 변경 사항을 추가하고 이전 노트를 보존했습니다.

과거 정본1202개·원본/샘플242·초안/복구 키·기존 변경과 이전 실행파일을 보존했습니다. 기존 샘플 TIFF29개는 Point 타입이 아니지만 이를 과거 지도 전체 재검증으로 계산하지 않습니다. 모든 소유 Native2개·GeoServer를 종료했으며 PostGIS/운영 서버는 실행·변경하지 않았습니다. 새 소스 후보의 다음 게이트는 A-REFERENCE3-REVALIDATION입니다. A단계/전체 제품/공식 QA는 미완료이며 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/store003-20261101/{RESULT.ko.md,contract-map.json,assess-store-003-review.json,summary.json,differential-analysis.json,checkpoint.json}.

## 판정 범위

- GeoTIFF의 Point/Area scale·tiepoint 프로파일만 새 후보에서 검증 완료입니다. 회전/affine, 사용자 CRS, 미정의 RasterType, 넓은 밴드/NoData/압축·보간은 남아 있습니다.
- 공개 API는 동일 파일의 WMS1.1.1와 WCS2.0.1을 실제 실행했습니다. 네 저장소의 발행은 기준 서버에서 수행하고 Native는 같은 카탈로그·파일 사본을 사용했습니다. Native 발행 마법사/실제 Admin 전체 흐름을 실행한 것으로 보고하지 않습니다.
- GeoServer WCS1.0 adapter 부재와 Native coverage 식별자 차이 진단은 별도 원시 응답으로 보존했습니다. WCS2 수치/유효 경계 일치로 레거시 또는 전체 TIFF 메타데이터를 인정하지 않습니다.
- 기준의 정수 TIFF GDAL_NODATA 문자열을 tifffile이 경고하는 경우도 원문을 보존했습니다. 원시 값과 유효 경계 판정만 통과했으며 완전한 태그 동등성은 아닙니다.
- [OGC GeoTIFF1.1](https://docs.ogc.org/is/19-008r4/19-008r4.html)의 point-centre/cell-edge 해석과 실제 GeoServer 경계를 함께 사용했습니다.
