# TASTEGEO SSO 근거 복구·보완 — 2026-10-14

상태: **DEV_VERIFIED_RESTORED_SSO_WITH_EXPIRY_REFRESH**. 현재 소스는 `79404430792d97aed2fa572da29aab722b65bac1` / 0.2.4다. 이전 SSO 수정은 이 커밋에 포함돼 있다. 이번 작업은 제품 코드를 바꾸지 않고 원인 조사, 검증 근거 복구, 부족한 근거 보완 및 상태 문서 정리만 수행했다. 커밋·푸시·배포는 하지 않았다.

모든 복구 자료와 새 생성 자료는 **`D:\works\projects\GXSOFT\TASTEDEV\sources\v1.0\tastedev-geo\resources`** 안에 저장했다. 상위 workspace resources는 원본 탐색에만 사용했다.

## 사라진 원인

제품 resources로의 이동 완료 기록은 2026-10-14 **05:28:01 KST**다. 이후 별도 `tastedev-ftp` 채팅의 전체 제품 검증 자료 삭제 작업이 05:39:57~05:56:03 KST에 실행됐다. 대상 배열에 이 제품의 `resources\verification`도 있었고, 실행 결과에 해당 경로의 **`Remaining:false`**가 기록돼 있다. `Remove-Item`/`Directory.Delete`를 사용했으며 휴지통 이동 명령이 아니었다.

[deletion-provenance.json](deletion-provenance.json)은 출처 채팅·turn·실행 명령·exit code와 GEO 결과를 보존한다. 원인 조사에서 이 과거 명령을 실행하지 않았다. 이동 당시의 junction 차이는 이미 복구한 별개 사건이며, 이번 폴더 유실은 이후 전수 삭제와 직접 연결된다.

커밋 `7940443`의 자료 제외 정책 때문에 당시 verification/runtime는 Git에 없었다. 따라서 Git checkout으로 사라진 실행 파일·DB·PNG를 복원할 수 없다. 현재 logical 원본 경로, 공용 이전 경로와 workspaces-retirement 백업 후보에는 해당 SSO 자료가 없었다. VSS는 Windows 관리자 권한이 없어 목록을 읽지 못했다. 이 제한 때문에 디스크 수준 복구가 전부 불가능하다고 단정하지 않는다.

## 원본 해시로 복구한 근거

삭제되지 않은 product `resources\guides\resource-migration-20261014`에는 이동 전/후 manifest가 남아 있었다. 이동 후 manifest의 SHA-256 `a4483201541aae93c8fa0849700ac0675cbe355b3636a53c2c4276f29fa8a86f`는 Git에 보존된 당시 검증 receipt와 일치했다. 그 표의 원본 해시와 대화의 실제 실행 결과·literal source를 사용했다. **원본 SHA-256이 일치한 파일만** 원본 바이트 복구로 판정했다. 맞지 않은 복원 소스는 `transcript-source`로 분리했고 실행 합격 근거로 사용하지 않았다.

| 근거 | 복구·판정 |
|---|---|
| browser-sso-results.json | 원본 바이트 일치, 유효 assertion 20개 |
| browser-lifecycle-results.json | 원본 바이트 일치, 유효 assertion 7개 |
| native-sso-results.json | 원본 바이트 일치, 유효 assertion 6개. 빈 WFS 요청의 400/실패 probe 1개는 제외 |
| rotation-results.json | 원본 바이트 일치, 유효 assertion 8개 |
| 수정 전 browser 결과 | 원본 바이트 일치. 로그인 화면 복귀와 로그아웃 후 인증 완료 실패 상태 보존 |
| browser 로그 2개·lint 로그 | 원본 바이트 일치 |
| unit/lint/production/browser gate metadata 5개 | 원본 바이트 일치. metadata는 복구했으나 raw unit/build 로그는 복구하지 못함 |
| Admin 입력 manifest 5개 | 원본 바이트 일치. 현재 소스의 입력 내용 digest도 `c2de8b65847b3bd4cf756f0bfd90109bd6a5df786dbb07b373405075522ab591`로 일치 |
| 기존 native executable | 현재 target의 SHA-256 `e23525f234b5283f093296960e3318fbee234a10a4fac488726d9c5a532b0d0c`가 원본과 일치. 복사·재컴파일 없음 |
| Keycloak/JDK 배포 ZIP | 공식 출처에서 확보한 ZIP이 삭제 전 원본 SHA-256과도 일치. 예전 H2 realm 상태 복구를 의미하지 않음 |

