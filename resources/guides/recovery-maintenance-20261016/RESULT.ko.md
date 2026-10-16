# 복구 유지보수·차단 초안 비교 검증 결과

상태는 **DEV_VERIFIED_RECOVERY_MAINTENANCE**다. 기준 main `d7c415ff6fa8c65ef6ac704d13e003b4350a5275`와 이번 작업 소스의 해시는 [checkpoint](checkpoint.json), [최종 입력](source-inputs.json)에 기록한다. 소스 판 번호는 0.2.9이며 이번 작업에서 버전·태그·설치 자산·서명·게시·커밋·푸시를 변경하지 않았다. 설치 패키지 생성과 시험은 사용자 담당이다.

## 구현과 수정

- PostGIS의 영속 상태를 정상 → 복구 중 → 검증 필요 → 검증 통과 → 정상으로 전환한다. 진행 중 저장의 공유 행 잠금이 풀린 뒤 유지보수 상태를 커밋하므로 수락된 쓰기의 완료/롤백과 후속 쓰기 차단이 연결된다. 복구 설정을 사용하는 표준 WFS 쓰기에도 같은 DB 트랜잭션 검사를 적용한다.
- 관리자 제어는 revision CAS와 DB 행 잠금으로 직렬화한다. 상태·세대·수행자 해시·시각·결과는 같은 트랜잭션에 기록하며 감사 기록 실패도 전체 롤백한다. 확인되지 않은 제어 요청이나 SQL/COMMIT은 자동 재실행하지 않는다.
- Admin에 운영자 상태 조회·쓰기 중단·세대 전환·점검·명시적 재개를 추가했다. **확인된 결함 수정:** revision만 보내면 조회 뒤 선택 연결이 달라졌을 때 다른 대상에 요청할 수 있어 계정·전체 연결·레이어·revision을 서명한 binding을 추가했다. 변경된 대상은 Native 전송 전에 거부한다.
- 차단된 이전 세대 요청을 본인·현재 연결·레이어 기록으로 확인하고 원본·요청 변경·현재 피처를 비교한다. 선택은 모두 해제된 상태로 시작하며, 현재 없는 수정·삭제는 거부한다. 선택한 변경만 새 키·새 세대·덮어쓰기 false로 준비하고 이전 의도는 엄격한 계정/연결/탭 저장소에 보존한다. 준비만으로 쓰지 않는다.
- **확인된 결함 수정:** 새 의도만 갱신하면 이후 충돌 때 대기 목록에 옛 원본이 남아, 재기준한 현재 원본을 대기 목록에도 반영했다. **화면 검토 수정:** 긴 도형 JSON이 현재 속성을 밀어내던 표시를 원본·요청·현재의 별도 구역과 속성 우선 표시로 바꿨다.

## 자동 게이트와 재사용

Rust Debug/Release는 각각 **고유 1,001 PASS·28 ignored**다. 최초 workspace 1,000개 범위의 유효한 나머지 720개와 최종 PostGIS 26개·Server 255개를 연결했다. 초기 Debug의 catalog 23개·compat 82개 성공을 유지하고 symlink 권한 실패 3개, compat bins 34개와 나머지 workspace부터 재개했다. 요청 검증 함수 분리 후 최종 Server Debug의 신규 권한 회귀를 포함해 255개를 확인했다. Release는 workspace 기능 조합의 `--no-run --message-format=json` 산출물 중 변경 두 패키지 281개만 실행했다. 28개 외부 환경 검사는 실행했다고 주장하지 않는다.

workspace all-targets/all-features Clippy와 fmt, 최종 Native Release build PASS. Clippy의 테스트 모듈 배치·함수 길이·테스트의 Default 타입 표기를 수정하고 실패한 게이트부터 재개했다. 경고를 끄거나 시험 기대를 완화하지 않았다. 첫 보조 편집 스크립트가 assertion에서 멈춰 제어 함수 분리 이전의 후속 Server 검증이 시작되었으므로, 해당 로그를 보존하고 분리·권한 회귀가 적용된 최종 Server 검증을 별도로 연결했다.

