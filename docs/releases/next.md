# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->
- 클러스터: 다른 서버가 먼저 바꿔서 거절된 변경은 어느 REST 든 409 로 답하고, 다른 서버에서 바꾼 레이어의 타일 캐시도 비웁니다. 「클러스터 설정 맞추기」 카드가 묶인 서버마다 판 · 마지막 확인을 보이고, 판이 섞였거나 응답이 끊긴 서버를 경고합니다.
- GeoServer 의 CSS · YSLD 스타일을 받습니다. data_dir 의 .css · .ysld · .yaml 스타일과 REST(application/vnd.geoserver.geocss+css · application/vnd.geoserver.ysld+yaml)로 보낸 스타일을 SLD 로 바꿔 저장하고 그립니다. CSS 는 GeoServer 처럼 겹치는 규칙을 합쳐 펼치고(@mode 'Flat' 도 받음), 그래픽 채우기 · z-index · 렌더링 변환은 빼고 이전 점검에 「손봐야」로 알립니다.
- ImageMosaic 의 시간 · 높이 차원: 모자이크 폴더의 indexer.properties · 정규식 파일로 조각마다 시간 · 높이를 파일 이름에서 읽어, WMS GetCapabilities 에 Dimension(time · elevation)을 알리고 GetMap · WCS 1.0 의 TIME · ELEVATION(값 · 목록 · 범위, 기본은 최신 시간 · 가장 낮은 높이)으로 그릴 조각을 고릅니다. 모자이크 저장소 URL 이 폴더 자체여도 받습니다.
