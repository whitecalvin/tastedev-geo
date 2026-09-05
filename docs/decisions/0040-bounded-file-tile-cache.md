# ADR 0040: bounded checksum-verified file tile cache

## 상태

구현 및 단위 검증

## 결정

- 렌더링 결과를 바꾸는 layer, style, tile matrix set/matrix, row/column, format 및 정렬된 dimension 전체를 길이 구분된 SHA-256 key에 포함한다.
- 외부 입력은 digest 기반 디렉터리와 파일명으로만 변환해 경로 조작을 차단한다. layer 단위 별도 digest 디렉터리를 사용해 다른 layer를 건드리지 않고 무효화한다.
- entry는 magic, bounded payload length, SHA-256 checksum과 payload로 구성한다. 잘림·checksum 불일치는 miss로 처리하고 손상 entry를 제거해 재생성을 허용한다.
- payload와 cache 전체 byte quota를 모두 적용한다. quota 초과 시 기존 entry를 임의 축출하지 않고 안정 오류로 거부한다.
- immutable tile entry는 같은 key의 유효 entry가 있으면 유지한다. 임시 파일을 sync한 뒤 최종 경로가 비어 있을 때만 게시하고, 동시 writer가 먼저 게시한 경우 그 entry를 검증해 사용한다.
- Unix에서는 게시·무효화 뒤 parent directory까지 sync한다. Windows 표준 라이브러리에는 동등한 directory fsync가 없어 file sync와 rename 경계만 보장하며 이 차이를 미완료 운영 항목으로 유지한다.

## 검증

- field 경계 collision 방지, dimension 결정성, row 변경 분리
- tile round trip, per-tile quota, layer-scoped invalidation
- 잘린 entry 제거와 재생성
- control character 및 과도한 dimension 거부

## 남은 범위

WMTS GetTile 실행 연결, metatile 절단, 동시 miss stampede 조정, LRU/운영 quota 정책, multi-process/distributed cache와 장애 주입은 아직 완료되지 않았다.
