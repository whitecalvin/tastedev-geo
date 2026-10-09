# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->
- 래스터에서 등고선(ras:Contour)을 만들어 선 · 라벨 규칙으로 그립니다(levels · interval).
- 관리 콘솔에서 SQL 뷰를 저장 전에 미리 실행해 컬럼과 처음 10행을 봅니다. REST XML 로도 SQL 뷰를 만듭니다.
- OGC API – Tiles(/ogc/tiles/v1, MVT · PNG)와 Styles(/ogc/styles/v1, SLD)를 제공하고, 관리 콘솔에 「OGC API」 화면을 더했습니다.
- 열지도 · 점 겹침 레이어를 지도에서 누르면 밀도 값과 겹친 개수(count)를 보여 줍니다.
- WMS 지도를 KML(Google Earth 이미지 겹침)로 내보내고, 요청의 ENV 값으로 스타일의 env() 를 바꿉니다.
