# 현재 후보의 PostGIS 기본키·WFS 재검증

## 현재 후보의 PostGIS 기본키·WFS 조회 검증 — 2026-11-01

**SCOPED_POSTGIS_PRIMARY_KEY_CURRENT_REVALIDATED · A-POSTGIS-PRIMARY-KEY-DISCOVERY**. 커밋3e7f5f0/0.2.32의 Native5f130f7c를 소스·산출물 해시 확인 후 재사용했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9의 새 사본과 소유 PostGIS에서 WFS1.0·1.1·2.0 전체/FID6조건을 실제로 비교했습니다. FID·전체 속성·좌표·건수와 공통 조회 메타데이터/CRS가 일치했고, 각 버전의 익명 요청도 양쪽401/데이터 비노출로 확인했습니다. 실제 WFS요청18건이며 REST준비4건은 별도입니다.

실제 PK1열+INCLUDE2열 인덱스와 비관리자 DB역할을 확인했습니다. 검증 전후 테이블 행 해시가 같고 소유 Native·GeoServer·PostGIS는 모두 종료했습니다. 현재 소스가 유지된 PostGIS Debug50/Release50·Clippy/빌드, 공통 Debug436/Release436(각 ignored8 별도), Admin380/린트/빌드 및 기존 공통13개 근거는 해시 확인 후 재사용했습니다. 제품 재컴파일·재패키징이나 통과한 전체 검사의 반복은 수행하지 않았습니다.

기존 기본키 수정이 현재 후보에서도 정상 동작했고 새 제품 결함은 발견되지 않아 실행 소스와25언어 사용자 변경 사항 원고를 보존했습니다. 현재 기본키 receipt만 새 근거로 연결합니다. 복합키/키 없는 관계의 전체 FID 지원, WFS2 FEATUREID별칭, 전체 JSON/XML/GML 및 쓰기·복구·관리 UI 인수는 이 결과로 승격하지 않습니다. 기존 변경·원본·샘플·복구 키·역사 근거·운영 데이터를 보존했습니다.

생성된 다음 실행 단위는 A-WFS-GLOBAL-SERVICE-LEVELS의 현재 후보 실제 쓰기 재검증입니다. 이후 레거시·다중 저장소 쓰기, B단계 응답/자료형/복합키 차이, 관리·복구·확장/community·통합 인수가 남습니다. 전체 제품/공식 QA 완료가 아니며 패키지·설치·운영 배포·버전/태그·커밋/푸시는 수행하지 않았습니다.

현재 근거·재개 지점: resources/verification/postgis-primary-current-20261101/{RESULT.ko.md,summary.json,checkpoint.json}. 기존 후보의 역사적 기록은 수정하지 않았습니다.

## 검증 계약과 제한

동일한 DB의 discovery.included(id,label,geom)에서 id7·8을 사용했습니다. 실제 주 인덱스는 PRIMARY KEY(id) INCLUDE(label,geom)이며 두 행의 label은 같습니다. GeoServer와 Native 모두 비관리자 store_app 역할로 읽었고, rolsuper/rolcreatedb/rolcreaterole/rolbypassrls가 모두 false임을 확인했습니다. 기존 소유 cluster의 경로·marker·종료 기록·빈 포트를 확인한 뒤 시작했으며 운영 연결 환경 변수는 제거했습니다. 데이터는 새로 만들거나 갱신하지 않고 보존된 fixture를 읽었습니다.

버전1.0·1.1은 TYPENAME/FEATUREID,2.0은 TYPENAMES/RESOURCEID를 사용했습니다. 전체 조회는 included.7/8 두 행, FID 조회는 included.7 한 행입니다. 피처 값뿐 아니라 numberMatched/numberReturned/totalFeatures/CRS의 제공 값도 대조했습니다. timeStamp 등의 가변 값과 전체 문서 스키마 동등성은 별도입니다. 레이어 조회 권한을 ROLE_ADMINISTRATOR로 제한하고 CHALLENGE 모드를 같은 격리 카탈로그에 적용했습니다. HTTP 인증은 Native bearer와 GeoServer basic의 기존 방식을 유지했습니다.

reference의 WAR·JAR297·코어 트리·런처 해시를 다시 확인했습니다. raw-evidence.zip은 공개 원시 로그·응답만 포함하고 private 환경 파일·토큰·DB·등록부·사용자 상태를 제외합니다. raw-evidence-manifest.json은 원문과 검토용 텍스트 정규화를 연결합니다. 실행·준비·종료·검증기는 모두 이 폴더에 보존하며 기존 소유 DB 디렉터리는 이동/삭제하지 않았습니다.

새 결함이 없어 제품 코드는 변경하지 않았습니다. 변경되지 않은 게이트를 재사용한 조건은 artifact-reuse.json, reuse-binding.json, preservation-reuse.json에 있습니다. 이전 단위/공통 단위의 합격과 이번 WFS18요청을 중복 합산하지 않습니다. 직접 저장소의 복합키/키 없는 관계 거부와 롤백 검사는 유효한50건에 포함되지만 복합 FID 지원 완료를 의미하지 않습니다. 기존 WFS2 FEATUREID 별칭400/200 차이도 해결된 것으로 계산하지 않습니다.
