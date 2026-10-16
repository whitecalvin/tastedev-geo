# 복원 일관성 구현·격리 검증 결과

상태는 **DEV_VERIFIED_RESTORE_CONSISTENCY**다. 기준 main `2c40677`(0.2.10) + 이번 미커밋 입력에 대한 개발 검증이며 현재 커밋의 설치/배포/독립 QA 합격으로 바꾸지 않는다. [입력](source-inputs.json), [산출물](artifact-manifest.json), [로그](gate-records.json), [재사용 범위](reuse-delta.json)가 정본이다. 판 번호·태그·설치 자산·운영 데이터·공통 도구·Git 게시를 변경하지 않았다.

## 구현과 확인된 수정

- 운영자 등록 테이블·논리 DB identity·열/제약식/인덱스 정의·전체 행 SHA256 다중집합·소유 serial/identity 시퀀스 현재값/호출 여부를 명세로 기록한다. PostgreSQL jsonb::text UTF8의 SHA256을 DB 백업과 별도로 보관하고 제출해야 한다. DB의 hash를 자동 승인하지 않는다.
- recovery 행 잠금과 고정 목적의 운영자 설치 SHARE 잠금 함수로 등록 목록과 대상들을 고정한다. capture는 maintenance에서만 허용된다. verify와 resume은 같은 트랜잭션 안에서 다시 계산하고 비교한다. 불일치면 needs_verification과 원인·관측 명세·새 revision/감사를 원자적으로 기록한다. SQL/권한/중단 오류는 롤백되며 자동 재실행하지 않는다.
- 애플리케이션은 registry/결과 수정·DDL·소유권·superuser/BYPASSRLS 없이 실행한다. helper의 인자 없는 SECURITY DEFINER, 고정 search_path, 완전 수식 이름과 식별자 인용, PUBLIC EXECUTE 취소를 실제 최소 역할로 검증했다. 등록된 일반 영속 테이블만 지원하고 RLS/상속/분할을 거부한다.
- Admin은 명세 기록/내려받기·외부 SHA 명시 입력·불일치 대상과 원인/조치를 표시한다. 기존 관리자/계정/연결/레이어/revision binding을 유지한다. 503의 결과 미확정을 미실행으로 단정하지 않으며 상태를 재조회한다. 상태 조회나 화면 검토만으로 쓰지 않는다.
- **확인된 결함 수정:** 첫 실제 capture는 Rust String을 jsonb 매개변수로 직접 바인딩해 503이었다. 매개변수를 text로 받은 뒤 jsonb로 변환하도록 수정했다. 실패는 상태를 바꾸지 않았다. PostGIS Debug/Release/Clippy·Native만 새 입력으로 갱신했고 최종 실제 capture/복원/재개가 통과했다. 이후 M 누락 검토로 version2 지문을 추가 검증했다.
- **오류 표시 수정:** upstream JSON 문자열을 그대로 안내하던 5xx를 한국어 조치로 정리했다. 응답 유실 후 이미 재개됐을 수도 있으므로 결과 미확정과 재조회로 안내하며 실제 drop-after 사례로 확인했다.

## 검증·재사용

Rust Debug/Release는 각각 고유 **1003 PASS·28 ignored**다. Debug 최초 catalog/compat 105 성공을 유지하고 symlink 권한 실패3개만 같은 실행 파일로 재개했다. compat bins34, 나머지 workspace861을 이어 완료했다. Release workspace1003을 실행했다. 그 뒤 바뀐 PostGIS의 임시/상속 테이블 제한·명세 크기 제한·JSON cast는 최종 exact 해당 패키지 Debug/Release28·ignored13으로 대체 검증했다. 나머지 소스/계약의 유효한 성공 범위는 재사용했다. ignored28을 실행했다고 주장하지 않는다.

전체 workspace all-targets/all-features Clippy와 변경 PostGIS의 최종 Clippy, 최종 Native Release build가 통과했다. fmt도 확인했다. 소스/API 타입 변경이 전체 컴파일에 영향을 주어 최초 전체 게이트를 수행했으며, 이후 PostGIS SQL 문자열과 Admin recovery 오류 처리 두 경로만 달라졌음을 `reuse-delta.json`으로 확인한다. 관련 없는 전체 게이트는 반복하지 않았다.

