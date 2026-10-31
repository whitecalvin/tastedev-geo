from pathlib import Path
import hashlib,json,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent;old=R/'resources/verification/connection-delete-qualified-20261031';scope=json.loads((R/'docs/compatibility/product-scope.json').read_text(encoding='utf-8'));reference=json.loads((old/'assess-cat-001-review.json').read_text())['reference']
src=Path('D:/works/projects/GXSOFT/TASTEGEO/sources/v1.0/tastegeo-server/geoserver/geoserver');commit=reference['commit']
java=['src/main/src/main/java/org/geoserver/catalog/ResourcePool.java','src/restconfig/src/main/java/org/geoserver/rest/catalog/DataStoreController.java','src/restconfig/src/main/java/org/geoserver/rest/catalog/FeatureTypeController.java']
objects={n:subprocess.check_output(['git','-C',str(src),'rev-parse',commit+':'+n],text=True).strip() for n in java}
lib=R/'resources/verification/reference3-runtime-20261030/runtime/WEB-INF/lib';jars={}
for name in ['gt-jdbc-36-SNAPSHOT.jar','gt-jdbc-postgis-36-SNAPSHOT.jar','postgresql-42.7.13.jar']:
 p=lib/name
 with zipfile.ZipFile(p) as z:
  metadata={n:z.read(n).decode('utf-8',errors='replace') for n in z.namelist() if n.endswith('pom.properties')}
 jars[name]={'sha256':hashlib.sha256(p.read_bytes()).hexdigest(),'mavenMetadata':metadata}
contracts=[
 ('PG-CONNECT-001','연결 식별·비밀 참조·TLS','PostgisStore::connect; postgis-transport::policy; server shared_postgis_store_groups','명시적 sslmode와 카탈로그 secretReference를 사용하며 backend 오류는 비밀을 포함하지 않는다.','부분 구현','A-POSTGIS-CONNECTION-LIFECYCLE','실제 사설 CA·인증서 교체·접속 제한 시간·DB 중단/재시작과 자원 상한 검증'),
 ('PG-DISCOVERY-001','단일 기본키·INCLUDE','discover_named_relation; connect_first_compatible','INCLUDE payload는 식별 키가 아니다. 자동/명시적 탐색이 같은 단일 키를 선택해야 한다.','이번 범위 검증',None,'GeoServer WFS 세 버전·실제 DB 최소권한·Native 단일/카탈로그 경로·ID 유지·1행 수정/롤백'),
 ('PG-DISCOVERY-002','복합키·키 없는 관계','discover_named_relation; PostgisCatalogStore','지원하지 않는 키를 일부만 사용하거나 성공으로 위장하지 않는다.','안전한 거부 검증','B-POSTGIS-COMPOSITE-FIDS','GeoServer 복합 FID 두 행과 ID 조회는 확인했으나 Native 전체 복합키 인코딩·쓰기·복구는 미구현'),
 ('PG-SCHEMA-001','자료형·nullable·generated/default/identity','discover_schema; discover_schema_type_hints','속성 쓰기 모드·기하/Geography·SRID와 GML 타입이 실제 DB 메타데이터에 맞아야 한다.','부분 구현','B-POSTGIS-TYPE-DISCOVERY-PROFILES','정수/문자/날짜/바이너리/배열/도메인/다중 SRID·인용/Unicode 식별자·뷰의 기준 차등 검증'),
 ('PG-QUERY-001','조회·projection·정렬·paging·stream','plan_query; execute_query; PostgisFeatureStream','식별자는 인용하고 요청 값은 bind하며 피처/스캔 한도와 스트림 취소를 지킨다.','변경 관련 기존 단위/실DB 검사','B-OWS-DATA-MEDIA-PROFILES','원본 전체 요청·스키마·포맷 계약 및 대량 스트림 동등성'),
 ('PG-FILTER-001','공간·시간·함수 필터','predicate_sql; plan_query','필터의 값·CRS·단위·NULL 의미를 보존하고 SQL 주입을 막는다.','부분 구현','B-POSTGIS-TYPE-DISCOVERY-PROFILES','GeoServer의 경계값·NULL·Geography·시간대별 차등 요청'),
 ('PG-LOCALE-001','문자열 대소문자·콜레이션','SQL lower/upper; datastore evaluator','DB 로캘에 따른 함수와 메모리 평가기 차이를 숨기지 않는다.','C/ICU 전제 차이 관찰','B-POSTGIS-COLLATION-PARITY','C lower(Ä)와 ICU lower(Ä)의 차이; 각 DB 로캘에서 GeoServer pushdown/Native/다른 저장소의 의미 계약 검증'),
 ('PG-JOIN-001','동일 백엔드 조인','plan_join_query; PostgisCatalogStore::query_join','같은 원자 백엔드의 공개 타입/별칭만 결합하고 값은 bind한다.','계획기 단위 범위','B-POSTGIS-TYPE-DISCOVERY-PROFILES','실제 다중 관계·자기조인·공간/시간 조인과 GeoServer 차등'),
 ('PG-WRITE-001','등록·수정·삭제·원자성','PostgisTransaction; PostgisCatalogTransaction; commit_transaction','중간 SQL 실패와 aborted COMMIT을 성공으로 반환하지 않고 롤백한다.','격리 편집 회귀 검증',None,'현재7개 실제 편집 검사: CRUD·실패 롤백·단일/카탈로그 aborted COMMIT·명시적 롤백·충돌·지속 잠금'),
 ('PG-LOCK-001','잠금 소유권·해제','tastegeo-lock-postgis; WFS execute_transaction_with_locks','타 계정의 편집/잠금 사용을 거부하고 완료 후 lease를 해제한다.','격리 편집 회귀 검증','D-MULTI-BACKEND-EDIT-RECOVERY','동일 후보 전체 WFS198·권한33 통합 재인증 및 다중 DB 복구'),
 ('PG-CANCEL-001','timeout·취소·deadlock','PendingQueryCancellation; execute_mutation; classify_transaction_error','쿼리 취소와 deadlock을 안정된 오류로 전달하고 후속 작업이 가능해야 한다.','관련 실제 DB 검사','A-POSTGIS-CONNECTION-LIFECYCLE','대기 취소·stream drop·중단·재접속·연결 누수의 기준 차등'),
 ('PG-RECOVERY-001','멱등성·세대·복구 세트','edit_receipts; recovery_manifest; recovery_sets','변경과 결과 기록을 한 DB 트랜잭션에 저장하고 계정/세대/카탈로그를 확인한다.','역사 근거 보존','D-MULTI-BACKEND-EDIT-RECOVERY','이번 PK 수정으로 전체 복구 완료를 주장하지 않음; 기존 키·DB별 namespace 보존과 불일치 복원'),
 ('PG-VIEW-001','SQL view·VIEWPARAMS·preview','view::SqlView; discover_sql_view; preview_sql_view','validator·escapeSql·출력 제한과 읽기 전용 경계를 유지한다.','부분 구현','B-POSTGIS-TYPE-DISCOVERY-PROFILES','GeoServer보다 엄격한 기본 validator·가상 키 안정성·타입/SRID 추론과 권한 차등'),
 ('PG-PUBLISH-001','등록→발행→조회·Admin','DataStoreController; FeatureTypeController; Admin publication wizard','연결 버전과 원래 멱등성 키를 검증하고 잘못된 DB로 실행하지 않는다.','Admin 입력/산출물 재사용','D-MULTI-BACKEND-EDIT-RECOVERY','이번 범위는 실제 Native/기준 WFS 조회이며 새 두 브라우저 발행 인수는 미실행'),
 ('PG-LIFECYCLE-001','폐기·설정 변경·중단·재시작','client tasks; connect_stream_client; transaction connections','기존 작업의 실행 대상과 자원을 유지하고 새 설정/재접속을 명시적으로 처리한다.','추가 검증 필요','A-POSTGIS-CONNECTION-LIFECYCLE','pool을 구현했다고 주장하지 않음; 전용 연결 정책의 부하·수명·장애 제한 검증')]
