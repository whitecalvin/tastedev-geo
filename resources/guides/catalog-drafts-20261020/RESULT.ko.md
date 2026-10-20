# 카탈로그 초안 복구 구현·검증 결과

상태: **DEV_VERIFIED_CATALOG_DRAFT_RECOVERY**. 0.2.15, main 기준3197f3f + 이번 미커밋 변경. 초기 작업 트리는 깨끗했으며 기존 근거·운영 데이터·버전을 보존했다. 커밋·푸시·설치·패키징·배포는 실행하지 않았다.

공통 카탈로그 편집창을 owner별 초안으로 전환하고 세션 만료·같은 계정 재로그인 후 복원, 다른 계정 비노출, 인식 가능한 비밀 값 보관 제외를 구현했다. 복원 초안의 현재 데이터 비교와 명시적 기준 전환을 제공한다. Native mutation gate 안의 version 검사로 조회-쓰기 사이의 경합을 차단한다. 삭제 후 같은 내용으로 재생성하거나 Native를 재시작해도 옛 토큰은 무효다. 보호 요청은 미지원 서버에서 검사 없는 쓰기로 대체하지 않는다.

## 검증

| 게이트 | 결과 |
|---|---|
| Rust 전체 Debug | 고유1014 PASS, 28 ignored; 아래 실패 재개 포함 |
| Rust 전체 Release | 1014 PASS, 28 ignored |
| Native 변경범위 최종 Debug | 신규 조건부 저장4 PASS |
| Clippy/fmt | 전체 workspace all-targets/all-features -D warnings 및 fmt PASS |
| Native Release 실행 파일 | build PASS, SHA256 138e22d55bfc196979be646303a27261f927d57dc7adfd1af52f95c3d1bb0d2c |
| Admin 전체 테스트 | 일반283 + server2 = 고유285 PASS |
| Admin lint | 전체 PASS 후 미사용 type import 제거·변경 파일 최종 lint 경고0 |
| Admin production build/TypeScript | 최종 PASS, BUILD_ID yR1Rk87ZvbAHdhvE7imNf |
| 실제 Server·Admin·Chromium | 고유23 PASS, 응답 mock 없음 |

Node/tsx unit runner에 별도 Debug/Release 모드는 없다. 동일 검사를 두 번 발명하지 않고 실제 production 산출물의 브라우저 검증을 구분했다. Admin 최종 빌드 후 컴파일 입력은 바꾸지 않았다. 이후 문서·근거 정리는 앱 재빌드 대상이 아니다.

실제 업무23사례는 [목록](business-cases.json)에 있다. 두 브라우저의 stale save412·초안 유지, 비교 뒤 재경합412, 동시 PUT200/412, 동시 생성201/412, 실제 만료된 암호화 세션401·재로그인 복원, 동일 브라우저 계정 전환·원계정 복귀, wrong owner409, readonly403, 비밀 표시자 잔존 저장 차단, 삭제 대상404·비재생성, Native 재시작 옛 토큰412·비교 후 복구, SLD 원문200/412, stale DELETE412, version 누락428, 미지원 연결 종류428, 밝게/어둡게·390px를 확인했다. 워크스페이스 생성과 SLD 검증은 실제 API 경로이며 전용 편집기의 UI 검증으로 확대하지 않는다.

## 실패·재개와 근거 재사용

첫 Rust Debug는 샌드박스의 symlink/파일교체 권한6개가 실패했다. 이미 성공한102개를 보존하고 bounded_evidence_file 23개를 승인된 권한에서 재개했다(기존 성공17 중복, 실패6 해소). 아직 미실행 workspace872개와 compat binary34개 및 doc tests를 이어 실행했다. 고유102+6+872+34=1014이며28 ignored다. Clippy의 새 middleware collapsible_if 한 건을 의미 변화 없이 수정한 뒤 lint·새 Debug4·최종 Release/빌드로 확인했다.

actual-1의 URI exact label, actual-2의 JSON exact label 선택자는 필수표시/textarea 본문 때문에 실패했다. 하네스 선택자만 고쳤다. 종료 helper도 SIGTERM의 signalCode를 인정하도록 수정했다. 실패 로그를 보존하고 통과한 actual-2의11개를 재사용했다. actual-3은 중복 readiness/version2 + 신규5, actual-4는 중복2 + 신규7: 고유23이다. 실패한 실행 전체를 성공으로 표기하지 않는다. actual-2/3/4 Native 복사본 해시와 actual-3/4 Admin BUILD_ID/entry 해시가 현재 최종 산출물과 일치한다.

격리 Native6920·Admin3322의 별도 data_dir/state/users/audit/snapshots와 실행별 난수 자격 증명을 사용했다. 실제 인증·권한·쿠키·라우팅·내구 저장 응답이며 외부 IdP/운영/설치본 테스트는 아니다. 만료는 시험용 쿠키를 실제 만료 시각으로 재암호화해 검증했다. PostGIS/운영 DB는 사용하지 않았다. 자신이 시작한 프로세스·Chromium은 종료하고 두 포트의 listener가 없음을 확인했다.

## 근거와 범위

[계약·제한](PROTOCOL.ko.md), [checkpoint](checkpoint.json), [최종 readback](final-readback.json), gates, harness 및 actual-1~4의 안전한 결과를 함께 보관한다. 실제 state/계정파일/토큰/환경값/실행 payload는 추적하지 않는다. 원본 로그는 resources/verification/catalog-drafts-20261020에 보존하고 추적 로그는 줄 끝·탭·EOF만 정규화해 rawSha256과 별도 sha256으로 연결한다.

공통 ResourceManager 편집창의 DEV 검증이다. 전용 SLD 편집기·다단계 발행·일괄 작업의 초안 전환, 모든 리소스 실제 CRUD, 임의 비밀 자동 탐지, 브라우저 종료 후 영구 복구, 다중 Native, 즉각적인 다른 탭 소거, 실제 IdP·운영·QA·설치·출시 합격은 포함하지 않는다. 전체 카탈로그 version이므로 무관한 카탈로그 변경도 재비교를 요구할 수 있다.

![복원 후 현재 데이터 비교 — 어두운 테마](restored-editor-dark.png)
