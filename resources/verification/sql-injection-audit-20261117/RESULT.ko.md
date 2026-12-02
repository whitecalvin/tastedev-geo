# SQL View 입력값 SQL Injection 검증

기준 소스 커밋은 `b4764186`이며 현재 작업 변경을 포함한다. `VIEWPARAMS` 입력은 서버에서 SQL View 조회 문장에 전달된다. 수정 전 `id = %id%`에 기본 검증식이 허용하는 `1 OR TRUE`를 넣으면 SQL 조건 자체가 바뀌었다. 격리 PostGIS에서 정상 1행, 조건식 2행, 별도 시험 테이블 조회 1행을 확인했다. 운영 데이터는 사용하지 않았다.

수정 후 SQL 문자열 리터럴 안의 매개변수는 따옴표를 안전하게 처리한다. 리터럴 밖의 매개변수는 숫자 스칼라만 허용한다. 같은 매개변수가 문자열 안팎에 동시에 배치되면 거부한다. 이 제한 때문에 리터럴 밖에 식별자나 SQL 조각을 의도적으로 전달하던 기존 SQL View는 매개변수 정의를 고쳐야 한다.

수정 전 SQL 생성 결과와 격리 DB 행 수는 `target/security-sqli-20261117`의 일회성 작업 폴더에서 산출했고, 보존할 결과는 `postgis-reproduction.json`으로 요약했다. 수정 후 일반 숫자값은 SQL View 계획을 만들고 악성 조건식과 UNION 입력은 계획 단계에서 거부한다. 일반 필터는 바인드 매개변수로 처리되고 `jsonArrayContains` 등의 GeoTools 함수는 현재 Rust 필터 파서에서 거부된다.

최종 소스 SHA-256: `crates/tastegeo-store-postgis/src/view.rs` = `5329494C18E8329B367F970004D667C9C6690E560A07C60A69BBDDBEED29B0A8`. 격리 DB 재현 결과 `postgis-reproduction.json` SHA-256 = `73834CCC6611EA2B275A38BAFA3E1868140EE1E696E3C11FCDAD6E1D794323B4`. 수정 후 `fixed-harness-results.json` SHA-256 = `3BECBE0228ABEDD5367CE11C5CF19140EF34BCD531AB78EAC6112E73AA439735`.

최종 소스에서 PostGIS 크레이트 Debug 단위 검사 36건, Release 단위 검사 36건, 엄격 Clippy 및 Release 빌드가 통과했다. 수정 후 하네스도 정상 숫자 조회를 유지하고 조건식·UNION을 거부했다. SQL View 자리표시자가 SQL 식별자 안에 있거나 문자열에 역슬래시가 포함된 경우도 거부한다. 외부 PostGIS 연결이 필요한 기존 검사 6건은 환경 변수가 없어 실행하지 않았다. 첫 격리 PostGIS 프로세스는 종료했다. 일회성 `target/security-sqli-20261117` 폴더는 Windows 프로세스 소유 확인이 권한 제한으로 실패해 보존했다.

## 현재 실행 파일의 HTTP·PostGIS 후속 검증

`http-postgis.py`는 프로젝트 번들 PostgreSQL을 별도 루프백 포트와 소유한 `target/sql-injection-http-20261123` 데이터 디렉터리에서 시작하고, 현재 소스의 Server Release 실행 파일을 별도 루프백 포트로 실행했다. 단독 `audit_read` 역할에는 시험 피처 테이블 SELECT만 부여했다. 숨김 시험 테이블 SELECT 및 피처 테이블 INSERT는 DB에서 거부됐다. 결과는 `http-postgis-results.json`의 21조건이다. SHA-256은 스크립트 `1543d38e954bca0d9a39ea76b807f4a5d3a8d494b1f1a2191741f8a04046578e`, WMS 소스 `3b672108d7e31f4ede9230c247bc836ca7284bb170733bcfa41ce0e3708176f3`, Server 실행 파일 `bb52136198d36bfb9463e2b7014d46e2f30aab59ac3134cde82356e7dd7ad4b5`, 결과 파일 `937281d620c140e87aaf23a182fe1f0e5f254dba73c735a5630f9887a7a1e06b`이다.

- WFS GetFeature는 정상 VIEWPARAMS로 2행, 조건식·UNION 주입에는 HTTP 400, 익명 요청에는 HTTP 401을 반환했다. 정상 CQL·XML 필터는 1행, 따옴표가 포함된 악성 리터럴은 0행을 반환하고 함수 `jsonArrayContains`는 HTTP 400으로 거부했다.
- WMS GetMap은 정상 VIEWPARAMS로 PNG를 반환했고 조건식·UNION 주입에는 이미지 대신 예외 XML을 반환했다. WMS 예외 응답 자체의 HTTP 상태는 200이다. 익명 요청은 HTTP 401이다.
- 검증 중 WMS가 CQL_FILTER와 FILTER를 무시하고 필터 없는 PNG를 반환하는 결함을 확인했다. `tastegeo-wms`의 GetMap 계획 단계에서 두 매개변수를 명시적으로 거부하게 수정했다. 이후 정상 PNG와 필터별 예외 XML을 실제 HTTP로 확인했다. GetFeatureInfo도 같은 GetMap 계획 경로를 사용한다. 이 수정은 WMS 필터 실행 기능을 새로 구현한 것이 아니므로 GeoServer와의 해당 기능 동등성은 주장하지 않는다.
- 현재 환경에 설정된 GeoServer data_dir의 `featuretype.xml` 20개를 읽기 전용으로 검사했으며 SQL View 정의가 없었다. 다른 데이터 디렉터리나 운영 설정의 SQL View 호환성까지 확인한 것은 아니다.

WMS 크레이트 최종 Debug·Release 테스트 각 71건, 엄격 Clippy와 현재 Server Release 빌드가 통과했다. `http-postgis.py`의 성공 후 소유한 Server·PostGIS 프로세스는 종료하고 해당 일회성 작업 폴더를 제거했다. 운영 서버, 설치, 패키지, 배포 및 GeoServer 차등 실행은 하지 않았다.
