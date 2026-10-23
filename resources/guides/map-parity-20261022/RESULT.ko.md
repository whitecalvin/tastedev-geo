# 동일 샘플 WMS 지도·GetFeatureInfo 실서버 비교 — 2026-10-22

## 결론

**DIAGNOSED_LIVE_WMS_PARITY_GAPS**. 샘플 데이터가 다른 문제가 아니라 TASTEGEO의 WMS 조회·출력·렌더링 호환성 차이입니다. 현재 소스 기준 9f4c7fc89c1dd4b35089bc47e13f014b4651ef12; 실제 103 서버의 TASTEGEO0.2.21과 GeoServer2.27.1을 기존 연결·인증으로 읽기 전용 비교했습니다. 이 작업은 원인 확인이며 제품 소스 수정·운영 반영 완료가 아닙니다.

## 같은 입력인지 확인

- 양쪽 natural_earth.gpkg: 4,288,512바이트, SHA256 141750d37ba1d561eab77700e5d9da197f768ac296bf4b2bc01070071c286433.
- 양쪽 boundary_lines.sld: 2,242바이트, SHA256 0663f232202a8ebbd910cf0a8c83886c41ef7677e2c5bf38d8b71e78711b6f5a. 실제 기본 스타일도 양쪽 ne:boundary_lines입니다. 실선 제어용 line.sld도 원문이 같습니다.
- 실제 WFS 전체390피처: ID·형상 구조·업무 속성 일치. 좌표값39,718개 최대 차이 4.999975544706103e-9도는 GeoServer의 소수점8자리 직렬화와 일치합니다. Native가 추가로 내보낸 fid 속성은 비교에서 따로 구분했습니다.
- 사용자가 제시한 두 BBOX 각각에 같은 CRS3857·레이어·빈 기본 스타일·101×101·클릭50,50을 보냈습니다. 한반도 전체960×600과 실제 경계선 접합점(47.9781881,7.99708324도)도 동일 조건으로 추가했습니다.

## GetFeatureInfo 차이와 확인된 원인

사용자 두 지점은 양쪽 모두0개를 반환했습니다. 실제 경계선 접합점에서는 다음과 같습니다.

| 조건 | TASTEGEO | GeoServer |
| --- | --- | --- |
| BUFFER 미지정 | 275 하나 | boundary_lines.1 / .2 / .275 세 개 |
| BUFFER=0 | 275 하나 | 같은 세 개 |
| BUFFER=5 | 1 / 2 / 275 세 개 | 같은 세 개 |
| 실선 스타일 + BUFFER=0 | 275 하나 | 같은 세 개 |
| 실선 스타일 + BUFFER=5 | 같은 세 개 | 같은 세 개 |

