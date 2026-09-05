# ADR 0047: WMTS process-local single-flight cache misses

## 상태

승인

## 결정

- WMTS GetTile은 파일 캐시의 최초 miss 뒤 canonical `TileKey`별 process-local async mutex를 획득한다.
- mutex를 획득한 요청은 캐시를 다시 읽는다. 선행 요청이 이미 게시했다면 렌더러를 호출하지 않고 그 결과를 반환한다.
- 재확인도 miss인 한 요청만 공용 WMS 렌더러를 실행하고 checksum 검증 파일 캐시에 원자 게시한다. mutex guard는 성공, 오류 또는 취소 경로에서 범위 기반으로 해제된다.
- registry는 weak reference만 보존하고 다음 lookup마다 소유자가 없는 entry를 제거한다. 서로 다른 tile key는 서로 다른 mutex를 사용한다.

## 근거와 검증

기존 HTTP 수직 시험은 miss-render-publish 뒤 byte-identical hit를 검증한다. 별도 동시성 회귀는 barrier로 시작한 16개 동일 키 작업에서 render 임계구역이 한 번만 실행됨을 확인하고, 서로 다른 키가 같은 mutex를 공유하지 않음을 확인한다. 서버 crate의 all-feature clippy `-D warnings`와 기본 시험 38개가 통과했으며 환경 의존 시험 2개는 제외 상태를 유지한다.

## 제한

이 결정은 단일 Rust 프로세스의 동일 키 miss만 병합한다. 여러 프로세스·노드 간 lease/lock, 분산 캐시, metatile, eviction policy, catalog/style 변경 자동 무효화 및 장애 주입 증거는 별도 미완료 범위다. 이 증거를 전체 GeoWebCache 동등성이나 Phase 4 완료로 확대 해석하지 않는다.
