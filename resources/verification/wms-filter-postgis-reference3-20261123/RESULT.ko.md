# WMS CQL/XML 필터 격리 검증

## 범위와 후보

- 기준 커밋: `b47641863e83fd09a136919c41b20ae4c6ae3116` 위의 현재 미커밋 변경. 다른 세션 변경과 과거 근거는 보존했다.
- Native WMS 소스 SHA-256: `DCB1733E7FA55728B2D51FA91A2E9053E487FF8A7D34E93D1AF152CCD5E27061`.
- Native Server Release 실행 파일 SHA-256: `BB1554C1CA7F5BA4BB1481AD31B084FE817D213E2088F83E6534CE5C0648FE23`.
- 기준 GeoServer: 고정 3.1.0-SNAPSHOT 원본 `43aad8a81dec0d5376ad58f7929b3cac60a7dbbb`, 기존 격리 런타임 `fbf8bbc9`를 재사용했다. 두 제품과 PostGIS는 각자 소유한 루프백 포트와 일회성 디렉터리에서 실행했다.
- 두 격리 DB에 동일한 `audit_rows` 두 점 `(1,1)/one`, `(2,2)/two`를 만들었다. Native는 해당 테이블을 읽는 SQL View `audit:safe_view`, 기준은 물리 레이어 `audit:audit_rows`를 발행했다. 스타일은 빨간 원 기호를 사용했다. 같은 64×64, EPSG:4326, BBOX `0,0,3,3`, 투명 PNG 조건을 요청했다.

## 구현

`CQL_FILTER`와 XML `FILTER`를 제한된 기존 필터 파서로 해석하고 요청 레이어에 연결했다. 레이어 스키마에 대해 형식을 검사한 뒤 `Query.predicate`로 저장소에 넘긴다. GetMap과 GetFeatureInfo가 같은 `load_vector_layer` 경로를 사용한다. PostGIS 계획은 리터럴을 `$1` 등 바인드 자리표시자와 `QueryPlan.parameters`로 분리하고 `query_raw`에 전달한다. 빈 값, 중복 인자, 두 필터의 동시 지정, 잘못된 형식·속성·지원되지 않는 함수, 래스터 필터는 필터 없는 이미지로 대체하지 않고 오류로 끝낸다.

## 결과

- Native 실제 HTTP·PostGIS 시험 30조건 통과: `native-postgis-results.json`. 정상 지도·GetFeatureInfo, SQL View 값, 익명 401, 읽기 전용 DB 역할을 포함한다.
- GeoServer 실제 HTTP·PostGIS 시험 13조건 통과: `reference-postgis-results.json`. 두 격리 DB 역할 모두 허용 테이블 SELECT만 가능하고 숨김 테이블 SELECT와 피처 INSERT를 거부했다.
- 지도 6조건(all, CQL one/two/none, XML one, 따옴표가 포함된 주입 리터럴)의 디코딩된 RGBA 4096픽셀 비교에서 각 조건마다 차이 **0픽셀**: `comparison.json`과 `native-*.png`, `reference-*.png`. 빈 결과와 주입 리터럴은 양쪽 모두 표시 픽셀 0개다.
- GetFeatureInfo 3조건의 피처 이름·좌표·개수도 일치했다. CQL one과 XML one은 `one` 한 건, CQL two를 `one` 위치에서 조회하면 0건이다.
- 잘못된 XML과 `jsonArrayContains` 함수는 양쪽 모두 HTTP 200 `text/xml` 예외 응답이다. 예외 **코드는 일치하지 않는다**. Native는 SQL 전 단계에서 `InvalidParameterValue`로 거부한다. 고정 GeoServer는 함수 요청을 PostGIS까지 전달해 `internalError`를 반환하고 DB 오류 문구를 포함한다. 이 보안상 차이는 기준 동작을 복제하지 않았으며, 오류 코드의 완전 동등성으로 계산하지 않는다. 잘못된 XML도 기준은 code 없는 `ServiceException`, Native는 `InvalidParameterValue`다. 원문은 `*-error-*.xml`에 보존했다.
- Native의 지원되지 않는 함수는 실제 SQL 실행 전에 거부됐고, SQL 주입처럼 보이는 따옴표 포함 값은 문자열 리터럴로만 처리돼 빈 지도·0건 조회를 반환했다. 이 검증은 해당 요청 형태의 방어 근거이며 모든 표현식/함수의 보안 인수를 의미하지 않는다.

## 검증·보존

WMS Debug 71건, 필터 관련 Release 1건, PostGIS 바인드 계획 직접 검사 1건, 엄격 Clippy 및 Server Release 빌드를 현재 소스에서 확인했다. Server Debug 전체 검사는 루프백 권한을 갖춘 실행에서 324건 통과·0건 실패·8건 제외였다. 앞선 제한 샌드박스 실행은 321건 통과·네트워크 사용 3건 실패였고, 해당 3건은 별도 루프백 권한 실행에서도 통과했다. 최종 전체 실행 결과와 제한 환경 실패를 구분해 보존한다. 이전 SQL View 보안 근거는 `../sql-injection-audit-20261117/RESULT.ko.md`에 역사적 입력·실행 파일 해시와 함께 보존한다. 이번 수정으로 해당 근거를 현 후보 전체 합격으로 승격하지 않는다.

격리 시험이 소유한 Server·GeoServer·PostGIS는 종료됐고 `target/wms-filter-postgis-20261123`, `target/wms-filter-reference3-20261123`은 성공 근거를 이 폴더로 저장한 뒤 제거했다. 패키지·설치·운영 배포는 하지 않았다. 현재 범위의 단일 레이어·점 데이터는 직접 비교했고, 다중 레이어·래스터 필터·다른 데이터 형식의 완전한 호환성은 주장하지 않는다.
