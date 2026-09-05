# ADR 0048: WMTS layer revision isolation across catalog reloads

## 상태

승인

## 결정

- 각 WMTS layer는 자신의 layer, resource, store와 default style 계약을 deterministic JSON으로 직렬화한 SHA-256 revision을 가진다. digest만 내부 cache-key dimension에 포함하며 원본 설정이나 비밀 참조 값은 로그·응답에 노출하지 않는다.
- data_dir reload는 새 handler를 완전히 구축한 뒤 이전/새 계약이 다른 layer의 합집합을 계산한다. 해당 layer cache를 blocking filesystem 작업으로 제거한 뒤에만 새 handler/catalog generation을 원자 게시한다.
- invalidation 실패는 안정 오류로 처리하며 새 snapshot을 게시하지 않는다. 동일 계약 layer는 기존 revision과 cache를 유지한다.

## 동시성 근거

이전 snapshot 요청이 invalidation 뒤 늦게 타일을 게시해도 이전 revision 키에만 기록된다. 새 snapshot은 새 revision만 조회하므로 오래된 바이트를 hit할 수 없다. 새 snapshot은 invalidation 완료 후에 게시되므로 해당 layer의 최초 요청이 정상적으로 재생성한다.

## 검증과 제한

회귀 시험은 동일 catalog의 revision 안정성, style source 변경의 revision 변화와 정확한 affected-layer 선정을 확인한다. 기존 실제 GeoTIFF 수직 시험은 revision이 포함된 miss-render-publish-hit 및 reload handler 동작을 검증한다. 서버 기본 시험 39개가 통과했고 환경 의존 2개는 제외 상태다.

이 결정은 catalog/data_dir 계약 변경만 다룬다. PostGIS 행 변경, 외부 파일 교체 등 backend 데이터 변경 notification, metatile, 여러 프로세스·노드의 조정, eviction policy와 분산 캐시는 미완료다.
