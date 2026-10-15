# 피처 저장 응답 유실·중복 재시도·프로세스 중단 복구

- **DEV_VERIFIED_FEATURE_SAVE_RECOVERY** / 2026-10-15. 기준 main `5477eacbe281d77dd703e3b4f195d9cf86a45374`와 미커밋 소스 해시, 소스 버전0.2.8 유지.
- [checkpoint](checkpoint.json), [소스 입력](source-inputs.json), [산출물](artifact-manifest.json), [독립 해시 확인](record-verification.json)이 정본입니다.
- 기존 변경·운영 데이터·검증 원본을 보존했습니다. 버전/태그/설치 패키지/배포/커밋·푸시는 수행하지 않았습니다.

## 구현과 결함 수정

1. 브라우저가 계정/issuer·연결·페이지별 저장 의도(UUID, 변경 목록, 덮어쓰기 선택)를 sessionStorage에 먼저 보관합니다. 실패하면 네트워크 요청을 보내지 않습니다. 응답이 불명확하면 같은 의도를 보존하고 **저장 결과 확인**으로 재개합니다.
2. Admin은 UUID를 계정·전체 연결·요청 지문에 영속 결합합니다. 임시 파일 fsync 뒤 원자적 no-overwrite 링크로 게시하고 기존 기록을 덮어쓰지 않습니다. 다른 계정은404, 연결·내용 변경은409로 DB 요청 전에 차단합니다.
3. Native broker는 정상 WFS 인증·쓰기 정책·레이어 ACL을 유지합니다. 인증 주체와 Admin의 계정/연결 HMAC, 실제 XML과 원본/덮어쓰기 지문을 결합합니다. 조회 전용 쓰기는403, 타 범위 결과는404, 다른 내용은409입니다.
4. PostGIS의 같은 트랜잭션 안에서 피처 변경과 처리 결과를 INSERT합니다. advisory transaction lock으로 같은 키를 직렬화하고 최초 생성 ID·추가/수정/삭제 개수를 보존합니다. SQL 또는 결과 INSERT 실패, 커밋 전 종료는 양쪽을 함께 롤백합니다. 커밋 후 응답 유실은 결과를 재조회합니다.
5. 결과 조회를 새 WFS 잠금과 원본 비교보다 먼저 수행합니다. 이미 저장된 수정/삭제를 다시 적용하지 않으며 이후 타인이 바꾼 값도 덮어쓰지 않습니다. 새 편집에는 기존 충돌 확인과 명시적 덮어쓰기를 유지합니다.
6. 재획득 lockId와 명시적 기본 releaseAction=ALL만 최상위 Transaction 속성에서 정규화합니다. 피처 본문·CDATA·다른 루트 속성의 비슷한 문자열은 계속 지문에 묶습니다. 수정/삭제 복구에서 발생할 수 있는 거짓 본문 충돌을 막는 Debug/Release 회귀를 추가했습니다.
7. 미확정 저장 중 편집·지도 수정/그리기·되돌리기·버리기를 고정합니다. 복구 후 이전 추가 피처를 다시 저장하는 경쟁을 막고, 완료 뒤 대기 변경과 되돌리기 이력을 정리합니다. 같은 계정 재로그인 시 복구하며 다른 계정의 화면에는 표시하지 않습니다.

운영자 DB 준비·Native/Admin 계약·백업 조건은 [프로토콜](PROTOCOL.ko.md), [결과 테이블 SQL](receipt-schema.sql), [기존 durable 잠금 fixture SQL](lock-schema.sql)에 있습니다. 런타임 DDL이나 운영 DB 마이그레이션은 실행하지 않았습니다.

## 게이트와 재사용

