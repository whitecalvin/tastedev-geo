# GeoServer 샘플 지도 렌더링 수정·재검증 — 2026-10-22

**RENDER_IMPROVED_PARITY_OPEN** — 정상 응답과 개선을 검증했으며, 전체 픽셀 동등성은 아직 미완료입니다.

현재 소스: 0.2.22, main `59f9b1f` + 미커밋 변경. 시작 기준은 `9f4c7fc`이며 작업 도중 다른 세션이 만든 0.2.22 준비 커밋을 보존했습니다. 이 세션은 커밋·푸시·운영 반영·패키지 생성·설치 시험을 하지 않았습니다.

## 확인된 원인과 수정

- 원본 셀 창을 먼저 읽도록 수정하여 목적 크기로 축소한 뒤 다시 재투영하던 중복 최근접 선택을 제거했습니다.
- 정수 좌표로 반올림하던 채움·점 표시를 연속 좌표와 범위가 제한된 안티앨리어싱으로 처리합니다. 선 접합·닫힌 경로의 시작점·겹치는 하위 샘플을 보존하고 GeoTools의 안티앨리어싱 선 폭 +0.5픽셀 규칙을 적용합니다.
- 화면 밖 긴 대각선의 빈 경계 상자에서 불필요하게 64개 샘플을 검사하던 작업을 보수적 거리 검사로 줄였습니다. 선의 모든 하위 샘플·세 캡 형식이 그대로 유지되는 회귀 검사와 실제 ne:world PNG를 확인했습니다. 렌더링 한도를 무작정 늘리지 않았습니다.
- SLD Recode 색상·조건부 크기·legendOnly와 중첩된 라벨 함수·속성·리터럴 순서를 보존합니다. 알 수 없는 함수·과도한 재귀·길이는 거부합니다.
- DejaVu 네 글꼴을 출처·라이선스와 함께 포함하고 크기·굵기·앵커·변위·halo·충돌·폴리곤 적합도를 적용했습니다. 가장 큰 폴리곤의 내부 중심을 우선하고 실제 글자 경계를 정렬에 사용합니다. 모든 언어의 글리프나 GeoServer 전체 라벨 배치 동등성을 인증하는 것은 아닙니다.
- GeoTools 팔레트의 예약 색상과 구간별 양자화를 반영했습니다. DEM의 원본 격자 64픽셀 기준 행은 RGB·알파가 일치합니다. 이것이 전체 DEM 재투영 동등성을 뜻하지는 않습니다.
- 카탈로그의 OutputTransparentColor를 보존하여 mosaic의 검정 배경을 투명하게 처리합니다. InputTransparentColor의 타일 내부 합성 전체를 인증하지 않습니다.
- nativeFormat=WorldImage를 별도로 보존하고 형식에 맞는 축별 원본 읽기 간격·ROI 합집합 재투영 격자·단정도 스캔 누적을 적용합니다. 레이어 이름이나 특정 BBOX에 맞춘 보정값은 넣지 않았습니다.

## Img_Sample 원본 RGB와 실제 서버 비교

GeoServer의 `coverages/img_sample/usa.jpeg`를 읽기 전용으로 확인했습니다. 원본 JPEG, 로컬 TIFF, GeoServer WCS 원본 격자 응답의 983×598 = 587,834 픽셀 RGB가 모두 일치합니다. 입력 이미지 차이는 원인이 아닙니다. 원본 JPEG와 양쪽 파일·디코딩 RGB 해시는 [원본 근거](original-rgb-final.json)에 있습니다.

WorldImage의 정확한 읽기 해상도 → 축별 정수 간격 → ROI/출력 범위 합집합의 적응 격자 → 최근접 셀 선택을 대조했습니다. 원래 320×240 EPSG:3857 및 추가 EPSG:4326 요청은 RGB·알파가 전부 일치합니다. 추가 640×480 요청에는 아래에 명시한 차이가 남습니다. 이는 동일성 합격으로 처리하지 않았습니다.

|추가 검증|크기|RGBA 차이 픽셀|재사용|
|---|---|---:|---|
|Img-original|320×240|0|False|
|Img-extra-0|320×240|0|True|
|Img-extra-1|640×480|271|True|
|DEM-palette|64×1|0|True|