TASTEGEO plan_feature_info는 BUFFER 기본값을0으로 두고, rendered_feature_hits가 버퍼 안의 실제 칠해진 픽셀만 검사합니다. GeoServer는 스타일 기반 자동 검색 범위와 기본 최소5픽셀을 적용합니다. 명시적0에서도 이 실서버는 자동 범위로 동작하며5를 명시하면 양쪽 대상 피처가 같습니다. 따라서 좌표축이나 데이터 변경이 원인이 아닙니다. [GeoServer 공식 buffer 설명](https://docs.geoserver.org/main/en/user/services/wms/vendor/#buffer).

같은3개를 반환하게 해도 Native ID는 숫자만이고 GeoServer는 boundary_lines 접두어를 붙입니다. Native는 fid·layer 속성을 추가하며 geometry_name을 생략하고 투영좌표를 출력하면서 crs:null로 직렬화합니다. GeoServer는 geometry_name:geom과 EPSG3857 CRS를 표시합니다. Native encode_feature_info_json의 raw feature.id·layer 삽입·고정 crs:null 코드와 일치하는 별도 응답 형식 호환성 결함입니다. 업무 속성의 값은 피처별로 같습니다.

소스 검토에서 Admin /api/tastegeo/map 중계 allowlist에 BUFFER가 없는 점도 확인했습니다. 현재 직접 서버의 BUFFER=5 제어 결과를 Admin이 그대로 전달한다고 보아서는 안 됩니다. 이는 로컬 소스 확인이며 로그인되지 않은 운영 브라우저를 통해 별도로 검증한 결과는 아닙니다.

## 지도 차이와 확인된 원인

| 같은 조건의 지도 | 흰 바탕에 합성한 실제 표시 차이 |
| --- | ---: |
| 사용자 TASTEGEO 쪽 BBOX,101×101 | 0픽셀(양쪽 모두 투명) |
| 사용자 GeoServer 쪽 BBOX,101×101 | 263픽셀 |
| 한반도 전체960×600 | 1,682픽셀 |
| 경계선 접합점101×101,기본 점선 | 365픽셀 |
| 같은 접합점,GeoServer 안티앨리어싱 끔 | 11픽셀 |

같은 점선에서 Native는 알파0/255 두 단계, GeoServer는179단계를 사용합니다. GeoServer 요청 옵션 FORMAT_OPTIONS=antialias:none로 설정을 변경하지 않고 끄면 양쪽 알파가0/255가 되고 차이가365→11로 줄어듭니다. 따라서 부드러운 가장자리의 부분 픽셀 커버리지를 처리하지 않는 Native 래스터 방식이 주요 차이로 확인됩니다. PNG 압축과 완전 투명 픽셀의 보이지 않는 RGB 차이는 표시 차이에서 제외했습니다. [GeoServer 안티앨리어싱 설명](https://docs.geoserver.org/main/en/user/services/wms/webadmin/).

안티앨리어싱을 꺼도 기본 점선11픽셀·실선54픽셀이 남습니다. 현재 Native는 점선/굵은 선의 픽셀 중심 거리 판정과, 얇은 실선의 정수 반올림·Bresenham 경로를 따로 사용합니다. 얇은 실선은 width-1/height-1 매핑, 점선은 width/height 매핑을 사용합니다. 이 장치 픽셀 배치와 선 끝·점선 판정의 잔여 차이는 추가 차등 수정 대상이며, 모든 잔여 픽셀을 한 원인으로 단정하거나 완전 픽셀 동등성을 인증하지 않습니다. GeoServer 기반 이식이라는 사실만으로 같은 렌더링 엔진을 사용하는 것은 아닙니다.

![동일 한반도 요청 지도: 왼쪽 TASTEGEO, 오른쪽 GeoServer](korea-side-by-side.png)

## 후속 수정 범위

1. Server에서 BUFFER 미지정·0의 자동 범위와 스타일 크기·최소 검색 범위를 GeoServer 동작에 맞추고 Admin 중계도 BUFFER를 전달합니다.
2. GetFeatureInfo의 피처 ID·geometry_name·CRS·속성 스키마를 맞춥니다. timestamps·JSON 키 순서·수치 출력 자릿수는 의미 비교와 구분합니다.
3. 렌더러의 안티앨리어싱·일관된 픽셀 좌표 변환·선 끝/이음·점선 위상을 같은 요청의 기준 이미지로 수정합니다. 기존 점선 구현 자체의 통과 근거를 GeoServer 이미지 동등성 합격으로 확대하지 않습니다.

추가 관찰: Native /rest/layers/ne%3Aboundary_lines.json은404, GeoServer는200입니다. /rest/workspaces/ne/layers/boundary_lines.json은 양쪽200이므로 샘플 누락이 아니라 별도의 REST 경로 호환성 차이입니다.

## 근거와 보존

live-comparison.json은 동일 요청과 원문응답/PNG 바이트, followup-complete.json은 전체WFS와 버퍼·스타일 제어, raster-isolation.json은 안티앨리어싱 제어입니다. analysis.json/raster-analysis.json은 의미·픽셀 비교값이며 provenance.json/provenance-after.json은 실제 프로세스의 데이터 파일 해시입니다. 샘플·SLD는 마지막 제어 전후에도 동일하며 운영 설정이나 데이터에는 쓰지 않았습니다. 기존 변경·다른 세션의 근거를 보존했습니다.

로그인 쿠키나 비밀 값을 반출하지 않고 원격 프로세스 메모리 안에서 기존 자격을 사용했습니다. 서버 호출은 GET뿐이며 원격 파일 생성·설정 변경·재시작·배포·설치·커밋/푸시는 하지 않았습니다. 로컬 새 파일은 제품 resources 아래에 저장했습니다. 제품 소스 변경이 없으므로 컴파일·전체 회귀·사용자 릴리스 원고 갱신은 수행하지 않았습니다. 검사 스크립트 구문, JSON 파싱, 원본 파일·증거 해시와 비교 단언만 확인합니다.
