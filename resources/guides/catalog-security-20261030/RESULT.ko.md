# CAT/SEC 공통 계약 검토·수정 결과

2026-10-30 · DEV_VERIFIED_SCOPED_COMMON_CONTRACTS · 전체 제품과 A–F 단계는 미완료.

## 해소한 격차

| 계약 | 수정 전 실제 응답 | 수정 후 실제 응답 |
|---|---|---|
| 편집자 복원 검사 | dryRun=false&dryRun=true 요청이 실제 카탈로그를 복원함 | 403, upstream 요청 없음, 저장 파일 불변 |
| 백업 비밀 보호 | 조회 계정 GET200, security의 password_hash 포함 | 조회/편집 역할 거부; 관리자 export 유지 |
| 보안 관리 | 편집자의 JWT DELETE204가 공유 upstream 관리자 인증으로 실행됨 | 보안 API의 조회·변경·테스트는 관리자 전용, 하위 역할403 |
| 저장 관리자 인증 | 손상된 파일을 무시하고 초기 비밀번호가 다시 로그인됨 | 구성 오류로 로그인 거부, 기존 세션401, 원본 보존, 명시적 유효 파일 복구 후 정상 로그인 |

권한 검사와 실행은 같은 URLSearchParams 기반 복원 옵션 해석을 사용한다. 중복·빈 값·알 수 없는 값은 거부한다. POST의 단일 dryRun=true만 편집자 검사로 허용하며, absent/false는 관리자 실제 복원이다. 관리자도 모호한 옵션은400으로 upstream 전달 전에 거부한다. 최초 설치의 경로 미설정/ENOENT 허용은 유지한다. 이미 사용하던 파일이 아예 삭제된 상황까지 초기 설치와 구분하는 영속 등록 계약은 후속 범위다.

## 실제 공통 경계

격리된 Windows 로컬 Native·production Admin·실제 HTTP 프록시를 사용했다. 프록시는 Native 응답을 그대로 전달하고 메서드/경로/상태만 기록한다. 낮은 권한 Admin 사용자와 공유 upstream 관리자 인증을 조합해 경계 우회를 검증했다. Native 직접 토큰의 읽기 사용자 복원 거부와 무인증401, 동시 카탈로그 수정200/412, 오래된 삭제412, dangling 참조 복원400/파일 불변, 재시작 전 버전412도 확인했다. 계정 소유자 불일치409와 기존 세션의 역할 강등403·비활성화401도 upstream 전에 차단했다.

이는 투명한 사용자별 upstream 위임이나 전체 카탈로그 가시성 동등성의 검증이 아니다. 고정 GeoServer2.27.1 커밋 c7e6e87c478a56427c5720a3493497759c0f53df에서 CatalogMode·SecureCatalogImpl·RESTfulDefinitionSource·Workspace/NamespaceController 객체를 읽어 계약을 대조했다. 현재 원본3.1 checkout은 변경하지 않았고 이번에 실제 GeoServer 서버를 실행하지 않았다.

## 검증과 재개 내역

