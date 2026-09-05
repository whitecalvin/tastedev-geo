# ADR 0038: source catalog과 active catalog 진단 경계

## 상태

구현 및 실제 data_dir 검증

## 결정

- bootstrap 결과는 source catalog와 실제 backend assembly를 통과한 active catalog의 비식별 count를 함께 제공한다.
- `catalog-diagnostics`와 `analyze-active-catalog.ps1`은 workspace/store/resource/layer count 및 안정 issue code별 count만 출력한다. 이름, 상대 경로, 파일 URL, 연결 문자열은 출력하거나 report에 기록하지 않는다.
- Shapefile/GeoPackage importer는 `datastore.xml`의 allowlisted `url` entry를 읽고 `file:data/...`만 data_dir 내부 canonical path로 해석한다. traversal, 외부 경로, 비-file scheme과 존재하지 않는 대상은 활성화하지 않는다.
- URL이 안전하게 해석되지 않아도 구성된 store/resource는 source inventory에 유지하고 stable issue를 추가한다. backend assembly가 실패한 항목은 active capabilities에서 계속 제외한다.

## 실제 관찰

- source: workspace 5, store 8, resource/layer 22
- active: store/resource/layer 3
- 파일 store URL 네 개는 현재 data_dir 기준 대상이 없고 하나는 URL이 없다. 이는 환경 차이이며 임의 경로 추측이나 외부 파일 접근으로 우회하지 않는다.

초기 진단의 resource/layer 19와 active 1은 복합 `featuretype.xml` 아래의 중첩 `name`을 루트 이름에 이어 붙이던 importer 결함의 영향이었다. 루트 직계 필드만 추출하도록 수정한 뒤 위의 22/3으로 재관찰했으며, 이름이나 경로는 진단에 노출하지 않았다. 따라서 WMS/WFS 성공 문서의 큰 cardinality 차이는 serializer만의 문제가 아니라 reference가 광고하는 구성과 candidate가 안전하게 실행 가능한 active 구성이 다른 영향도 포함한다. 필요한 외부 데이터 경로가 제공되기 전까지 해당 리소스를 active로 표시하지 않는다.
