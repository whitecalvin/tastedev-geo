import fs from 'node:fs';
import {join,resolve} from 'node:path';
import assert from 'node:assert/strict';
const repo=resolve(import.meta.dirname,'../../..'),guide=import.meta.dirname,root=join(repo,'resources/verification/feature-restore-guard-20261016');
const read=n=>JSON.parse(fs.readFileSync(join(root,n),'utf8').replace(/^\uFEFF/,''));
for(const name of ['workspace-debug-remainder','workspace-release-remainder','workspace-allfeatures-clippy','admin-inspection-build','server-reconnect-debug','server-reconnect-release','native-reconnect-build','inspection-tests'])assert.equal(read(name+'.json').exit,0,name);
assert(read('shutdown.json').pass);const cases=read('browser-results.json');assert.equal(cases.length,15);assert(cases.every(x=>x.pass));
const sum=n=>[...fs.readFileSync(join(root,n+'.log'),'utf8').matchAll(/test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored/g)].reduce((a,m)=>({passed:a.passed+Number(m[1]),failed:a.failed+Number(m[2]),ignored:a.ignored+Number(m[3])}),{passed:0,failed:0,ignored:0});
const debug=sum('workspace-debug-remainder'),release=sum('workspace-release-remainder');assert.equal(debug.passed,587);assert.equal(release.passed,587);assert.equal(debug.failed+release.failed,0);
const result=`# 피처 저장 백업 복원·상태 불일치 보호

- **DEV_VERIFIED_FEATURE_RESTORE_GUARD** / 2026-10-16. 기준 main 360257a44b0b038f50ef26b7462d6806e1ed670c + 현재 미커밋 입력, 제품 0.2.8 유지.
- 정본: [checkpoint](checkpoint.json), [프로토콜/복원 절차](PROTOCOL.ko.md), [소스 입력](source-inputs.json), [산출물](artifact-manifest.json), [검증 요약](record-verification.json).

## 구현과 확인된 결함

1. Native의 외부 설정 TASTEGEO_EDIT_RECOVERY_GENERATION, DB recovery 행, Admin/브라우저 저장 의도의 세대가 일치해야 저장한다. 세대 없는 옛 요청이나 세대 변경 요청을 자동 채택하지 않는다. 세대는 Native의 실제 XML 지문에도 포함한다.
2. PostGIS는 같은 데이터/결과 트랜잭션에서 세대를 FOR SHARE로 확인한다. 운영자의 세대 변경은 진행 중 쓰기가 끝날 때까지 기다린다. 조회는 읽기 전용이고 DB/설정/테이블 불일치는 실패로 닫는다. 런타임 DDL/자동 결과 삭제는 없다.
3. Admin에 내 저장 작업 목록과 독립된 GET 상태·결과 조회를 추가했다. 현재 계정/issuer·전체 선택 연결의 기록만 목록에 포함한다. 원래 XML을 영속 보관해 재조회하며 unconfirmed 조회는 execute를 실행하지 않는다. 목록50건/cursor, scan8192 한도를 둔다.
4. 실제 통합에서 빈 Transaction의 TYPENAMES 거부를 찾아 레이어 식별용 generation 전용 descriptor로 수정했다. generation 모드는 파싱 후 실행하지 않는다.
5. 실제 PostGIS crash 후 재시도에서 durable WFS 잠금 저장소의 영구적인 닫힌 Client 재사용을 재현했다. 다음 명시적 작업 전에만 5초 한도로 재연결하고 기존 테이블을 확인한다. 실패한 SQL/COMMIT을 자동 재실행하거나 정상 lease를 지우지 않는다. 같은 장애를 수정 Native로 다시 재현해 복구를 확인했다.
6. 공통 HTTP 클라이언트가 409를 예외로 반환해 조회 상태 분기가 도달하지 않는 문제를 수정했다. 전용 읽기 전용 inspection helper와 회귀2개로 blocked/unavailable/unconfirmed를 구분한다.

## 검증과 재사용

| 게이트 | 결과 |
| --- | --- |
| Rust Debug/Release workspace | 각각 distinct999 PASS·28 ignored. 영향5개412/22와 나머지587/6을 합산. 프로젝트 MASTER_IMPLEMENTATION_PROMPT.md:73에 따라 전체 workspace 범위를 충족하되 이미 유효한 패키지를 exclude하여 반복하지 않았다. |
| Rust lint/build | workspace all-targets/all-features Clippy -D warnings, fmt 및 최종 Native Release build PASS. lock 의존성 변경 후 Server Debug/Release254개씩과 해당 lint/build만 갱신했다. |
| Admin | distinct259 PASS: root255 + inspection 신규2 + 입력/의존성/원본 로그 해시 확인한 기존 server2. 최초 하드링크 권한 실패4개와 바뀐 예외 계약1개는 해당 파일만 재개했다. inspection 변경 후 관련16개가 통과했다. |
| Admin lint/build | 전체 lint와 변경 경로 lint, 최종 production build/TypeScript PASS. 별도 Debug/Release 단위 모드는 없다. |
| 실제 통합 | 독립 Chromium 2개, Server/Admin/PostGIS/proxy의 15개 사례 PASS. 밝은/어두운/390px와 동일 브라우저 계정 전환 포함. |
| 문서/REST metadata | Native 경로173개 불변. REST reference의 sourceSha256만 현재 소스로 갱신했다. 소비자는 routes만 사용하며 배열 불변을 확인해 앱 재컴파일 없이 provenance 계약 검사를 수행했다. |

원본 명령/시간/실패는 [gates](gates.json), 원본 로그 바이트는 [gate records](gate-records.json)에 있다. TCP/JWT 소켓 권한 실패3개는 동일 Debug 바이너리로만 재개했다. 나머지 컴포넌트와 Node 검사 성공을 반복하지 않았다. TypeScript 설정은 Next가 추가한 이 작업 전용 include만 확인 후 원본으로 복구했고 compilerOptions/exclude는 동일하다.

초기 Next compile 정체, Notice 필수 속성 누락, 실행 중 standalone의 EBUSY, UI 검증 locator 오류, Windows pg_ctl 자식 출력 핸들 정체, 백업 메타데이터/게이트 파일명 충돌 및 Admin 재빌드 중 helper의 PID 기록 실패도 보존했다. fixture/helper 문제와 제품 결함을 구분했다. 성공한 initdb·PG 재시작·실제 crash·백업은 해당 실패 때문에 다시 만들지 않았다. source 백업 snapshot 기록은 파일명 충돌 뒤 변경 없는 원본 DB에서 재구성했고 별도 복원의 전체 행/결과와 대조했다.

## 실제 15개 사례

[개별 결과](browser-results.json):

1. 외부/DB 세대 검증 후 generation 준비.
2. 추가 커밋 응답 유실 → 조회로 최초 결과/ID 복구 → 재전송에도1행.
3. 본인 목록/상세만 노출, 다른 계정404·viewer 쓰기403.
4. SQL 거부 뒤 unconfirmed 조회와 없는 metadata 조회가 쓰기를 실행하지 않음.
5. 실제 피처 SQL 실행 중 운영자 세대 UPDATE가 lock timeout으로 기다림, 원래 세대/커밋 유지.
6. 세대 없는 요청·기존 키의 변경 세대 거부, 데이터 미변경.
7. 실제 내 저장 작업 밝은/어두운/390px·같은 브라우저의 다른 계정 로그인 후 이전 작업 미노출.
8. 실제 피처 SQL 중 PostGIS immediate 중단 → 데이터/결과0·advisory0 → 동일 키 명시적 재시도1회. Native 재시작 없이 DB 연결 복구.
9. crash 전에 완료된 다른 작업도 PG 재시작 후 최초 결과 유지·중복 없음.
10. 외부 세대2/DB 세대1 불일치 → 준비503·옛 실행 거부.
11. 별도 DB에 동일 백업을 일관 복원하고 세대2 적용 → 옛 요청 거부·새 편집1회.
12. 최종 Admin의 실제 blocked 상태 표시·조회 후 DB 행 수 불변.
13. 과거 Admin admission snapshot으로 바뀌어 메타데이터가 없는 완료 작업도 Native 결과로 복구, 중복 없음.
14. 별도 불완전 복원 DB의 결과 테이블을 이름 변경해 보존 → 옛 요청 차단·새 쓰기 거부.
15. 보존한 결과 테이블을 되돌린 뒤 명시적인 같은 의도 재시도1회, 이후 조회/반복에도1행.

초기7개는 재연결 수정 전 Native, 이후8개는 수정 Native다. 초기9개는 inspection helper 수정 전 Admin, 이후6개는 최종 Admin이다. 각 사례의 Native SHA, 보존한 두 standalone 전체와 BUILD_ID, 게이트 순서를 함께 대조한다. 공통 server.cjs entry SHA만으로 서로 다른 Admin 빌드를 동등하다고 판단하지 않는다. [Admin 빌드 연결](admin-build-bindings.json), 전체 artifact manifest가 정본이다. 전·후 코드 차이의 영향 범위에 맞춰 초기 세대/계정/UI 검증을 보존하고 새 연결 복구·복원·blocked 조회를 변경 산출물에서 추가했다.

인증/session/계정/연결 입력7개와 동일 package/lock 및 기존 server2 로그를 해시로 확인했다([reuse](reuse.json)). 이전 실제300초 만료 근거를 인증 경계에 재사용하며 이번 작업을 새 IdP/TTL 수용으로 승격하지 않는다.

## 격리·보존

새 클러스터 resources/verification/feature-restore-guard-20261016/postgis와 기존 해시 확인 vendor PostgreSQL18.0/PostGIS3.6을 사용했다. Runtime 환경은 ambient GEOSERVER/PG/TASTEGEO 설정을 제거하고 소유 경로·loopback 포트3267/6868/6869/5567을 명시했다. 단위 검사의 기존 GEOSERVER_HOME/DATA_DIR fixture 환경과 실제 격리 업무 환경을 구분한다.

최종 source DB4행/결과3개, consistent DB5행/결과4개, incomplete 복구 DB5행/결과4개. 세 DB의 id1/name preserved/SRID4326 POINT(127 37)은 정확히 유지했고 source DB 전체 데이터·결과는 백업 시점과 동일하다. 활성 lease/feature/mutation 잠금0, 소유4개 포트/프로세스 종료를 확인했다. [DB 대조](database-outcomes.json), [종료](shutdown.json), [백업 snapshot](backup-snapshot.json)을 참조한다. 세 DB·백업·기존/복원 Admin 상태·이전/최종 산출물·로그는 모두 보존했다.

## 적용 조건과 한계

복원 전 모든 쓰기와 Native를 중단하고 **외부 설정과 DB를 새 UUID 세대로 맞추는 운영 절차가 필수**다. 데이터/결과의 같은 snapshot과 Admin 기록을 보존한다. 외부 설정까지 같은 옛 세대로 되돌리거나 세대 갱신을 생략한 복원을 자동 탐지한다고 주장하지 않는다. 임의의 데이터/결과 일부 손상·수동 재작성 요청을 인증하는 기능이 아니다.

단일 Native·DB와 정상 저장소의 실제 PG immediate crash/논리 백업 복원이다. 전원/디스크 손상·PITR/WAL archive·다중 DB/노드·공유 filesystem·모든 geometry/CRS·최소권한 DB역할 수용·고객 IdP는 미검증이다. 테스트는 EPSG4326 점 테이블이다. identity sequence 예약은 PostgreSQL 특성상 롤백되지 않아 ID 간격이 생길 수 있으며 커밋된 최초 ID와 데이터/처리 결과를 보장한다. 후속 버전 이력·메트릭까지 원자적이지 않다. 기존 표준 WFS 요청의 자동 멱등성·완료 편집 되돌리기·기록 자동 삭제·장비 이관은 포함하지 않는다.

기존 변경·운영 데이터·공통 도구·설치 자산을 보존했다. 버전/태그/설치 패키지/서비스 설치/서명/배포/독립 QA/커밋·푸시는 수행하지 않았다. 설치 패키지 생성·시험은 사용자 담당이다.
`;
fs.writeFileSync(join(guide,'RESULT.ko.md'),result);
const section=`## Current 0.2.8 feature restore guard — 2026-10-16

기준 main 360257a + 현재 미커밋 입력은 DEV_VERIFIED_FEATURE_RESTORE_GUARD입니다. 외부 Native 설정·PostGIS·Admin/브라우저 의도에 복구 세대를 고정하고 옛/불일치 요청을 차단합니다. Admin의 본인 작업 목록과 읽기 전용 상태/결과 조회를 추가했으며, 실제 PG crash 후 durable WFS 잠금 Client가 닫힌 채 남는 결함을 제한 시간 내 재연결로 수정했습니다. SQL/COMMIT 자동 재실행은 없습니다.

Rust workspace Debug/Release 각각 distinct999 PASS·28 ignored(유효한 영향5개412 + 추가587 재사용/합산), all-targets/all-features Clippy/fmt와 최종 Native Release build PASS. Admin distinct259 PASS·전체/변경 lint·최종 production build/TypeScript PASS. 실제 격리15개 사례로 PG crash/재시작·일관/불일치 복원·과거 Admin 기록·계정 격리·세대 변경 경합·실제 blocked UI를 검증했습니다. 이전/최종 산출물과 전체 Admin BUILD_ID/파일을 보존해 정확한 단계로 연결합니다.

[현재 결과/제한](resources/guides/feature-restore-guard-20261016/RESULT.ko.md)과 checkpoint가 정본입니다. source/consistent/incomplete DB 원본 행 보존·source 전체 snapshot 불변·활성 잠금0·소유4개 프로세스/포트 종료. 복원 전에 외부 설정과 DB의 세대를 새 UUID로 바꾸고 데이터/결과를 함께 복원해야 합니다. 같은 옛 외부 설정까지 되돌린 복원의 자동 탐지·손상/PITR/다중노드·고객 IdP·독립 QA·설치/출시 합격은 주장하지 않습니다. 버전0.2.8과 설치 자산 유지, 설치 패키지 작업은 사용자 담당입니다.

`;
for(const name of ['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md']){const path=join(repo,name),s=fs.readFileSync(path,'utf8'),cut=s.indexOf('\n');fs.writeFileSync(path,s.slice(0,cut+1)+'\n'+section+s.slice(cut+1).replace('## Current','## Historical'));}
const admin=join(repo,'apps/admin/IMPLEMENTATION_STATUS.md'),s=fs.readFileSync(admin,'utf8'),cut=s.indexOf('\n');fs.writeFileSync(admin,s.slice(0,cut+1)+'\n'+section.replaceAll('resources/guides/','../../resources/guides/')+s.slice(cut+1).replace('## Current','## Historical'));
fs.appendFileSync(join(repo,'apps/admin/docs/API_CAPABILITY_MATRIX.md'),'\n## 피처 저장 복원 보호 (0.2.8 개발 검증)\n\n복구 세대 준비·옛 요청 차단·본인 저장 작업의 GET 목록/상태/결과 조회를 추가했습니다. 읽기 전용 조회는 결과가 없어도 쓰지 않습니다. 실제15개 격리 사례와 적용 조건은 [복원 보호 결과](../../../resources/guides/feature-restore-guard-20261016/RESULT.ko.md)를 따릅니다. Native REST 경로 수173은 그대로이며 Admin 전용 GET API와 구분합니다.\n');
const checkpoint={status:'DEV_VERIFIED_FEATURE_RESTORE_GUARD',baseline:'360257a44b0b038f50ef26b7462d6806e1ed670c',version:'0.2.8',uncommitted:true,gates:{rustDebug:999,rustRelease:999,ignoredEach:28,adminDistinct:259,browserDistinct:15,clippy:'PASS workspace all-targets all-features',fmt:'PASS',nativeReleaseBuild:'PASS',adminProductionTypesBuild:'PASS'},preservation:read('database-outcomes.json'),shutdown:read('shutdown.json'),scope:'Single Native/PostGIS, operator-coordinated new-generation logical restore; no power loss/corruption/PITR/multinode/installer/release/independent QA',next:'No automatic next implementation; review source-bound evidence. Commit/push only on user request.'};fs.writeFileSync(join(guide,'checkpoint.json'),JSON.stringify(checkpoint,null,2)+'\n');
fs.appendFileSync(join(guide,'TASK.md'),'\n- DEV_VERIFIED_FEATURE_RESTORE_GUARD: 승인 범위 구현·실제15개·필수 workspace 게이트 완료. RESULT.ko.md/checkpoint.json 참조. 원본/상태/산출물/근거 보존, 설치·운영·커푸 없음.\n');
console.log('Source-bound result and current status documents written');