Admin은 **고유 263 PASS**다. root 259개 중 하드링크 권한 실패 4개만 같은 파일로 재개했고 server 2개·binding 2개를 더했다. 전체 ESLint와 소스 변경 뒤의 해당 파일 검사, 최종 production build/TypeScript PASS. Node 시험에는 별도의 Debug/Release 구분이 없어 같은 실행을 이중 구성으로 꾸미지 않는다.

[게이트 명령/시각/종료/해시](gates.json), [원본 로그 내장본](gate-records.json), [산출물 전체 파일](artifact-manifest.json), [원본 실행 근거](evidence-manifest.json), [재현 도구](harness-inputs.json)를 보존했다. Next 생성 include만 원래 설정으로 되돌렸으며 compilerOptions/exclude는 같음을 확인했다. REST 참조는 173개 route/method/group이 같고 사용되지 않는 sourceSha256 메타데이터만 갱신했다. 이 문서·메타데이터 수정 때문에 앱을 재컴파일하지 않는다. 컴파일된 이전 provenance와 현재 provenance는 [별도 기록](reference-metadata-check.json)으로 구분한다.

## 실제 격리 검증

전용 Windows Native·production Admin·응답 제어 proxy·새 PostgreSQL 18/PostGIS 3.6 클러스터를 프로젝트 `resources/verification/recovery-maintenance-20261016`에 구성했다. 3277·6878·6879·5568은 루프백 전용이다. ambient 제품/DB 환경을 제거하고 소유 경로를 지정했으며 Native cwd에는 빈 .env를 두어 상위 설정 탐색을 막았다. Admin IdP는 명시적으로 비활성화하고 fixture 계정·세션 3,600초를 사용했다. 고객 IdP/실제 세션 만료를 새로 검증한 범위가 아니다.

독립 Chromium 두 개에서 관리자 두 계정·편집자·조회 계정을 사용한 **업무 12개 + 추가 UI 2개 = 고유 14개 사례 PASS**다. [전체 사례/빌드 연결](browser-results.json)을 참조한다.

1. 미로그인 401, 조회·편집자의 관리자 제어 403, Native reader의 직접 제어 403.
2. 초기 유지보수의 저장 거부와 외부 세대가 다른 verify/resume 거부.
3. 새 외부 설정으로 Native 재시작 후 닫힌 상태 보존, 결과 테이블을 보존 이름으로 옮겼을 때 점검 실패·revision 불변, 복구 후 점검/재개.
4. 실제 정상 쓰기로 먼저 유효함을 확인한 표준 WFS XML이 유지보수 중에는 쓰지 못함. 제어 커밋 뒤 응답 유실과 Native 강제 종료/재시작, 실제 PG immediate 재시작 후에도 닫힌 상태 보존.
5. 두 관리자 브라우저가 같은 revision으로 세대를 전환하면 200 하나·409 하나. 감사 이력의 이전 세대 재사용 거부, 옛 키/옛 세대·옛 키/새 세대·새 키/옛 세대 저장 거부.
6. 실제 연결을 추가·선택해 같은 DB/revision에 도달하더라도 이전 binding을 거부. 계정·레이어·revision 변경도 변경 전 거부하며 이전 저장의 연결 전환 조회는 404.
7. 감사 테이블을 보존 이름으로 옮기면 상태 UPDATE까지 롤백되고 정상 상태·revision이 그대로 유지됨.
8. 비교는 읽기 전용이고 타 계정의 이전 의도는 404. 현재 연결의 본인 의도만 비교함.
9. 실제 UI에서 선택한 변경을 새 키로 준비해도 행 수가 늘지 않고 이전 의도를 archive에 보존함.
10. 복원 현재 값을 원본으로 선택한 뒤 외부 동시 수정이 들어오면 실제 WFS 잠금 아래 FEATURE_CONFLICT. 덮어쓰지 않으며 대기 목록의 원본은 검토 당시 값으로 유지됨.
11. 운영자 화면의 밝은/어두운 테마·좁은 폭·키보드와 편집자 제어 거부.
12. 실제 Native INSERT SQL의 지연 중 유지보수 진입이 커밋을 기다리고, 완료 뒤 저장을 거부함. Native 재시작 후에도 차단되며 새 세대 점검·재개까지 확인함.
13. 운영자 좁은 화면의 패널 전용 캡처를 보완하고, 비교 화면 두 테마·키보드 선택을 쓰기 없이 확인함.
14. 표시 수정 뒤의 최종 Admin에서 원본·요청·현재 속성 3개 구역과 실제 값, 두 테마·390px·키보드·DB 무변경을 확인함.