Admin은 root263 + server2 = **고유265 PASS**다. root의 하드링크 권한 실패4개만 같은 파일로 재개했다. 전체 ESLint와 변경 API 최종 lint, 최종 production build/TypeScript PASS. JS unit에는 의미 있는 Debug/Release 이중 설정이 없어 같은 시험을 두 번 만들지 않았다. 실제 UI/API는 production standalone에서 확인했다. Next가 추가한 type include만 원래 tsconfig로 복원했고 compilerOptions/다른 설정은 동일하다. 이 메타데이터 복원과 문서 수정으로 앱을 다시 컴파일하지 않았다.

## 실제 격리 사례

최종 새 PostgreSQL18/PostGIS 클러스터(5579), Native6898·proxy6899·Admin3297과 독립 Chromium2개를 사용했다. Runtime의 ambient 제품/DB/IdP 설정을 제거하고 전용 cwd/.env/상태 경로·최소 역할 URL을 명시했다. 컴파일/unit은 기존 개발 환경 계약을 사용했으며 전체 테스트가 운영 환경 변수와 무관했다고 확대하지 않는다. 고객 IdP를 새로 시험한 범위가 아니다.

최종 동일 Native SHA256 `2526c26ee8eb1fc0747afb86fb0365658de3be09afa11386cc5e30054b9657b1`, Admin BUILD_ID `AAuZewU8N5ouOaYkn_AvI`로 **업무15 + UI2 = 고유17 PASS**다. [최종 사례](browser-results-final.json)는 이전 지문 단계의 사례를 합산하지 않는다. 이전16사례는 M 누락이 있어 최종 근거로 재사용하지 않고 별도 보존했다. 최종 명세는 version2/rowEncoding=postgres-record-text-v2다.

1. 실제 최소 역할의 non-superuser/non-BYPASSRLS·결과 UPDATE/DELETE 및 registry UPDATE 불가, helper EXECUTE 가능. 미로그인401, viewer/editor 관리자 제어403, Native reader capture403, 다른 owner409.
2. 초기 쓰기 차단 → 명세 capture/export → 새 세대/외부 설정 재시작 → verify/resume. viewer 쓰기403, editor 실제 저장 후 피처2행/결과1개를 같은 logical SQL backup으로 보존.
3. 별도 DB에 실제 일관 복원, 새 세대/재시작/MATCH. 두 관리자 브라우저의 같은 revision 동시 resume은200/409. 새 저장 가능·옛 세대 저장 거부.
4. 데이터 내용 변경 복원본은 CONTENT_MISMATCH로 닫힘.
5. 결과 삭제 복원본은 CONTENT_MISMATCH로 닫힘.
6. 열 default 변경 복원본은 CONTENT_MISMATCH로 닫힘.
7. 소유 시퀀스 현재값 변경 복원본은 CONTENT_MISMATCH로 닫힘.
8. 존재하지 않는 등록 대상은503·revision 불변·쓰기 거부.
9. M 측정값만1→2로 바뀐 복원본은 CONTENT_MISMATCH로 닫힘. 기존 JSON 표현은 같지만 measured 테이블의 레코드 지문만 달라짐을 최소 역할로 대조.
10. resume COMMIT 뒤 proxy 응답 유실은503/미확정 안내, 재조회 normal/MATCH. 미실행이라고 표시하지 않음.
11. 잘못된 외부 hash와 누락 manifest는 각각 BASELINE_MISMATCH/MISSING_MANIFEST·쓰기 거부.
12. verify 통과 뒤 직접 fixture 변경을 주입하면 resume에서 다시 검사해 닫힘.
13. 실제 최소 역할의 결과 SELECT를 취소하면503·revision 불변. 권한만 복구하면 점검 가능·한글 조치 확인.
14. 실제 검사 SQL의 Lock 대기를 관찰한 뒤 소유 Native 종료. verified 커밋 없음·기존 revision 보존, 재시작 뒤 해당 revision 점검 성공.
15. 등록 대상100001행은409·닫힌 상태 유지.
16. 실제 Admin 불일치/조치·외부 hash 빈 값의 점검 비활성·명시 입력·명세 download·390px overflow 없음·키보드·DB 무변경.
17. 같은 빌드/DB를 다시 열어 색 전환 종료 후 밝은/어두운/390px 캡처만 보완. 기존 업무 검사는 반복하지 않음·DB 무변경. stable 이미지3개를 직접 시각 검토했다.
## 실패와 근거 보존

