# 레이어 발행 마법사 복구 구현·검증

**DEV_VERIFIED_PUBLICATION_WIZARD_RECOVERY**. 초기 기준mainf26f0bc·작업 트리 깨끗함. 작업 중 별도 릴리스 준비ead4a0f(0.2.17)가 추가됐으며 그 변경을 보존했다. 현재 기준ead4a0f + 이번 미커밋 소스. 이번 작업은 패키징·설치·릴리스·배포·커밋·푸시를 실행하지 않았다.

## 변경과 사용

/admin/catalog/publish에 새 레이어 발행 마법사를 추가하고 레이어/워크스페이스/저장소 마법사에서 연결했다. 기존 REST 도움말도 같은 진행·복구 컴포넌트를 사용한다. 계정/연결별 입력·선택 ID·생성 키를 보관하고 만료 후 원래 서버 기록으로 복원한다. 생성 자체도 같은 의도 ID로 재조회하며 원래 입력/진행을 덮어쓰지 않는다. 미확정 단계는 기존 Native receipt GET을 먼저 사용하고404일 때만 같은 키로 재시도한다.

동일 서버 ID의 연결 설정 변경을 불투명 지문으로 차단하고, 목록에서 다른 target 기록을 제외했다. 로컬 보관 실패 때 요청을 보내지 않으며 확인 체크박스는 복원하지 않는다. 기존 Native 멱등성/원자 저장·Admin 완료 snapshot/ETag·revision·lease 계약을 재사용한다. 기존 파일/GeoServer 저장소 마법사는 별도로 보존했으며 이번 보호의 적용 경로로 주장하지 않는다.

## 검증

| 게이트 | 결과 |
|---|---|
| Admin 전체unit | root290 + server2 = 고유292 PASS |
| Admin lint | 전체 PASS 경고0, 이후 추가된 새 회귀 파일 lint PASS |
| Admin production build/TypeScript | PASS, version0.2.17·BUILD_ID FQrZsKxhzSrTaJ0GAbpd2 |
| 실제 Native·Admin·PostGIS/두 독립 Chromium 프로세스 | 고유22 PASS, 응답mock 없음 |
| Native 재사용 | Rust 입력133개 중131개 정확히 일치, Cargo 버전2개만 차이; 동작 소스/의존성 그대로 |
| 원본 DB | qa_publish.points 체크섬 ebb6cd8154467fa21e20e3dbdceb18c8 유지, reader SELECT만허용·INSERT/UPDATE/DELETE 없음 |
| 종료 | Native6960·장애프록시6961·Admin3340·소유PostGIS5578 종료/리스너 없음 |

Node/tsx unit에 별도 Debug/Release 모드는 없어 중복 구성을 만들지 않았다. production 산출물에서 실제 업무를 검증했다. Native SHA 138e22d55bfc196979be646303a27261f927d57dc7adfd1af52f95c3d1bb0d2c, Admin entry SHA bde6a270a6e9292cc9b26d4365b7a1ed29caeb85446c944e42924dcc66fa1954. Native0.2.15 실행 파일과 과거 D/R각1014·28ignored 및 lint/fmt/build 로그를 입력·원본 해시 확인 후 변경 없는 계약 범위로 재사용했다. 새 Native0.2.17 빌드·출시 합격이 아니다.

[22개 목록](business-cases.json)은 실제 암호화 세션401/재로그인·계정 전환 비노출·생성 응답 유실/재전송200·Native COMMIT 뒤 응답 유실 시 GET 복구/POST1회·Admin 중단 후 원키 복구·두 브라우저200/409·수동 레이어 변경409/명시적 갱신/실제 WFS1개·지도PNG·중간 네트워크 실패404/원키 재시도·늦은 테이블 생성 후 Native 재로딩/검증만 재개·타계정404/owner409·readonly403·키/입력 변경409·요청 전 유실 재개·quota 미전송·연결 범위/설정 변경/쿠키 불일치·완료 저장소 변경 차단·양테마390px·원본 DB 보존을 포함한다.

실제 네트워크 장애 프록시는 Native 응답을 조작해 성공을 꾸미지 않았다. 실제 COMMIT 응답을 버리거나 보류하고 실제 요청을 전달하기 전에 끊었다. create 응답 유실도 실제 Admin 응답을 받은 뒤 브라우저에 전달하지 않은 것이다. 모든 catalog/WFS/지도/권한 응답은 실제 Server·Admin·PostGIS에서 받았다. 새 SQL 테이블 추가는 실패 복구 시험의 별도 fixture 조치이며 제품이 원본 테이블을 자동 생성한 것이 아니다.

## 실패 재개와 유효 결과

actual-1은4개 성공 후 네트워크 오류의 실제 문구와 다른 하네스 선택자로 중단했다. actual-2는 중복 준비1개+신규5개가 성공했다. 없는 테이블이 featuretype 등록에서 실패하리라는 하네스 가정은 맞지 않았으며 실제 확인 단계에서 실패한다. actual-3은 중간 네트워크 실패 복구1개를 추가로 통과했고, 외부 테이블 추가 직후 재조회가400으로 남아 중단했다. 별도 진단은 Native 재시작 후 같은 WFS가200/피처1개로 돌아옴을 확인했다. 진단 첫 기동은 조회 토큰 누락으로 보안 초기화에 실패했으며 두 시험 토큰을 제공해 재개했다. 모든 원본 실패를 보존했다.

actual-4는 외부 메타데이터 갱신 조건을 명시적으로 반영하고 남은12개를 통과했다. 고유4+5+1+12=22이며, 실패한 전체 실행을 성공으로 바꾸지 않았다. 앱 소스·의존성·설정·빌드는 첫 실제 업무 검사 이후 바꾸지 않았다. 통과한 단계는 재사용하고 하네스/fixture 조건만 수정해 남은 검사부터 이어갔다. 네 번의 Native payload SHA와 Admin BUILD_ID/entry SHA가 같음을 확인했다. Native 재시작은 테이블 추가 fixture 복구 조건이며 원본 테이블의 자동 갱신 감지 기능이 아니다.

## 근거와 한계

[계약](PROTOCOL.ko.md), [checkpoint](checkpoint.json), [최종 readback](final-readback.json), 원본/정규화 gate hash, 안전한 서버 기록 요약과 proxy trace를 보관한다. 기록 요약은 owner/target/키 원문을 제외하고 키SHA만 남겼다. 실제 state·credential·token·DBcluster·실행 payload는 resources/verification/publication-wizard-20261020에 보존하고 Git 추적하지 않는다. 로그 정규화는 탭/줄 끝/EOF만 처리하며 rawSha256/별도sha256으로 연결한다.

새 워크스페이스·단일 PostGIS/EPSG:4326 기존 테이블 계약이다. 기존 저장소 마법사 전체, 외부 DB 대상 변경·스키마 자동 갱신·Admin 기록 자체 유실·다중노드/실제IdP/운영/설치/독립QA·출시는 포함하지 않는다. 현재 Native0.2.17 산출물 대신 동일 동작 소스의0.2.15 실행 파일을 사용한 범위를 명시한다.

![발행 진행 화면](wizard-dark.png)
