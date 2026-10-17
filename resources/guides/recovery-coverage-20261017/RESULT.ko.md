# 편집 대상과 복구 점검 등록 대조 결과

**DEV_VERIFIED_RECOVERY_TARGET_COVERAGE** · 기준 main `6dd4e05` / 0.2.11 + 현재 미커밋 소스. 개발 산출물의 격리 검증이며 설치·출시·독립 QA 합격이 아니다. 버전·태그·설치 자산·운영 데이터를 변경하지 않았다.

## 구현과 보완

- 지도 Layer 목록 대신 WFS가 실제로 발행하는 Feature Resource 전체의 PostGIS 스키마·실제 테이블을 대조한다. 지도 Layer 항목을 지워도 남는 WFS 피처를 누락하지 않는다. SQL virtual table은 어댑터의 읽기 전용 계약으로 제외한다. 여러 이름이 같은 테이블을 가리키면 각각 매핑하고 물리 테이블 지문은 한 번만 계산한다.
- version3 명세에 전체 카탈로그 지문과 피처별 연결 지문·테이블 매핑을 포함한다. 연결 문자열·비밀번호는 반환하지 않는다. 등록 누락은 TARGETS_MISSING, 명세 이후 카탈로그/연결 변경은 CATALOG_CHANGED로 재개를 차단한다. capture 누락은 maintenance를 유지해 원본의 등록을 보완할 수 있다. verify/resume은 needs_verification으로 닫힌다.
- REST 발행/설정, 데이터 디렉터리 자동 재적재, 공유 상태 설치와 복구에 같은 async mutation gate를 적용한다. 동기 snapshot 잠금을 DB I/O 동안 유지하는 중간 설계는 제거했다. HTTP 단절에도 제한된 복구 작업이 COMMIT 결과까지 gate를 보유하며 상태 재조회로 결과를 확인한다.
- Admin은 원인·조치·누락 테이블·현재 피처 매핑과 catalog 불일치를 표시한다. 기존 관리자 권한·계정/연결/레이어/revision binding·외부 세대/명세 SHA 조건을 유지한다. 등록 DDL이나 권한 확대를 자동 수행하지 않는다.

## 실제 격리 검증 — 고유12 PASS

Native SHA256 `ce655bad68574a84edd576b487eed703af110a7b4af83b3fd40920ccebe33920`, Admin BUILD_ID `HBtQtgHZw214P9_0xloK3`의 같은 산출물을 사용했다. PostGIS5589 · Native6908 · proxy6909 · Admin3307, 전용 데이터/카탈로그/상태 경로와 제품·DB·IdP ambient 변수를 제거한 runtime이다. 일반 compile/unit은 기존 개발 환경 계약이며 모든 unit 환경 변수가 제거됐다는 뜻은 아니다.

1. 실제 최소 DB 역할의 non-superuser/non-BYPASSRLS/non-create와 registry UPDATE 불가. 미로그인401, viewer/editor 복구 제어403, Native reader403, 타 계정 owner409.
2. 새 편집 피처의 미등록 테이블은 capture에서 TARGETS_MISSING, maintenance 유지, Admin에 누락·조치 표시.
3. 지도 Layer를 제거해도 WFS capabilities에 남는 피처는 대조에서 빠지지 않아 TARGETS_MISSING.
4. 등록 보완 후 동일 테이블 별칭 포함 피처3개와 물리 테이블 중복 제거 확인. version3 capture/새 외부 세대 재시작/verify MATCH. 원본 id1/좌표 보존.
5. verify 이후 실제 카탈로그 workspace 추가는 resume CATALOG_CHANGED/needs_verification. 실제 편집 저장 거부·추가 행0. 원래 카탈로그 복원 후 재점검 MATCH.
6. 같은 DB를 가리키는 datastore 연결 참조 변경도 CATALOG_CHANGED로 거부. 참조 복원 후 재점검 MATCH.
7. 카탈로그를 그대로 두고 실제 연결 설정(application_name)을 변경해 Native를 재시작하면 CATALOG_CHANGED. 실제 PG 연결 application_name도 확인. 원래 설정 복원/재시작 후 MATCH.
8. verify 이후 미등록 테이블의 피처 발행은 resume TARGETS_MISSING/쓰기 차단. 새 발행을 취소하고 원래 범위로 복구하면 재점검 MATCH.
9. 독립 Chromium2개·서로 다른 관리자 계정의 같은 revision 동시 resume은200/409.
10. 실제 DB 잠금 대기 중 Native HTTP 요청을 abort해도 발행이 대기하며 COMMIT 이후 정상으로 재조회됨. 응답이 없었다고 미실행으로 단정하지 않음.
11. 실제 DB 잠금으로 resume을 대기시키고 REST 발행을 병행하면 발행은 COMMIT까지 대기. resume 정상 후 발행201로 직렬 반영됨.
12. 실제 Admin의 경고·대상 매핑, version3 명세 내려받기, 밝은/어두운/390px·키보드와 가로 넘침 없음. 캡처를 직접 시각 검토했다. 한국어 화면 표본이며 전체 접근성/모든 언어 합격이 아니다.