추가 영상 요청은 이후 벡터 라벨 경계만 바뀌고 래스터 읽기·격자·팔레트·원본 해시가 같아 유효 응답을 재사용했습니다. 기본 33개 요청은 마지막 실행 파일로 다시 확인했습니다.

## 지도 33개 비교

동일한 BBOX·레이어·스타일·크기·CRS의 보존된 GeoServer 응답과 최종 격리 Native 서버를 비교했습니다. 모든 응답이 PNG입니다. 4개가 정확히 일치하고 29개에는 픽셀 차이가 남습니다. 완전히 투명한 픽셀의 숨은 RGB만 제외하며, 알파가 0이 아닌 픽셀의 원시 RGB와 알파를 별도로 엄격 비교합니다. 흰 배경 합성 RGB 차이와 MAE도 따로 기록합니다. MAE는 변화의 크기를 설명하는 지표이며 합격 허용오차로 사용하지 않았습니다.

|요청|흰 배경 RGB 차이 전→후|가시 원시 RGB 차이 후|알파 차이 후|RGB MAE 전→후|
|---|---:|---:|---:|---:|
|ne:coastlines|10,610 → 10,898|9,125|11,347|2.9012 → 0.9280|
|ne:countries|19,302 → 7,326|5,978|7,686|11.5153 → 0.2343|
|ne:disputed_areas|572 → 406|402|535|0.1252 → 0.0154|
|ne:populated_places|117 → 109|73|111|0.0690 → 0.0040|
|ne:world|42,891 → 13,829|28,870|13,508|30.4835 → 1.1388|
|nurc:Arc_Sample|65,998 → 2,108|2,108|0|2.4281 → 0.2279|
|nurc:Img_Sample|64,691 → 0|0|0|9.3131 → 0.0000|
|nurc:Pk50095|6,653 → 489|489|50|8.7557 → 0.6292|
|nurc:mosaic|24,876 → 0|0|0|21.4894 → 0.0000|
|sf:archsites|700 → 394|48|394|0.7760 → 0.0238|
|sf:bugsites|4,303 → 3,114|1,207|2,977|9.3388 → 0.4028|
|sf:restricted|1,994 → 1,272|1,040|1,137|0.8863 → 0.0676|
|sf:roads|14,413 → 8,969|6,743|9,014|7.0685 → 0.7751|
|sf:sfdem|64,688 → 37,241|37,241|195|1.3809 → 1.2138|
|sf:streams|11,864 → 7,782|5,537|7,767|7.0891 → 0.6743|
|spearfish|61,762 → 39,025|38,808|1,104|14.9079 → 1.9983|
|tasmania|7,055 → 5,139|4,037|1,613|3.6093 → 0.2496|
|tiger-ny|12,730 → 6,028|6,028|0|8.9571 → 0.2898|
|tiger:giant_polygon|559 → 0|0|0|0.2475 → 0.0000|
|tiger:poi|620 → 620|542|850|1.2551 → 0.7180|
|tiger:poly_landmarks|13,850 → 6,266|6,369|3,484|16.3999 → 0.4996|
|tiger:tiger_roads|8,103 → 3,579|2,664|3,466|1.8433 → 0.1734|
|topp:states|13,173 → 12,794|12,206|11,744|14.5892 → 4.1128|
|topp:tasmania_cities|58 → 46|19|44|0.1218 → 0.0051|
|topp:tasmania_roads|3,685 → 2,280|1,774|2,383|1.5569 → 0.0702|
|topp:tasmania_state_boundaries|3,940 → 2,878|1,759|1,624|2.4656 → 0.1506|
|topp:tasmania_water_bodies|3,158 → 2,207|1,247|1,282|1.8794 → 0.0933|
|user-tastegeo-position-map|0 → 0|0|0|0.0000 → 0.0000|
|user-geoserver-position-map|305 → 286|268|295|0.8440 → 0.9002|
|korea-overview-map|1,958 → 1,361|1,443|1,568|0.0544 → 0.0295|
|reference-feature-positive-control-map|399 → 297|294|347|0.4542 → 0.1089|
|map-default|399 → 297|294|347|0.4542 → 0.1089|
|map-line|459 → 299|7|299|1.5036 → 0.0588|

[각 요청·PNG 원문](map-responses.json) · [정량 분석](analysis.json) · [비교 그림 1](maps-1.png) · [2](maps-2.png) · [3](maps-3.png) · [4](maps-4.png)

