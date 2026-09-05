# ADR 0064: Live REST catalog and OWS handler transaction

## 상태

승인 — core REST catalog mutation profile

## 결정

- workspace, namespace, vector/raster store, feature type, coverage, layer, style와 layer group의 REST mutation은 active runtime을 직접 변경하지 않는다. 동일한 기존 validation API를 격리 staging runtime에 적용해 후보 catalog를 만든다.
- staging은 시작 generation, configured catalog와 네 OGC service settings를 하나의 후보로 캡처한다. catalog mutation은 process-local async gate로 직렬화하되 OWS reader는 기존 immutable handler를 계속 사용한다.
- 후보 catalog에서 backend capability를 다시 discovery하고 WMS/WFS/WMTS/WCS composite handler 전체를 build한다. unavailable store는 configured REST catalog에는 보존하지만 active handler graph와 Capabilities에는 광고하지 않는다.
- build가 완료되면 시작 generation을 다시 확인한다. service settings 변경 등으로 generation이 달라졌으면 후보를 폐기한다.
- generation이 같을 때 durable document를 먼저 원자 저장하고, 성공한 경우에만 handler와 configured catalog를 같은 write lock에서 교체하고 generation을 한 번 증가시킨다. build, 경쟁 검사 또는 persistence 실패는 기존 세 요소를 모두 보존한다.
- tile cache key는 catalog contract revision을 포함하므로 이전 handler의 지연 결과가 새 graph에서 hit되지 않는다. 별도 정리 invalidation은 source reload 경로와 후속 운영 cleanup에서 수행한다.

## 검증

실제 GeoTIFF configured catalog에서 초기 WCS Capabilities가 coverage를 광고함을 확인한 뒤, staged recursive layer deletion을 적용하고 같은 reloadable runtime의 다음 Capabilities에서 coverage가 즉시 제거됨을 검증한다. 1-byte durable limit로 commit을 실패시켜 generation과 live catalog가 유지되는 것도 검증한다. 전체 기존 REST CRUD 회귀는 builder 미구성 process-local test profile과 함께 유지한다.

## 제한

현재 공개 HTTP 수직 회귀는 기존 CRUD 계약과 내부 live graph 수직 회귀의 조합이다. 인증된 기준 GeoServer와의 live CRUD differential, backend connection 지연 중 취소/timeout, 다중 프로세스 writer coordination과 cache 파일 즉시 정리는 후속 증거가 필요하다.