| 구분 | 결과와 범위 |
| --- | --- |
| Native Debug | 적용 API/Server/PostGIS/WFS distinct410 PASS·21 ignored. 최초 API17/Server233 PASS 유지, TCP/JWT mock 실패3건만 권한 밖 재개. 미실행 PostGIS25/WFS114·Server bin17 및 최종 정규화1건 PASS |
| Native Release | 전체4개 컴포넌트409 PASS·21 ignored. 최종 정규화1건만 관련 Release 재검증하여 distinct410 PASS |
| Native lint/build | 전체 적용 Clippy 및 변경 Server Clippy, fmt, 최종 Release build PASS. 컴파일/Clippy 오류 수정 뒤 실패·무효화 단계부터 재개 |
| Admin | 최초 전체 root250 PASS 유지 + 신규 영속 admission3 PASS + 해시 확인한 기존 server2 재사용 = distinct255 PASS |
| Admin lint/build | 전체 및 변경 editor/admission lint, 최종 production build/TypeScript PASS. 파일 EPERM 뒤 실패 단계 재개. 최종 저장 의도 변경만 빌드를 무효화 |
| REST 목록 | 실제 라우터와173개 REST/GWC 경로·메서드 생성 목록 대조 PASS. 전체 endpoint의 실제 수용 완료를 뜻하지 않음 |
| 실제 통합 | 독립 Chromium 2개와 소유 Server/Admin/PostGIS/proxy에서 distinct18 사례 PASS. 데이터 원자성·프로세스 kill·재로그인·실제 테마/390px 포함 |

명령·시간·종료 코드는 [gates](gates.json), 실패를 포함한 원본 바이트는 [gate records](gate-records.json)에 있습니다. 성공 로그만 재사용 근거로 삼지 않고 현재 소스·산출물·근거 해시를 재확인했습니다. Node 단위 테스트에는 별도 Debug/Release 개념이 없어 명령 이름만 바꿔 중복 실행하지 않았습니다. 실제 브라우저 검증은 최적화 산출물입니다.

[인증 입력7개/동일 의존성 그래프](unchanged-auth-reuse.json)와 [기존 server2](admin-server-reuse.json)를 확인했습니다. 이전 실제300초 만료 검증을 재사용했고, 이번 UI401은 쿠키를 제거한 비인증 요청입니다. 이후 실제 로그인과 같은 탭 복구·계정 전환은 새로 검증했습니다. 이번 실행을 새 IdP/TTL 경과 검증으로 보고하지 않습니다.

## 실제 시나리오 18개

[개별 결과](browser-results.json)는 Native SHA `a13692429cfc3727ff212e8ef019f88fe5f76e15ceb18828deb9a0eb274c40d2`, Admin entry SHA `64aaa691ee328896d061353d99aebe34be770160d2ca73452fb26b19e6e55ac2`에 결합됩니다. 전체 standalone 파일은 별도 manifest로 검증했습니다.

1. 추가 커밋 후 응답 유실 →503 → 같은 키로 최초 생성 ID 복구, 반복에도1행.
2. 같은 키의 다른 본문409, 타 계정404, viewer403, stale owner409, 기존 기록 불변.
3. Native 직접 조회의 타 broker scope404와 Native reader 쓰기 정책403.
4. 선택 연결을 바꾼 기존 키는409, Admin admission 파일 불변.
5. 두 독립 editor 브라우저의 같은 추가 요청은 같은 결과,1회 커밋.
6. durable PostGIS 잠금을 설정한 환경에서도 새 추가의 응답 유실과 동시 재시도1회 커밋.
7. 수정 응답 유실 뒤 타인의 SQL 변경 → 원래 결과만 재생, 새 값을 덮어쓰지 않음.
8. 삭제 응답 유실 → 최초 deleted=1 재생, 반복 삭제/복원 없음.
9. 두 editor 브라우저의 원본 충돌409·영수증 미생성, 새 키의 명시적 덮어쓰기 성공.
10. 배치 중 SQL 제약 실패 → 전체 행/결과0, 제약 복구 후 같은 의도 전체 성공.
11. 결과 테이블 INSERT 제약 실패 → 먼저 실행한 피처 INSERT도 롤백, 복구 후 같은 키 성공.
12. 결과 테이블을 보존한 채 잠시 이름 변경 →503·피처 미생성, 테이블 복원 후 성공.
13. 커밋 뒤 실제 Admin 종료 → 같은 산출물 재시작 → 같은 결과·1행.
14. 커밋 뒤 응답 유실 상태에서 실제 Server 종료 → 재시작 후 결과/ID 유지·1행.
15. 실제 SQL 실행 중 Server 종료 → 데이터/결과0, backend 종료와 트랜잭션 잠금 해제 확인 후 같은 키 성공.
16. 실제 UI의 미확정 의도 → 인증 없는401 → 다른 계정에 미노출 → 원래 계정 재로그인·같은 탭 복구1회. 편집/버리기 비활성 확인.
17. sessionStorage 보관 실패 → 요청0·DB행0, 초안 유지와 새로고침 후 복원.
18. 앱의 실제 밝은 테마 단추·390px 미확정 저장 화면, 가로 넘침 없음, 결과 확인 후1행.

