# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->
- 빗금 · 무늬 채우기(GraphicFill)와 선을 따라 찍는 기호(GraphicStroke)를 그립니다. CSS · YSLD 의 기호 채우기도 받습니다.
- 지도에서 선 굵기(stroke-width)를 지키고, 채우기 · 외곽선이 없는 스타일은 GeoServer 처럼 그리지 않습니다.
- ImageMosaic 의 시간 · 높이를 색인 shapefile 에서도 읽고, WMTS 타일 · GetFeatureInfo 에도 TIME · ELEVATION 을 적용합니다.
- 시간 · 높이가 있는 레이어는 관리 콘솔의 레이어 지도와 지도 미리보기에서 그릴 시간 · 높이를 고를 수 있습니다.
- WPS 에 레이어를 읽는 vec:Count · vec:Bounds · vec:CollectGeometries 를 더했고, 기하 입력으로 GML 도 받습니다.
- WorldImage 커버리지 저장소가 PNG · TIFF 에 더해 JPEG(.jpg · .jgw)도 엽니다.
- 관리 콘솔 탭을 오른쪽 클릭하면 다른 탭 · 오른쪽 · 왼쪽 · 저장된 탭 · 모두 닫기와 탭 고정을 고를 수 있습니다.
- WFS 가 Shapefile(SHAPE-ZIP) · KML · GeoPackage 로도 피처를 내고, 관리 콘솔 레이어 화면에서 형식을 골라 내려받습니다.
- PostGIS 저장소에 SQL 뷰(가상 테이블) 레이어를 만들 수 있고, 요청의 VIEWPARAMS 로 %이름% 값을 바꿔 넣습니다(검사식으로 확인).
- 스타일의 렌더링 변환 중 열지도(vec:Heatmap)와 점 겹침(vec:PointStacker)을 그립니다. 다른 변환은 원본을 그리지 않고 오류로 알립니다.
- WPS 에 vec:Query(속성 · CQL 필터) · vec:Clip · vec:BufferFeatureCollection 을 더했고, 피처 묶음은 GeoJSON 으로 냅니다.
- OGC API – Features(/ogc/features/v1)로 컬렉션 · 피처를 내고 쪽 나누기 · bbox · CQL2 필터를 받습니다. WFS BBOX 는 다른 좌표계도 받습니다.
