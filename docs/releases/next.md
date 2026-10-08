# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->
- 빗금 · 무늬 채우기(GraphicFill)와 선을 따라 찍는 기호(GraphicStroke)를 그립니다. CSS · YSLD 의 기호 채우기도 받습니다.
- 지도에서 선 굵기(stroke-width)를 지키고, 채우기 · 외곽선이 없는 스타일은 GeoServer 처럼 그리지 않습니다.
- ImageMosaic 의 시간 · 높이를 색인 shapefile 에서도 읽고, WMTS 타일 · GetFeatureInfo 에도 TIME · ELEVATION 을 적용합니다.
