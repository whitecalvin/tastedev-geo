# TASTEGEO 격리 Windows 서비스·업무 흐름 검증 — 2026-10-14

상태: **DEV_VERIFIED_ISOLATED_WINDOWS_SERVICE_INTEGRATION**. 기준 커밋 `5e3e179` / 0.2.4와 이번 서비스 호스트·설치 스크립트 수정에 대한 개발 검증이다. [checkpoint.json](checkpoint.json)은 수정 소스, 설치 산출물, 로그·캡처 해시와 실제 단계 결과를 보존한다. 버전 변경·커밋·푸시·서명·출시는 수행하지 않았다.

모든 새 자료는 이 제품의 `resources` 안에 있다. 실행 파일·합성 환경 파일·쿠키·DB·IdP·원본 로그는 `resources/verification/windows-integrated-20261014`, 작은 실행 절차·최종 근거는 이 guides 폴더에 저장한다.

## 실행 환경과 재사용

- UAC로 관리자 토큰을 확보하고 실제 SCM의 `tastegeo-server-qa-20261014`, `tastegeo-admin-qa-20261014`만 설치했다. 두 자식 프로그램은 LocalService로 실행한다. 전용 payload·DataRoot, Server 6859, Admin 3259, PostGIS 5559, IdP 8559/8560을 사용한다.
- Admin 원본 입력 396개가 원래 production 입력 manifest와 일치한다. Server native 산출물 `e23525f…`와 Admin entry `3ad85a43…`도 기존 근거와 일치해 복사·재사용했다. Admin dependencies의 junction은 설치 경로 안에 실제 파일로 복사했다. Server·Admin 재빌드는 없다.
- 서비스 호스트 소스가 변경돼 이 크레이트만 Debug 5/5, Release 5/5, Clippy, Release build를 실행했다. 패키징 PowerShell 계약·소유권 회귀 검사도 통과했다. 다른 Rust 크레이트와 Admin 전체 테스트는 변경 입력이 없어 반복하지 않았다.
- 이전 SSO 핵심 원본 기록 14개의 해시를 다시 확인했다. 기존 42개 SSO 항목의 관련 결과는 재사용하고 키 교체 등 성공한 검사를 반복하지 않았다. 설치된 환경의 로그인·만료·재로그인은 별도 새 통합 근거다.
- 현재 시스템 PostgreSQL 경로에는 초기화용 share 파일이 없어 운영 설치를 변경하지 않고 portable 배포본을 구성했다. [EDB PostgreSQL binaries](https://www.enterprisedb.com/download-postgresql-binaries), [OSGeo PostGIS 배포본](https://download.osgeo.org/postgis/windows/pg18/)을 사용했다. PostGIS 3.6.2 ZIP은 기존 manifest의 원본 SHA-256과 일치한다. 새 DB와 Keycloak realm은 전용 합성 fixture다.

## 확인한 결함과 수정

1. **서비스 소유권 확인 누락:** 기존 이름의 서비스는 소유 설치 경로 확인 없이 재설정·제거했고 버전별 옛 이름은 wildcard만으로 제거했다. 현재/옛 서비스의 호스트·spec 또는 NSSM 프로그램·작업 경로·인자를 확인한다. 후보 전체를 변경 전에 검사하며 다른 경로를 거부한다. 격리 설치는 별도 접미사를 사용하고 옛 운영 이름을 열거·제거하지 않는다. 실제 잘못된 DataRoot의 Uninstall 요청은 거부됐고 PID·설정이 유지됐다.
2. **실행 중 업그레이드 재시작 누락:** 이미 Running이면 기존 프로그램이 계속 실행돼 새 spec/환경을 적용하지 않았다. 설치 입력 확인 후 Admin→Server 순서로 중지하고 설정 적용 후 다시 시작한다. 실제 재설치에서 두 서비스의 PID 변경·준비 상태·설정 해시 보존을 확인했다.
3. **시스템 환경변수 상속으로 격리 실패:** 초기 서비스는 머신의 `GEOSERVER_DATA_DIR`을 상속해 전용 native 설정 대신 기존 GeoServer 파일 카탈로그를 읽었다. 기존 파일/DB에 쓰기는 없었다. 해당 실행은 합격 근거가 아니라 `ambient-catalog-diagnostic.json`과 보존 상태에 기록된 실패 진단이다. 서비스 호스트는 Windows PATH/SystemRoot 등 기반 환경을 유지하면서 제품·DB·IdP·Node 실행 설정을 제거한 뒤 전용 환경 파일을 적용한다. 기본·`.bak` 진단 상태도 삭제하지 않고 전용 폴더에 보존했다. 순수 qa 카탈로그로 시작한 뒤 편집을 검증했다.

환경 준비 실패도 구분했다. 처음에는 Admin 의존성 junction 누락으로 시작하지 못해 실제 파일 복사 후 시작 단계만 재개했다. loopback DB는 명시적 `sslmode=disable` 계약으로 연결했다. REST 확장자·연결 선택·지도 초기화·검증 locator 오류는 fixture/검증 도구에서 수정했으며 제품 결함으로 집계하지 않았다. 초기 준비 실패의 receipt는 보존하고 이후 유효한 성공으로 대체했다.

## 새 실제 업무 검증

| 범위 | 결과 |
|---|---|
| 실제 SCM 등록·LocalService 시작·재시작 | PASS; Server readiness와 Admin login 200 |
| 실행 중 재설치·수정 호스트 교체 | PASS; 동일 0.2.4, PID 교체와 기존 설정 해시 보존 |
| 소유 경로 불일치 제거 거부 | PASS; 서비스 PID·설정 동일, 잘못된 DataRoot 생성 없음 |
| 독립 브라우저 프로세스의 실제 SSO 로그인 | PASS; 합성 editor/viewer |
| viewer 직접 피처 쓰기 | 403; 역할 계약이 같은 성공 근거 재사용 |
| 실제 PostGIS 추가·수정·삭제 | PASS; 설치된 Admin API→native WFS→DB |
| 오래된 원본 저장·명시적 덮어쓰기 | 409 FEATURE_CONFLICT; 새 값 보호·잠금 아래 덮어쓰기 |
| 중간 SQL 실패의 일괄 저장 | 오류 반환, 전후 피처 동일; 부분 저장 없음 |
| 화면에서 그리기→속성 적용→저장 | PASS; DB 재조회로 신규 피처 확인 |
| 두 브라우저 화면의 충돌·초안 유지·덮어쓰기 | PASS; 저장 대기 유지, 명시적 저장 후 DB 값 확인 |
| 충돌 초안 버리기·밝은 화면 | PASS; 대기 0건, 다른 브라우저 저장 값 보존 |
| 실제 300초 RP 세션 만료·재로그인 | PASS; 347.275초 후 만료 쿠키 직접 전송 401, login 전환, 실제 SSO 재로그인 200 |
| 전용 서비스 제거 | PASS; config/data/setup/state 파일 14개 해시 유지 |
| 제거 후 DB와 fixture 보존·종료 | PASS; DB JSON 바이트 동일, PostGIS/IdP 종료, 다섯 포트 닫힘 |

밝은/어두운 충돌 화면과 저장·만료·재로그인 캡처는 checkpoint에 해시로 연결한다. 전체 UI 접근성/시각 품질 합격으로 승격하지 않는다.

## 범위와 재개 경계

실제 패키징 등록 스크립트와 SCM을 검증했다. MSI/NSIS 설치 화면, 다른 제품 버전에서의 installer migration, 서명된 배포 패키지, provider-wide logout·고객 federation/MFA, 운영 DB·독립 QA·공식 OGC·출시 승인은 별도다. 동일 판 번호의 수정 호스트 교체·재설치 결과를 버전 간 업그레이드 합격으로 표시하지 않는다.

작업 시작 때 변경 트리는 깨끗했다. 이번 변경은 서비스 호스트·Windows 설치 스크립트·회귀 검사·실행 절차·상태 문서다. 전용 서비스는 제거하고 전용 PostGIS/IdP를 종료했다. 기존 변경과 운영 데이터는 보존했으며, 초기 기존 파일 카탈로그의 읽기 발생은 위에 명시했다. 모든 fixture·실패 진단·체크포인트를 그대로 남긴다.
