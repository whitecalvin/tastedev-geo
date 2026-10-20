# 일반 카탈로그 초안의 계정별 복구와 원자적 충돌 차단

일반 카탈로그 편집창의 미저장 내용을 계정별로 보관하고 세션 만료 후 동일 계정에서 복원한다. 계정 전환 시 다른 계정의 초안을 표시하지 않으며 인식 가능한 비밀 값은 보관하지 않는다. 복원 후 현재 데이터를 비교하고 명시적으로 기준을 갱신하며 Native의 mutation gate 내부에서 incarnation/generation을 대조해 동시 수정·삭제·재시작 전 요청을 차단한다.

Rust Debug/Release 고유각1014 PASS(28 ignored), Clippy/fmt/Native Release build, Admin285/lint/production build PASS. 실제 격리 Native·Admin·Chromium23고유사례 PASS. 실패 재개·산출물 연결·제한은 RESULT.ko.md에 기록했다. 전용 SLD 편집기/발행 마법사는 이 UI 전환 범위 밖이며 기존 API의 무조건 쓰기 호환성은 유지한다. 설치·운영·배포는 실행하지 않았다.