- Admin 고유349: 일반347 중346 최초 통과, 로컬 lease409 한 건은 새 fixture에서 해당 사례만 통과; 별도 서버2 통과. 최초 실패 원인은 로그 이상으로 단정하지 않는다.
- 이후 인증 저장소 변경에 해당하는 인증6·권한/옵션3 재검사9 통과. 고유 사례 수에 더하지 않는다.
- 전체 ESLint 통과 후 후속 변경한 인증 파일3개만 lint 재개해 통과했다.
- 현재 소스의 격리 Next production 컴파일·TypeScript·정적 생성 통과. 기존 audit.ts의 동적 의존성 경고는 로그에 보존했다.
- 초기 빌드의 격리 환경 변수 오기로 기본 .next 출력에 시작된 소유 프로세스만 확인·중단했다. 그 출력은 보존하고 올바른 TASTEGEO_DIST_DIR의 기존 캐시로 컴파일을 수행했다.
- 기본 prepare-standalone 스크립트는 .next를 고정 참조해 격리 출력 준비에 실패했다. 성공한 컴파일은 다시 하지 않고 격리 standalone에 static/public만 복사하여 실제 HTTP 검사에 사용했다. auth-final-isolated-build.json의 전체 래퍼 exit1을 컴파일 실패나 무조건 PASS로 덮어쓰지 않고 isolated-assets-resume.json에 구분했다.
- 최종 새 fixture HTTP36 통과: 카탈로그/권한25, 인증 저장소6, 이전 연결 비밀 보호5. 모든 소유 프로세스와 프록시 종료 확인. 앞선25 사례의 종료 대기 오류는 원본 결과·수동 정리 기록을 보존하고, 수정된 harness의 최종 새 실행은 정상 종료했다.
- 로드맵 생성기15 회귀 통과. 샌드박스 임시폴더 권한 실패는 보존하고 제품 내부 임시 경로에서 해당 검사만 재개했다. 검토 문서/영수증 변경 시 무효화, 남은 격차 유지, 단계 미완료, 실행 가능한 의존성 순서를 검사한다.
- strict i18n은 기존 언어별188 누락으로 실패하며 전역 합격으로 보고하지 않는다. 이번 역할 안내24번역과 사용자 변경 사항25언어를 보완했다.

## 소스·근거 보존 및 제한

시작 HEAD ab290b4 이후 다른 세션의 출시 메타데이터 커밋73c9f8b/0.2.29를 보존했다. 이 작업에서 버전/태그·패키지·설치·배포를 실행하지 않았다. 현재 Admin production 후보를 새로 해시 연결했다. Native는 기존 publication-persistence 실행 파일0.2.28의 SHA256 434d6160101494691725967d734cfb41d7bd21e0df62b3a3777d9e646cced8a1을 확인해 사용했다. Native155 입력은 동일하고 Cargo.toml/lock 두 파일은0.2.28→0.2.29 문자열만 바뀌었음을 확인했다. 버전 반환/현재0.2.29 Native 실행 인수까지 재사용했다고 주장하지 않는다.

샘플242와 이전 product-completion 정본 근거 해시를 보존했다. 원본 fixture, 실패 로그, 캐시와 비밀이 들어 있는 격리 상태는 resources/verification/catalog-security-20261030에 그대로 유지한다. 이 폴더의 정본에는 비밀 값 없는 결과·스크립트·해시만 복사했다. 기존 credential-receipt.json은 역사 기록으로 보존하고 새 재검증 영수증을 로드맵에서 참조한다.

보호 대상은 백업·API·인증이며 사용자 비밀번호/연결 파일은 자동 초기화·삭제하지 않았다. 운영 서버·운영 데이터·원본 GeoServer는 변경하지 않았다. 브라우저 GUI·PostGIS·현재 버전 Native 컴파일·공식 차등/인수·장시간 부하·패키지·설치·운영 배포·커푸는 수행하지 않았다.

## 다음 실행과 단계 진입 조건

공통 검토는 reviewed_partial_bound이며 CAT/SEC 전체 구현 완료가 아니다. 생성기는 문서 SHA와 현재 입력/산출물 영수증을 대조하고, 실행 가능 여부와 blockedBy를 계산한다.

1. A-CATALOG-VISIBILITY-MODES: Native의 고정 CHALLENGE 대신 원본 HIDE/MIXED의 목록/직접 접근/권한 동작과 영속 설정을 연결하고 차등 검증한다.
2. A-REQUEST-RESOURCE-BOUNDS: 감사 clone 및 text/formData의 전체 할당 이전 인증·스트림 제한, chunked/최대 정상/초과 요청의 무변경을 검증한다. 현재는 소스 검토에서 확인한 미검증 경계이며 동적 서비스 거부를 입증한 것으로 쓰지 않는다.
3. 공통 차단 해소 후 ASSESS-OWS-001 이하 의존성 순서로 진행한다. A 인수는 모든 공통 계약·남은 발견·필수 업무/장애/권한 근거가 같은 후보에서 충족되어야 열린다.

구체적인 원천과 계약별 판정은 contract-review.json, 입력·산출물 결합은 security-receipt.json과 credential-revalidation-receipt.json, 재개점은 checkpoint.json을 따른다.