초기5건은 durable 잠금 미설정 환경에서 실행됐습니다. 수정 단계의 LockFeature400은 fixture 누락임을 진단했고, 기존 잠금 DDL/설정을 보완한 뒤 동일 앱 bytes를 재사용했습니다. 6번이 영향을 받는 삽입/동시 재시도 경계를 다시 확인하며, 6번을 포함한 후속13건은 잠금 설정 환경에 결합됩니다. 원본 [초기5건](browser-results-pre-locks.json), 당시 process receipt와 실패 로그도 보존했습니다.

최초 `editor-light.png`는 media emulation만 적용돼 실제로는 어두운 화면이었습니다. 이 파일을 밝은 테마 합격에서 제외하고 보존했습니다. 실제 밝은 테마 근거는 [pending-relogin-light](pending-relogin-light.png), 모바일은 [pending-mobile-light](pending-mobile-light.png), 어두운 복구 화면은 [pending-relogin-dark](pending-relogin-dark.png)입니다. headless Chromium UI 검증이며 설치본/물리 모바일 QA는 아닙니다.

## 격리·최종 상태

PostgreSQL18.0/PostGIS3.6의 기존 vendor binary를 식별해 새 클러스터 `resources/verification/feature-save-recovery-20261015/postgis`, DB/user `geo_edit_recovery`, `qa_publish.points`를 사용했습니다. [현재 vendor 해시](vendor-inputs.json), [DB 결과](database-outcomes.json), [원본 행](original-row.json)을 보존했습니다. loopback 포트는 Admin3267/Native6868/proxy6869/DB5567입니다.

최종 DB13행·처리 결과16건, 활성 token/feature/mutation 잠금0건입니다. 원본 `id=1,name=preserved,SRID=4326;POINT(127 37)`은 정확히 유지했습니다. [종료 확인](shutdown.json)에서 소유 프로세스 네 개와 포트 종료를 확인했습니다. DB·상태·의도·최종 실행 파일·기존 근거는 삭제하지 않았습니다. [근거 manifest](evidence-manifest.json), [Admin 의도 파일 해시](admin-intents.json)로 연결합니다.

## 제한

단일 Native Server와 한 PostGIS DB에서 정상 저장소의 Admin/Server 프로세스 종료를 검증했습니다. PostgreSQL 자체 프로세스 crash·전원 단절·저장장치 손상·전체 DB 과거 복원, 독립 다중 DB/노드/공유 FS는 미검증입니다. 실제 데이터는 EPSG:4326 점 테이블이며 모든 geometry/CRS/backend를 합격으로 확대하지 않습니다.

안정된 계정/issuer·Admin 비밀 키·연결·Native 주체와 Admin admission/DB 결과/데이터의 일관된 보존이 전제입니다. 결과 자동 삭제/만료·강제 취소·이미 커밋된 편집 되돌리기·브라우저 프로필/장비 이관은 포함하지 않습니다. 원자적 결과는 행 변경 및 counts/IDs이며 기존 후속 버전 이력·메트릭까지 원자적이라고 주장하지 않습니다. Native 직접 호출은 lockId 없는 lookup을 먼저 사용합니다. 기존 `/wfs` 일반 클라이언트가 자동으로 멱등성을 얻는다는 주장도 하지 않습니다.

운영 DB/고객 IdP·설치/패키지·서명/게시·독립 QA·출시·커밋/푸시는 이 작업의 범위가 아닙니다. 설치 패키지 생성·시험은 사용자 담당 원칙을 유지했습니다.