## 산출물·화면 근거 범위

모든 실제 사례는 Native SHA-256 `9f26529812ea3625dacea8169b583a387cee0244850ebe959f0190cad85c2d83`을 사용한다. 최초 13개는 binding 수정까지 포함한 Admin `ExakrSF5Cnie3ToVOeIqT`의 전체 디렉터리를 보존했고, 마지막 표시 사례는 최종 Admin BUILD_ID를 [연결 기록](admin-build-bindings.json)에 명시했다. 공통 server.cjs 해시만으로 서로 다른 빌드를 같은 것으로 보지 않는다.

표시 변경을 역변환하면 이전 컴포넌트 해시와 일치하며 요청·선택·오류·onAdopt 로직은 같다. [layout 재사용 근거](layout-reuse.json)로 기존 업무/충돌 검증을 재사용하고 변경된 표시만 최종 빌드에서 검증했다. 이전/최종 화면을 모두 보존한다. 초기 maintenance-mobile.png는 viewport 아래의 상태/버튼을 포함하지 않으므로 패널 전용 캡처로 보완했다. 최종 [어두운 비교](comparison-dark-final.png), [밝은 비교](comparison-light-final.png), [390px 비교](comparison-mobile-final.png), [390px 운영자](maintenance-mobile-panel-final.png)는 픽셀을 직접 확인했다. 긴 도형은 각 구역 안에서 스크롤한다.

## 보존과 적용 조건

최종 DB는 **4행·처리 결과 2개·활성 token/feature/mutation 잠금 0**이다. id1/name preserved/`SRID=4326;POINT(127 37)` 원본은 동일하다. 감사 이력은 실제 관리자 두 계정을 서로 다른 해시로 식별하며 최종 상태는 외부 세대 일치·normal이다. [DB 대조](database-outcomes.json), [종료](shutdown.json), [과거 근거 보존](prior-preservation.json)을 확인한다. 이전 7,416개 산출물 파일과 170개 원본 근거를 해시로 대조하며 과거 검증을 새 버전의 합격으로 바꾸지 않는다.

전용 환경을 종료하고 DB·두 Admin 전체 산출물·Native·로그·브라우저 의도 snapshot·실패 근거를 보존했다. UI 재개 스크립트의 UTF8 BOM 읽기 실패는 프로세스 시작 전에 발생했으며 원본 기록을 보존하고 스크립트만 수정했다. 운영 DB·IdP·서비스·설치 자산·공통 도구는 변경하지 않았다.

[복구 프로토콜](PROTOCOL.ko.md)의 **모든 작성자 중단·Native 종료·데이터/결과 일관 복원·외부 새 세대 설정·재시작·점검·명시적 재개**가 필수다. 점검은 세대·상태·결과 스키마/조회 권한을 확인하며 백업 내용의 무결성을 인증하지 않는다. 외부 설정과 DB를 같은 옛 값으로 함께 되돌린 복원, 직접 SQL/다른 작성자, 다중 독립 DB/노드, 전원·디스크 손상/PITR, 최소 권한 DB 역할의 수용, 구버전 혼용, 브라우저 프로필 이관·전체 접근성·고객 IdP·독립 QA·설치/배포 합격은 이 결과의 범위가 아니다.