최종 무결성 검토에서 일반 소수 좌표는 JSON에서도 보존됐지만 geometry M1/M2는 같은 JSON이 되는 결함을 확인했다. 행 직렬화를 t::text로 바꾸고 version2/rowEncoding을 명세에 포함했다. 기존 DB·백업·소스/도구/산출물은 첫 verification 경로와 guide-before-row-encoding에 보존했으며, 별도 exact 경로/포트/새 클러스터/새 백업으로 전체 영향 업무를 다시 검증했다. Admin 소스·설정·산출물은 같아 재컴파일하지 않았다. 이전 version1 명세는 새 점검에서 일치하지 않아 재개할 수 없다. 이는 복원본에서 새 기준선을 만들어 승인하는 기능이 아니다.

샌드박스 TCP/하드링크/symlink 및 Turbopack 자식 프로세스 생성 실패는 근거를 보존하고 해당 단계만 제한 밖에서 재개했다. 빌드 프로세스 종료 시도의 소유권 guard는 실패해 실제 종료하지 않았으며 Turbopack은 자체 오류로 끝났다.

초기 Admin 출력과 실행 경로를 공유한 재빌드는 EBUSY 정리 중 실패했고 초기 산출물 일부가 정리되었다. 남은 파일은 `admin-incomplete-before-error-message`에 보존했지만 초기 BUILD_ID 전체 보존/재사용은 주장하지 않는다. 초기 권한 사례는 역사 자료로 분리하고 별도 final2 출력의 최종 산출물로 재실행했다. 이후 완전한 중간 final 출력과 최종 final2 출력, 두 Native 사본을 보존했다. 이것은 기존 과거 검증 폴더의 손실이 아니다.

유실 주입기는 수정 파일이 실행 중 proxy에 반영되지 않아 처음에는200을 받았다. 그 실패와 커밋 결과를 보존했다. 소유 proxy만 재시작한 뒤 통과 사례를 건너뛰고 실패한 유실 사례부터 재개했다. 앱 재컴파일은 없었다. UI 초기 밝은 캡처는 색 전환 중이어서 최종 stable 캡처로 보완했다. 원본도 보존한다.

이전 산출물7445개·원본 근거129개와 이전 guide 파일은 해시 불변이다. [보존](prior-preservation.json)을 참조한다. 새 source DB의 원본은 백업에 preserved/id1/POINT(127 37)로 남아 있으며 불일치 주입은 별도 복원 DB에서만 했다. 마지막 화면 대상 changed_after_verify는 의도적으로 이름을 바꾼 **닫힌 fixture**이며 피처2/결과1·활성 잠금0이다. 이것을 원본 전체 불변으로 표시하지 않는다. 최소 역할로14개 격리 DB를 읽어 원본 id1 보존·M 차이만의 거부·활성 잠금0을 기록했다(database-outcomes.json). 앱 종료 후 PG만 읽기 전용 재개하고 다시 종료했으며 최종 shutdown-after-readback에서 소유4포트 종료를 확인했고 모든 DB·백업·의도·실패·산출물을 보존했다.

## 범위와 다음 인계

[운영 절차와 제한](PROTOCOL.ko.md)이 필수다. 모든 보호 대상의 명시 등록·외부 작성자 중단·일관 백업·외부에 새 세대/명세 보관·재시작·검사/명시 재개가 필요하다. 명세가 없던 과거 백업에 임의 capture로 신뢰를 부여하지 않는다. SHA는 canonical jsonb payload의 지문이며 다운로드 pretty JSON 파일의 checksum과 다르다.

최대32테이블·테이블당100000행/16MiB·명세256KiB·5초 lock/10초 statement/20초 snapshot 제한이다. 실제 초과 시험은 행 한도다. 다른 한도/미지원 형태는 코드/정적 범위이며 각각의 실제 초과 시험을 했다고 주장하지 않는다. 같은 PG/PostGIS/형식 계약을 전제로 하며 트리거·함수/사용자 정의 형식 구현·collation 구현·권한·비소유 시퀀스·외부 파일·미등록 데이터·대형 DB/물리 손상/PITR/다중 노드·고객 IdP·전체 접근성·독립 QA·설치·출시는 인증하지 않는다. 현재 소스는 미커밋이므로 READY_FOR_QA/QA_VERIFIED가 아니다.
