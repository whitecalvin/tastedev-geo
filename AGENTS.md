# 작업 필수 지침

모든 작업 시작 전에 반드시 다음 파일을 순서대로 읽는다.

1. PROJECT_GOALS.md
2. MASTER_IMPLEMENTATION_PROMPT.md
3. CODEX_PROMPTS.md
4. IMPLEMENTATION_PLAN.md
5. IMPLEMENTATION_STATUS.md
6. RELEASE_READINESS.md

MASTER_IMPLEMENTATION_PROMPT.md의 단계와 완료 조건에 따라 구현한다.
완료되지 않은 기능을 완료로 표시하지 않는다.
각 작업 후 IMPLEMENTATION_STATUS.md를 갱신한다.

## 통합 저장소 구조

- Rust workspace는 별도 `rust/` 하위 디렉터리가 아니라 이 저장소 루트에 있다.
- 현재 상태 판정에는 루트의 계획·상태·준비도 문서를 사용한다.
- 이전 복합 workspace의 상세 기록은 `docs/project-history/geoserver-rust-root/`에
  보존되어 있으며 현재 상태를 승격하는 근거로 단독 사용하지 않는다.
- `geoserver/`, `.qualification/`, `.qualification-evidence/`는 로컬 검증 입력과
  증거이며 Git 추적 대상이 아니다.
- `.env`의 실제 값, 비밀번호, 토큰 및 연결 문자열을 응답·로그·문서에 출력하지 않는다.
