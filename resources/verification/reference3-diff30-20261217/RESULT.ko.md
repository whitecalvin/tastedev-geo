# GeoServer 차이 30개 재비교 — 2026-12-17

## 무엇을 했나

- 2026-11-02 비교(`../reference3-v034-current-20261102/current-results.json`, SHA-256 `00c05ca1…3f82`)의 요청 627개를 그대로 현재 TASTEGEO 에 다시 보냈다.
- GeoServer 3.1.0-SNAPSHOT(소스 43aad8a · WAR fbf8bbc9)의 응답은 그때 저장한 것을 다시 썼다. GeoServer 는 다시 띄우지 않았다.
- 정규화 규칙(HTTP 상태 · MIME · XML 뿌리 · 판 · 예외 코드와 위치)은 그때의 `measure-root.py` 와 같다. 문서 본문 전체의 동등성은 보지 않는다.
- 대상: 커밋 `2f056b30`(DescribeFeatureType 수정 `cde80545` 포함)의 개발판 `target/debug/tastegeo-server.exe`, SHA-256 `36958d8c…11ad`. 견본 자료 `packaging/sample-data` 를 작업 폴더에 복사해 썼고 끝난 뒤 지웠다.

## 결과

| | 11-02 (0.2.34) | 12-17 (현재) |
|---|---|---|
| 같음 | 597 | 601 |
| 다름 | 30 | 26 |

- 응답이 바뀐 조건은 4개뿐이며 모두 GeoServer 와 같아졌다: `alias-group-347` · `alias-group-348` 과 각각의 폼 전송판(`NAMESPACES=xmlns(ne,urn:wrong)` 인 DescribeFeatureType).
- 새로 달라진 조건은 없다.
- 남은 26개는 의도한 차이로 판정한 것과 같다: `/ows` 의 WMTS 16개, WCS 2.0.1 `ACCEPTFORMATS` 6개, GeoJSON `charset` 4개.

## 파일

- `rerun.py`: 다시 실행한 도구(SHA-256 `790ac8d4…00bf5`). 저장소 루트에서 `python rerun.py <서버 실행 파일>`.
- `results.json`: 조건별 현재 · 이전 TASTEGEO 결과와 GeoServer 결과(SHA-256 `fa268cbc…8663`).
- `server.log`: 시험 중 서버 기록.