## 남은 차이와 재개 기준

- sf:sfdem 및 spearfish: 원본 수치·팔레트 기준 행은 맞지만, 전체 지도에서는 원본/overview 읽기와 재투영 격자 선택이 추가 대조 대상입니다. 다른 샘플과 같은 RGB라는 이유만으로 임의의 간격이나 팔레트를 강제하지 않았습니다.
- Img_Sample 640×480: 한 열의 잔여 차이를 보존했습니다. JAI 단정도 누적과 경계 반올림의 세부 조건을 더 확인해야 합니다. 원래 요청이 일치한다는 이유로 이 추가 해상도를 통과로 기록하지 않습니다.
- 라벨: 잘라진 폴리곤의 대표점·GeoTools 내부점 샘플링·충돌 우선순위·글리프/배치가 추가 대조 대상입니다. 지원하지 않는 모든 vendor option이 구현됐다고 주장하지 않습니다.
- 선·채움: 8×8 샘플과 Java2D의 가장자리 커버리지·양자화·합성 차이를 분리해야 합니다. 남은 차이를 전부 안티앨리어싱 탓으로 확정하지 않았습니다.
- user-geoserver-position-map은 RGB 차이 픽셀 수는 감소했지만 MAE가 이전보다 늘었습니다. 이를 성공으로 숨기지 않고 표에 그대로 남겼습니다.

## 검증과 보존

Debug 고유 1,041 PASS / 28 ignored, Release 고유 1,041 PASS / 28 ignored. 이전 전체 Debug 성공과 Release의 성공한 구성요소를 재사용하고, 변경된 렌더러·스타일·카탈로그·WMS·Server 및 미실행 단계만 이어서 실행했습니다. 마지막 글자 경계 수정은 관련 Debug/Release 글꼴 검사로 다시 확인했습니다. 전체 Clippy(all targets, -D warnings)와 최종 Release 서버 빌드가 성공했습니다. [테스트별 근거](gates-final.json).

GetFeatureInfo 60개 의미 비교는 속성 조회 경로가 바뀌지 않아 이전 유효 응답을 재사용했습니다. GeoServer 자체의 4개 투영 예외는 성공 수에서 제외합니다. 원본과 격리 복사본 242파일의 SHA가 시작·종료 모두 같습니다. 운영 서버에서는 GET·원본 해시/샘플 읽기만 했고 설정·서비스·카탈로그·데이터를 바꾸지 않았습니다. Admin 소스·운영 브라우저·배포·설치·PostGIS 쓰기 검증을 새로 통과했다고 주장하지 않습니다.

[입력·실행 파일·샘플 해시](input-manifest.json) · [현재 체크포인트](checkpoint.json). 상세 실행 로그·공식 소스 관찰·중간 실패와 재개 기록은 제품 내부 `resources/verification/render-parity-20261022`에 보존했습니다.

## 대조한 공식 구현

- [GeoTools WorldImageReader](https://github.com/geotools/geotools/blob/33.1/modules/plugin/image/src/main/java/org/geotools/gce/image/WorldImageReader.java)
- [ReadResolutionCalculator](https://github.com/geotools/geotools/blob/33.1/modules/library/coverage/src/main/java/org/geotools/coverage/grid/io/ReadResolutionCalculator.java)
- [WarpBuilder](https://github.com/geotools/geotools/blob/33.1/modules/library/referencing/src/main/java/org/geotools/referencing/operation/transform/WarpBuilder.java)
- [ImageWorker](https://github.com/geotools/geotools/blob/33.1/modules/library/coverage/src/main/java/org/geotools/image/ImageWorker.java)
- [StyledShapePainter](https://github.com/geotools/geotools/blob/33.1/modules/library/render/src/main/java/org/geotools/renderer/lite/StyledShapePainter.java)
- [LabelCacheImpl](https://github.com/geotools/geotools/blob/33.1/modules/library/render/src/main/java/org/geotools/renderer/label/LabelCacheImpl.java)
- [LineInfo](https://github.com/geotools/geotools/blob/33.1/modules/library/render/src/main/java/org/geotools/renderer/label/LineInfo.java)

공식 소스는 계산 계약을 확인하는 데 사용했으며, 실제 합격 여부는 저장된 서버 응답·픽셀 비교·현재 소스 테스트로 구분했습니다.
