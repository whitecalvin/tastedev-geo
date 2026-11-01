# Native38 PostGIS 기본키 재검증 결과

## Native38 PostGIS 기본키·WFS 조회 재검증 — 2026-11-01

**SCOPED_POSTGIS_PRIMARY_KEY_CURRENT_REVALIDATED · A-POSTGIS-PRIMARY-KEY-DISCOVERY**. 기준 커밋215d77b/0.2.32의 Native38a1ac1c를 소스·산출물 해시 확인 후 그대로 사용했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9의 코어 트리·297 JAR·런처15입력/클래스를 확인하고 새 격리 data_dir에서 실행했습니다. 기존 소유 PostGIS의 실제 경로·마커·종료 기록·빈 포트를 확인한 뒤 검증 전용 fixture를 조회했으며 운영 연결은 사용하지 않았습니다.

WFS1.0·1.1·2.0의 전체/FID 조회6조건에서 피처 ID·전체 속성·좌표·건수와 제공된 조회 메타데이터/CRS가 일치했습니다. 버전별 익명 요청3조건은 양쪽401이고 피처 데이터가 노출되지 않았습니다. 실제 WFS HTTP18요청이며 새 GeoServer 카탈로그의 REST준비4요청과 구분합니다. 기본키1열과 INCLUDE2열의 실제 인덱스, 비관리자 store_app 역할을 확인했고 검증 전후 행 해시가 동일했습니다. 소유 Native·GeoServer·PostGIS는 모두 종료했습니다.

제품 코드에서 새 결함·회귀는 확인되지 않았으므로 실행 소스와25언어 릴리스 노트를 변경하지 않았습니다. 변경 없는 현재 후보의 Native Debug436/Release436(각 ignored8)·Clippy·Format·Release 실행파일과 Admin380/린트/프로덕션 빌드는 실제 입력·로그·산출물 해시를 검증해 재사용했습니다. 과거 PostGIS50/50·연결 생명주기·실제 쓰기/잠금/롤백/복구·전체 UI 인수를 현재 후보 합격으로 승계하지 않았습니다.

이번 기본키 receipt를 새 근거에 연결했고 기존 공통13개와 PixelIsPoint 계약을 유지해 현재 제한 범위 바인딩은15개입니다. 과거 정본1391개·원본/샘플242·기존 변경·초안/복구 키·캐시·이전 실행파일·DB fixture를 보존했습니다. 다음 생성 순서는 **A-POSTGIS-CONNECTION-LIFECYCLE**입니다. 복합키/키 없는 관계의 전체 FID 지원, WFS2 FEATUREID별칭, 전체 JSON/XML/GML 스키마·인증 challenge·오류 본문 동등성과 확장/community·전체 제품·공식 QA는 미완료입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/postgis-primary-native38-20261101/{RESULT.ko.md,summary.json,results.json,pg-proof.json,reuse-binding.json,checkpoint.json}.

## 요청과 근거의 경계

검증 관계는 discovery.included(id,label,geom), PRIMARY KEY(id) INCLUDE(label,geom)이며 id7·8의 label은 같습니다. 전체 조회는 included.7/8 두 행, FID 조회는 included.7 한 행입니다. 버전1.0·1.1은 TYPENAME/FEATUREID,2.0은 TYPENAMES/RESOURCEID를 사용했습니다. 동일한 application/json 요청으로 피처와 제공된 numberMatched/numberReturned/totalFeatures/crs를 대조했습니다. timeStamp와 전체 문서 스키마 바이트 일치는 이 범위에 포함하지 않습니다.

레이어 읽기를 ROLE_ADMINISTRATOR로 제한하고 CHALLENGE 모드를 적용했습니다. Native bearer·GeoServer basic의 기존 인증 방식을 유지했으므로 인증 헤더/예외 XML 본문까지 동일하다고 보고하지 않습니다. DB역할의 rolsuper/rolcreatedb/rolcreaterole/rolbypassrls는 모두 false입니다. 원시 응답·스크립트·로그는 raw-evidence.zip에 보존하고, raw-evidence-manifest.json의 원문/정규화 SHA로 공개 검토본과 연결했습니다. private 환경·토큰·연결 등록부·DB/런타임 폴더는 공개 근거에서 제외했습니다.

새 제품 변경이 없어 별도 사용자 변경 사항을 만들지 않았습니다. 원본 이전 후보의 결과와 수정 내역은 역사 기록으로 유지하며, 이번 검증18요청과 재사용한 구성 요소 게이트를 중복 합산하지 않습니다.