유효한 SSO assertion **41개를 재사용**했다. PKCE 로그인, viewer 직접 쓰기 거부, 역할별 권한, native token 만료·변조 서명 거부, 정상/진행 중 로그아웃, 실제 provider 키 변경·중첩·폐기 및 Admin JWKS 자동 갱신은 이 복구 기록에 있다. 다시 실행하지 않았다.

복구 파일은 product `resources\verification\recovered-sso-20261014`에 있다. 재차 verification만 삭제돼도 작은 핵심 근거를 잃지 않도록 원본 해시가 확인된 중요 문서 14개를 하나의 [verified-evidence.json](verified-evidence.json)에 담았다. 소스·의존성·DB/cache 전체를 중복 백업하지 않았다. [recovery.json](recovery.json), [binding-recovery.json](binding-recovery.json), [metadata-recovery.json](metadata-recovery.json)은 복구 방식과 해시를 기록한다.

## 복구하지 못한 근거만 보완

실제 300초 RP 만료 결과 파일과 과거 PNG가 없었다. 현재 원본 입력은 같지만 실행할 이전 Admin 산출물이 삭제돼 **격리 Admin production artifact만 한 번 재생성**했다. 별도 unit/lint·Rust 빌드·키 교체 시험은 반복하지 않았다. 빌드 자체의 TypeScript 단계는 자동 production gate로 포함됐다. 재생성 사유·입력/로그 해시는 새 `admin-production-gap.result.json`에 있다.

실제 Keycloak 26.8.1 / portable JDK 25, 전용 H2 realm, 기존 native executable, 새 production standalone Admin을 loopback에서 연결했다. 운영 `.env`, IdP·DSN·PostGIS·설치 서비스·데이터는 사용하지 않았다. 합성 viewer 로그인 직후 API 200을 확인하고 실제 TTL을 기다렸다. **300초 경과 후 저장한 만료 쿠키를 직접 전송해 서버가 401로 거부**하는 것과 dashboard가 login으로 돌아오는 것을 확인했다. 시간을 조작하거나 쿠키 없이 401만 확인한 검사가 아니다.

새 RP 만료 assertion **1개 PASS**를 추가해 최종 근거는 **복구 41 + 보완 1 = 42개 유효 항목**이다. 현재 viewer/editor/admin/unmapped 로그인 화면, 진행 중 SSO 취소, 만료 후 로그인 화면의 **새 캡처 6개**도 확보했다. 이 이미지는 새 현재 상태의 캡처이며 삭제 전 원본 PNG나 과거 실패 화면의 복구본으로 표시하지 않는다.

새 실행 근거는 product `resources\verification\sso-gap-20261014`에 있으며, [checkpoint.json](checkpoint.json)에 만료 결과, 6개 이미지 해시, 새 빌드와 원본 native artifact, 종료 receipt를 함께 보존했다. 이전 H2 상태와 실행 파일·raw unit/build 로그·과거 PNG는 여전히 미복구다. 이전 PostGIS fixture는 이번 SSO 범위에 포함하지 않았다.

## 종료·현재 범위

새로 시작한 owned PID의 실행 경로를 확인하고 Server·Admin·Keycloak만 종료했다. 3249/6849/8549/8550 listener가 없으며 생성한 fixture는 삭제하지 않았다. 기존 소스·변경·운영 데이터는 보존했다.

Admin local logout과 IdP 전역 logout은 별개다. native key 갱신은 명시적 또는 600초 주기이며 주기 대기 검증을 새로 수행하지 않았다. 고객 IdP federation/MFA, installed-service/installer, multi-node, 운영 키 절차, 공식 OGC 및 서명·출시 승인은 별도 범위다. 복구한 역사적 기록과 새 실행 근거를 구분하여 root/Admin 상태·계획·준비도 문서를 갱신했다.