[실제 사례](browser-results.json), [DB 결과](database-outcomes.json), [내려받기](ui-export.json), [프로세스](processes.json), [종료](shutdown.json)가 연결된 근거다. 마지막 fixture는 UI 불일치 주입 때문에 needs_verification이다. 원본 피처1·결과0·활성 recovery 잠금0이며 id1 preserved/POINT(127 37)을 보존했다. 이후 논리 백업 final-fixture.sql을 원본 verification 경로에 남기고 소유 PID/실행 파일/포트/데이터 경로를 확인한4개 runtime을 종료했다. DB·카탈로그·실패·산출물은 삭제하지 않았다.

## 자동 게이트와 재사용

Rust Debug/Release는 각각 고유1008 PASS·28 ignored이다. Debug 나머지 workspace748/ignored20 + 최종 async gate Server260/ignored8로 합산한다. 전체 Release1007을 완료한 뒤 Native만 변경돼 최종 Server Release260이 이전 Server259를 대체한다. 그 밖의748은 입력 불변으로 재사용했다. 중간 Catalog pin4개 결과는 최종 async gate5개로 대체한다. ignored28을 실행했다고 주장하지 않는다.

이후 lint에서 지적된 함수 길이/변수명을 고치며 같은 broker 작업·모드 판독을 함수로 분리했다. Debug 광범위 결과는 그 이전 성공분이고, 최종 소스의 복구 제어2·대조/async gate5개 Debug와 정확한 최종 Native의 실제12개 사례를 추가 확인했다. 중복을 고유 수에 더하지 않는다. 전체/Server·나머지 workspace all-targets/all-features Clippy와 최종 Native Release build, fmt/공백 검사 통과. [최종 소스](source-inputs.json), [lint 전 입력](source-inputs-before-lint.json), [단계 로그](gate-records.json), [게이트](gates.json)로 범위를 구분한다.

Admin root264 + server2 = 고유266 PASS. 제한 환경에서 실패한 저장 기록4개를 해당 파일5개로 재개했으며 중복1개를 합산하지 않았다. 전체 ESLint와 별도 production build/TypeScript PASS. JS unit에 의미 있는 Debug/Release 이중 설정은 없다. 최종 Native 보완은 Admin 입력을 바꾸지 않아 production 산출물을 재컴파일하지 않았다. Next가 추가한 생성 type include만 원래 tsconfig로 복원했고 다른 설정은 동일했다.

## 실패·재개 기록

초기 Rust compile의 core metadata stub 오류는 보존하고 Server 범위부터 제한 밖에서 재개했다. 최초 광범위 성공 결과를 무효화해 처음부터 반복하지 않았다. workspace/Server lint의 함수 길이와 사용된 밑줄 변수명 실패는 작업/모드 함수 분리로 해결했다. 사용하지 않은 중간 개발 후보와 로그는 최종 acceptance로 합산하지 않는다.

첫 발행 fixture는 publication owner 헤더 누락으로 거부돼 하네스의 헤더·멱등 재개 키만 보완했다. 성공3개 뒤 새 extra 테이블의 identity 시퀀스 SELECT 누락으로 capture503이었으며 제품은 닫힌 상태를 유지했다. 격리 역할에 필요한 USAGE/SELECT만 추가하고 해당 단계부터 재개했다. 제품 권한을 완화하지 않았다. 업무11개 성공 뒤 UI 하네스가 편집 중/종료 단추 상태를 다루지 못해 대기한 사례는 두 상태를 처리하도록 고쳐 기존 불일치 DB에서 UI만 재개했다. 앱 재빌드나 성공 업무 반복은 없었다. [역할 보완](fixture-repair.json)과 실패 로그 원본을 보존한다.

## 범위와 인계

[운영 계약](PROTOCOL.ko.md)의 단일 Native·명시 연결 계약, 모든 작성자 중단, 원본에서 version3 명세/외부 SHA 확보, 동일 카탈로그/연결 복원, 새 외부 세대/재시작·재점검·명시 재개가 필수다. 이전 version2 명세를 신뢰되지 않는 복원본에서 새로 capture해 승인하지 않는다. 여러 연결/지원하지 않는 피처 backend는 일부 제외로 승인하지 않는다. 저수준 동기 임베딩 API 직접 호출·다중 DB/노드·직접 SQL 작성자·임의 연결 동등성·새 물리/PITR/대형 DB 검증·고객 IdP·독립 QA/설치/출시는 이 결과가 아니다. 기존 row/schema/sequence 한도와 출력 계약의 유효한 근거는 이전 입력 범위에서만 재사용한다.

이전6831 산출물·266 원본 근거·18 하네스 및6개 봉인 manifest의 해시를 다시 확인한다([보존](prior-preservation.json)). 기존 guide를 수정하지 않는다. 새 guide는 Git 줄바꿈 변환을 끄고 실행 근거의 바이트 해시를 보존한다. 새 fixture의 미실행 resume 보조 분기에서 종료 파일 이름만 템플릿과 맞춘 차이는 별도 기록하며 그 분기를 실행 합격으로 표시하지 않는다.