record={'schemaVersion':1,'assessmentId':'ASSESS-STORE-001','status':'reviewed_partial','reference':reference,'javaObjects':objects,'runtimeStorageJars':jars,'referenceBoundary':'Frozen GeoServer source43aad8a with stock core runtime fbf8bbc9 and separately hashed GeoTools36 JDBC jars. No unseen GeoTools source or extension equivalence claim.','contracts':[dict(zip(['id','name','implementation','contract','status','remainingFinding','verification'],x)) for x in contracts],'findingIds':['A-POSTGIS-PRIMARY-KEY-DISCOVERY'],'remainingFindings':sorted(set(x[5] for x in contracts if x[5])),'overallComplete':False}
(E/'assess-store-001-review.json').write_text(json.dumps(record,ensure_ascii=False,indent=2)+'\n')
md='# ASSESS-STORE-001 — PostGIS 외부 계약 대조\n\n기준은 GeoServer3.1.0-SNAPSHOT 소스43aad8a입니다. 실행 WAR fbf8bbc9와 GeoTools36 JDBC JAR는 별도 해시로 고정했습니다. Java/GeoTools 내부 구현 전체가 같다고 가정하지 않습니다. 기존 조사 항목221개를 완성률로 사용하지 않습니다.\n\n| 계약 | 범위 | 현재 판정 | 남은 실행 단위 |\n|---|---|---|---|\n'
for x in contracts:md+='|'+x[0]+'|'+x[1]+'|'+x[4]+'|'+(x[5] or '이 범위 검증 근거 참조')+'|\n'
md+='\n각 행의 입력·오류·구현 위치·검증·후속 조건은 assess-store-001-review.json에 연결했습니다. 기본키 INCLUDE 열은 키에 참여하지 않는다는 PostgreSQL 계약은 https://www.postgresql.org/docs/current/catalog-pg-index.html 을 참고했습니다.\n\n원본 GeoServer 구성, 이전 후보의 성공 기록·실행 파일, 샘플·초안·복구 키와 운영 데이터는 보존합니다. 이번 검증은 새 루프백 DB와 최소권한 store_app을 사용합니다. C 로캘 실패와 ICU 전제 재검증은 구분하며 허용오차나 원래 테스트를 완화하지 않았습니다.\n'
(E/'ASSESSMENT.ko.md').write_text(md,encoding='utf-8');print('15 PostGIS observable contracts decomposed; Java3 objects and JDBC3 artifacts pinned.')
