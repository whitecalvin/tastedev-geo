# Admin 요청 본문 경계 구현·검증

## Admin request resource bounds — 2026-10-30

**SCOPED_DEV_VERIFIED · A-REQUEST-RESOURCE-BOUNDS · baseline 6dea4c2 / 0.2.30 / Node24.22.2**. 인증·역할·계정·연결 확인 뒤 실제 스트림 바이트 수와30초 읽기 시간을 제한합니다. 일반 관리/복원16MiB, 로그인·비밀번호8KiB, 인쇄16KiB, REST 샘플4KiB, 발행 요청8KiB이며 Native 복원 기본 한도1MiB는 유지합니다. 최대16MiB 허용은 로컬 연결 선택에서 검증했으며 Native 복원 용량 확대가 아닙니다. 감사용 clone/tee와 인증 전 본문 읽기를 제거하고 조각 수에 비례하는 배열/대기 콜백 누적 없이 단일 제한 버퍼와 전체 읽기1회 deadline으로 읽고 본문을 NextRequest로 재생합니다. 거부·초과·중단·지연 요청은 upstream 전달/데이터 변경 전에 끝나며, 감사에는 초과·불완전 JSON을 남기지 않습니다. 감사 생략 표시의 재처리 오류와 취소/reader 오류 도착 순서 경합도 수정했습니다. upstream 오류 진단은4KiB만 읽고 입력408과 gateway504/503을 구분합니다.

Admin 고유361(전체 일반356·추가 조각 입력1·기존 server2·신규 server2), 전체 lint와 후속 변경 파일 lint, production/TypeScript를 검증했습니다. 마지막 변경의 본문9·timeout1·감사12·도움말17 재검사는 고유 사례 수에 더하지 않습니다. 최종 단일 production build에서 실제 Native/Admin HTTP57(기존 보안36+입력 경계21) 및 실제 브라우저11이 통과했습니다. 관측 프록시는 요청 도착 즉시 계수하며 차단14조건의 upstream 시도0·Native 상태 해시 불변, 인증/권한401/403 선행·초과413·지연408·정상 최대 경계·multipart·접속 중단·비밀 접두부 미기록을 확인했습니다. 브라우저는 두 격리 Native 연결을 사용했고 이번에 새 GeoServer 프로세스를 실행하지 않았습니다.

Native 소스·샘플·툴체인472 입력과 기존 실행 파일/PDB2가 같음을 확인해 Native/GeoServer126 성공 근거를 해당 범위에서 재사용했습니다. Rust 재컴파일/재검사0, 이전 근거77 불변, 샘플242·운영 데이터·기존 변경·초안·복구 키를 보존했습니다. strict i18n 기존 누락188(대부분)·185(영어), placeholder0은 그대로 남습니다. 실패한 EPERM·TypeScript·검증기303/307 기대값·감사 표시·취소 순서 기록은 보존하고 실패 또는 변경으로 무효화된 단계만 재개했습니다.

현재 완료는 요청 입력 경계의 개발 검증입니다. 정상 upstream 응답을 목표 재검증 전에 arrayBuffer로 전부 모으는 별도 소스 격차를 **A-RESPONSE-RESOURCE-BOUNDS**에 등록했으며 이것이 다음 공통 실행 단위입니다. 성공 응답/대용량 스트리밍/전체 동시성·메모리 SLO나 CAT/SEC·A단계·A~F·제품 전체 완료를 주장하지 않습니다. 패키지·설치 시험·운영 배포·외부 QA·버전/태그·커푸는 수행하지 않았습니다.

정본: `resources/verification/request-resource-bounds-qualified-20261030/RESULT.ko.md`, `contract-review.json`, `checkpoint.json`. 아래는 당시 후보의 역사적 기록입니다.
