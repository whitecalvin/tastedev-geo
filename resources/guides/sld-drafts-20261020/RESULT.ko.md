# 전용 SLD 편집기 복구 구현·검증

**DEV_VERIFIED_SLD_DRAFT_RECOVERY**. 기준main0140712(선행29e2616), version0.2.16 + 이번 미커밋 변경. 초기 작업 트리는 깨끗했다. 기존 카탈로그·트리 변경, 원본 근거, 운영 데이터를 보존했다. 설치·패키징·배포·커밋·푸시는 실행하지 않았다.

## 구현

계정/연결/화면별 초안에 원래 SLD·기준·version을 보관한다. 만료·재로그인 후 복원하고 타 계정에 표시하지 않는다. 현재 스타일 비교와 명시적 기준 갱신을 추가했다. 전용 저장이 기존 Admin 보호 API/Native 원자적 조건부 검사를 사용해 두 브라우저의 동시 수정·삭제·재시작 전 요청을 차단한다. 비밀 값 보관 제외·저장 제한, quota 실패 안내, 성공 후 추가 편집의 새 기준 확인도 적용했다. 미리보기/주제도 선택을 계정별로 나누고 임시 이름을 인스턴스별로 분리했다.

## 게이트

| 검증 | 결과 |
|---|---|
| Admin 전체 unit | root고유286 + server2 = 288 PASS, 아래 재개 포함 |
| Admin lint | 전체 PASS 경고0 + helper/test 변경 범위 최종 PASS |
| Admin production build/TypeScript | 최종 build-budget-final PASS, BUILD_ID 7dst69Br0-DYaTMhucA2a |
| 실제 Native·Admin·두 Chromium 컨텍스트 | 고유22 PASS, HTTP 응답 mock 없음 |
| Native Debug/Release | 기존 고유각1014 PASS·28 ignored 근거 재사용 |
| Native lint/fmt/Release 실행 파일 | 동작 소스·의존성/로그/산출물 확인; 버전 메타데이터 차이 별도 기록 |

Node/tsx unit에는 별도 Debug/Release 모드가 없어 중복 구성을 만들지 않았다. production 산출물에서 실제 브라우저 업무 검증을 수행했다. Native 동작 소스는 그대로이며 Rust 입력133개 중 Cargo.toml/lock의 제품 버전만0.2.15→0.2.16이고 나머지는 정확히 일치한다. 별도 릴리스 준비 커밋0140712를 보존했다. 이번 Admin은0.2.16 최종 산출물이며 Native는0.2.15 실행 파일로 변경 없는 조건부 저장 계약을 검증했다. Native0.2.16 실행 파일/출시 검증으로 주장하지 않는다. 관련 로그10개 및 실행 파일SHA 138e22d55bfc196979be646303a27261f927d57dc7adfd1af52f95c3d1bb0d2c를 확인했다. 새 Admin entry SHA c8fa0e6c16c507289b53db6f491e10f38be64530a30928b120d76ff38dc53045 및 두 실행 payload의 Native 해시가 일치한다.

실제 시나리오는 [22개 목록](business-cases.json)과 actual-1/2 결과에 있다. 최초17개는 원래 기준 복원/비소유 초안 배제·두 브라우저stale412·동시200/412·비교 후 재변경412·명시적 비교 후200·만료된 암호화 세션401/재로그인·동일 브라우저 계정 전환/복귀·wrong owner409·삭제404 비재생성·Native 재시작412/갱신복구·비밀 표시자 저장차단·workspace200·신규201·readonly403·양테마390px다. 추가5개는 저장 후 재편집 기준 요구, quota 실패 안내, 미지원 연결428/초안 비혼합, 원연결 복귀 복원, 타계정 정리409다.

Native6940·Admin3330 전용 포트와 별도 data_dir/state/users/audit/snapshots, 실행별 난수 자격 증명을 사용했다. 세션 만료는 시험용 암호화 쿠키의 만료시각을 과거로 재암호화해 실제 인증401을 받았다. 실제 API 인증·카탈로그 내구 저장·브라우저를 사용했으며 PostGIS/운영 DB/실제 외부 IdP는 사용하지 않았다. 브라우저와 자신이 만든 프로세스는 종료했다. 지도 레이어 렌더링/범례/주제도·임시 이름의 두 지도 동시 실행 합격으로 확대하지 않는다.

## 실패·재개

첫 전체unit은284 PASS/새2 FAIL이었다. 모드별 저장 키 분리와 scope의 명시 필드 검사로 수정한 뒤 신규3개만 재개했다. 통과했던 기존283개는 입력 불변으로 보존했고 고유root286이 됐다. server 테스트 최초 명령의 파일명이 잘못돼 미실행이었으며 실제 announcements-server.test.ts 2개로 재개했다. 모든 실패 로그를 보존한다.

SLD 보관 한도 테스트는 처음47.26초가 걸렸다. 한도 초과 원문에 sanitizer를 적용하기 전에 길이를 검사해 같은 테스트0.526ms, 전체3개264ms로 확인했다(벤치마크 보장 수치는 아님). helper 입력 수정마다 무효화된 Admin 빌드와 해당3개/린트만 갱신했다. 최종 build-budget-final 이후 소스 변경은 없고 실제22개는 모두 같은 최종 산출물이다. 기존 성공 전체 린트를 중복 실행하지 않고 새 helper·test에만 lint를 보완했다.

## 근거·제한

[계약](PROTOCOL.ko.md), [checkpoint](checkpoint.json), [최종 readback](final-readback.json)이 정본이다. 원본 로그/실행 state는 resources/verification/sld-drafts-20261020에 보존한다. 추적 로그는 줄 끝/탭/EOF만 정규화하고 rawSha256/별도sha256으로 연결한다. 실제 계정파일·환경값·토큰·Native payload는 추적하지 않는다.

계정별 sessionStorage이며 브라우저 종료 후 영구 복구나 임의 비밀 자동 탐지를 보장하지 않는다. 전체 카탈로그의 보수적 version, 기존 focus/visibility/15초 계정 확인, 미지원 연결 차단, 저장 성공 뒤 추가 비교 요구는 [계약의 한계](PROTOCOL.ko.md)에 명시했다. 발행 마법사·일괄 작업·운영·설치·QA/출시 합격은 포함하지 않는다.

![복원 후 현재 스타일 비교](sld-dark.png)
