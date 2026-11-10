# B-POSTGIS-COMPOSITE-FIDS 현재 실행 — 2026-11-06

고정 기준: GeoServer3.1.0-SNAPSHOT 소스43aad8a / 런타임fbf8bbc9. 현재 캡처 Native는 23cae3f140bfda72e58e8cc1a8362b365734ba05cf10586e4b01091e66fc6650이며 Admin은 116gQLJfD4cUtxOR1GEHT다. 현재 Rust 소스와 이 Native의 입력·실행 파일 해시가 일치한다. 아래 GML 한정 검증은 완료했으며 B/전체 제품 완료는 아니다.

## 실제 제품 변경과 확인한 업무

복합키 탐색·정확한 타입/FID·키 노출 설정, WFS 세 버전 CRUD/DB 오류 롤백, REST/Admin 및 본인 서버 기록에서 미확정 편집 복원은 구현되어 있다. 실제 두 브라우저의 권한·충돌·계정/연결/세대 격리와 원래 키 재시도, 커밋 전 중단 및 잠금 중단 후 재개 근거를 보존한다. 상세 범위는 SERVER-RESTORE-20261105.ko.md 및 INTERRUPTION-20261105.ko.md다.

빈 text UseExisting 거부는 수정 후 실제 기준 응답과 일치했다. 일반 WFS의 삭제/재삽입 후 이력 RID 반환도 기본 핸들러의 암묵적 이력 설정을 제거해 수정했다. 명시적 이력 기능은 유지한다. Nativec7fe1b38에서 단일 키 세 버전 전체/FID·CRUD·DB 롤백·권한과 문자 복합키 쓰기를 확인했고 원래 행 해시가 유지됐다. core-profile-pipeline.json, single-key-c7fe1b38.json, literal-common-write-c7fe1b38.json, core-profile-final-data-20261105.json이 근거다.

## 현재 실제 결함 수정: GML 좌표·CRS

고정 기준과 WFS2 기본 GML의 좌표 순서가 달랐고, authority URI로 보낸 WFS1.0/2.0 수정 좌표도 잘못 저장되는 것을 실제 DB로 확인했다. 짧은 EPSG 코드·authority URI·CRS84·구형 GML URL은 입력 문맥과 WFS 버전에 따라 해석이 다르다. 입력/공간 필터/BBOX·출력/속성 조회·결합 결과를 공유 계약으로 수정하고 Z와 XML 문자열을 보존하도록 구현했다. 외부 URL 조회나 기존 자원/네임스페이스 제한 완화는 하지 않는다.

원시 근거: composite-gml-c7fe1b38.json, gml-axis-c7fe1b38.json, wfs2-axis-input-c7fe1b38.json, wfs-bbox-axis-c7fe1b38.json, legacy-axis-input-c7fe1b38.json, gml-emitted-uri-c7fe1b38.json, gml-legacy-uri-context-reference-20261106.json. 쓰기 대조는 매 요청 후 원래 문자13행 해시를 복원했다.

첫 전체 Debug에서 새 CRS/Filter/GML 회귀는 통과했으나 기존 기대값6건이 이전 잘못된 축 해석/메타데이터를 기대해 실패했다. 실제 기준에 맞춰 입력·명시적 예상값을 수정했으며 단언을 제거하지 않았다. 구형 URI 문맥/버전별 도메인 검사 회귀를 추가하고 변경으로 무효화된 Debug를 재개했고 마지막 Polygon 차원 상속 기대값1건은 테스트만 수정한 뒤 WFS131을 재실행해 통과했다. Debug1245/37 ignored와 관련 Release179를 보존했고 엄격 전체 Clippy·새 개발 실행 파일 빌드를 통과했다. 린트 수정은 문서 표기·동일 분기 함수 추출·동등 테스트 표기이며 정확한 역복원 해시를 확인하고 파서 D/R35씩만 재개했다(gml-axis-lint-reuse-proof.json). 이전 실패 로그·입력과 중지된 단계 Release 캐시는 보존한다.

## 현재 후보의 실제 확인과 다음 단계

새 Native23cae3f1에서 동일 요청93조건이 일치했다: 전체 GML12·출력 CRS24·추가 URI9·BBOX18·구형 URI 문맥9·실제 수정21. FID/속성/기하/좌표/CRS, 수정 허용·거부와 저장 좌표, HTTP 상태 차이는0이다. 실제 Native114요청(쓰기 후 복원 포함)이며 고정 기준은 라이브러리297개·런처 및 원시 응답 해시를 확인해 재사용했다. 새 기준 요청0은 기준 검증을 생략했다는 뜻이 아니라 유효한 근거를 다시 실행하지 않았다는 뜻이다.

문자13행은 매 쓰기 후 원래 해시로 복원했고 원래 세 표·단일키 두 행 해시 및 생성/파생/기본값 표0행을 확인했다. 이전 Native C7 실행 파일·데이터·키·세대는 보존했다. 최종 근거는 gml-axis-qualification-20261106.json 및 gml-fixed-23cae3f1.json이다.

다음은 B의 명시된 요구사항과 생산 입력별 근거 감사 후 단계 최적화 게이트다. GML 한정 완료를 전체 B/제품 완료로 바꾸거나 이미 구현한 기능을 미구현으로 되돌리지 않는다. Admin 소스는 바뀌지 않았으므로 기존 실제 두 브라우저 근거를 생산 입력 범위로 보존하고 다시 빌드하지 않았다.

서로 다른 CRS가 섞인 단일 GML 리터럴은 안전하게 거부하는 제한이 남는다. 전체 타입·모든 GML/기하·자연 SSO 만료·물리적 백업 복원·외부 QA를 이 범위로 합격 처리하지 않는다. B 요구사항 감사와 단계 종료 게이트가 남아 있으며 전체 제품 완료가 아니다.

기존 변경·운영 데이터·샘플·초안·복구 키·캐시·이전 근거를 보존했다. 패키지·설치·운영 배포·버전/태그 변경·커푸는 수행하지 않는다. 이전 CURRENT는 같은 폴더의 before 기록으로 보존한다.
