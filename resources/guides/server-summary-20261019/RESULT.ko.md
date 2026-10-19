# 서버 노드 연결 요약 구현·검증

**DEV_VERIFIED_SERVER_CONNECTION_SUMMARY** · baseline23e63c0/0.2.13 + 앞선 로그인/트리 수정과 이번 미커밋 입력. 운영/설치본 합격이나 배포 완료가 아니다.

## 구현

서버 노드 클릭/Enter는 해당 연결을 선택하고 `/admin/servers/view?id=<id>`를 연다. 신규 페이지 자체와 부모 layout이 로그인 여부를 확인한다. 서버 노드 선택 표시는 URL의 요약 대상 ID와 일치하므로 새로고침에도 유지된다. 하위 대시보드는 별도 경로와 선택 상태다. 요약 탭의 소유 연결 ID를 query의 대상으로 고정하고 연결 이름을 탭 제목에 표시한다.

요약에는 이름·종류·주소·현재 사용 여부·연결 상태/응답 시간·마지막 확인 시각·버전·인증 방식·Basic 계정·비밀 값 저장 여부·제한 시간을 표시한다. 현재 선택하지 않은 연결을 URL로 조회하면 사용 중 아님과 명시적인 사용 단추를 표시한다. 상태는 기존 연결별 probe 캐시를 사용하고 다시 확인할 수 있다. 전체 카탈로그/OGC 집계는 별도 하위 대시보드에 남긴다. 공통 PageHeader/Section/Notice/button 토큰을 재사용하고 CSS/치수 재설계는 하지 않았다.

기본 연결은 요약·연결 관리·트리 메뉴/F2에서 수정/되돌리기를 제한한다. Admin PUT/DELETE `/api/servers/default`는 관리자도403 BUILTIN_READ_ONLY로 거부하고 store.update/reset/remove도 쓰지 못한다. 예전 defaultOverride가 있으면 적용 값을 계속 읽고 보존 안내를 표시한다. 자동 삭제·되돌리기·실제 운영 파일 수정은 없다. 일반 연결을 update할 때 기존 defaultOverride를 누락하던 결함도 수정해 다른 연결 편집이 기본 연결 설정을 지우지 않게 했다.

서버 전용 connection의 secret을 React props에 전달하지 않고 toView의 명시적 공개 필드만 직렬화한다. 비밀 값은 hasSecret boolean만 보내고 미래의 추가 private 필드도 배제한다. 주소는 credential/query/hash 없는 공개 주소로 표시하고 비정상 주소 원문을 반사하지 않는다. 실제 저장/요청 주소를 redaction 때문에 고쳐 쓰지 않는다. 비밀번호·토큰 원문/길이/복호화 JSON은 요약에 표시하지 않는다. 일반 연결 편집의 secret 입력은 빈 값으로 열리고 기존 보관 정책을 유지한다.

## 실제 브라우저 — 고유12 PASS

1. 로그인 없는 요약307, private canary 비노출.
2. 기본 서버 노드 → 해당 연결 요약·읽기 전용 안내, 대시보드 본문과 분리.
3. 요약 새로고침 후 서버 노드 aria-selected 유지.
4. 하위 대시보드 → 별도 페이지/선택, 요약 본문 제거.
5. 두 서버와 키보드 Enter 선택 → 해당 이름/Basic계정·편집 가능 여부·쿠키 선택 일치.
6. 실제 GET 연결 API/HTML RSC/DOM에 두 종류의 private canary 비노출.
7. 관리자 PUT/DELETE 기본 연결403·연결 파일 SHA 불변.
8. 연결 관리의 기본 수정/되돌리기 단추 disabled·직접 edit query로도 창 안 열림.
9. 기본 노드F2 편집 진입 차단.
10. 일반 연결 수정 창 열림·secret 입력 빈 값.
11. 조회 전용 사용자 요약 조회 허용·수정 링크 없음·일반 연결 PUT403.
12. 밝게/어둡게 직접 시각 검토·390px 가로 넘침 없음.

실제 최종 production standalone·루프백3316/전용state·가짜 계정/두 연결을 사용했다. 상태 probe만 브라우저 fixture로 대체했으며 실제 Native/DB 상태/카탈로그 기능 수용 합격으로 확대하지 않는다. 설치/고객 IdP/전체 언어·접근성은 별도다. 소유 브라우저·Node 종료와3316 포트 해제를 확인했다. 첫9개 성공 뒤 일반 연결 편집이 사라지는 실패도 보존했다.

## 검증과 확인된 결함 수정

Admin root269 + server2 = 고유271 PASS. 기존 Windows 파일 링크 제한4개는 해당 파일5만 권한 있는 실행으로 재개해 성공했고 중복1개는 합산하지 않는다. 요약 탭 owner 보완 뒤 workspace-tabs4를 갱신하고 이전 동일4개를 대체한다. 전체 ESLint와 이후 변경 manager/tab/page 범위 recheck, 최종 production build/TypeScript PASS. JS unit에 의미 없는 Debug/Release 구분을 만들지 않았다. Rust/DB/설치 패키지는 무영향이라 실행하지 않았다.

첫 브라우저에서는 일반 연결 수정 링크로 여는 창이 사라졌다. ServerManager의 즉시 history.replaceState가 AdminShell의 query 기반 main key를 바꿔 remount하고 방금 열린 draft를 없애는 것이 원인이었다. 명령 query를 유지하고 링크를 한 번만 처리하도록 고쳤다. 기존 편집 중 refresh가 초안을 다시 덮어쓰는 것도 방지한다. 첫 standalone 전체/BUILD_ID/실패 로그/9개 성공 기록을 보존하고 변경 manager만 lint한 뒤 새 빌드에서 실패 브라우저 게이트를 재개했다. 성공 unit/다른 lint 범위는 반복하지 않았다.

Next 생성 tsconfig include만 원래 바이트로 복원했고 compilerOptions는 동일하다. 앞선 auth12개 입력 SHA가 그대로임을 확인했다. 기존 child 선택 수정은 유지하고 root→요약 전환만 사용자 승인에 맞게 바꿨다.

## 적용과 한계

현재 기본 연결 PUT/DELETE 정책은 이전 화면 override/reset 동작 대신403이다. 운영자 설정에서 관리하며 저장된 override를 임의 제거하지 않는다. 일반 연결 API는 기존 blank-secret 보존/암호화 정책을 따른다. DB migration·새 dependency·버전 증가가 없고 운영 파일/서비스·설치 패키지·서명·출시·커밋/푸시는 변경하지 않았다.

이전 binary로 돌아가면 기본 연결 쓰기 정책도 과거 동작으로 돌아가므로 운영 적용/롤백은 별도 검토해야 한다. 요약의 저장 메타데이터 조회는 외부 DB를 기다리지 않으며 연결 확인은 기존 비동기 probe를 사용한다. 성능 benchmark·장애 복구를 새로 검증했다고 주장하지 않는다.

최종 BUILD_ID: wOF92ZCWTXXNKKTiArAkT. source-inputs/artifact-manifest/gate-records가 최종 입력·산출물·실패 포함 로그를 연결한다.
