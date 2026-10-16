등록된 피처·저장 결과가 다른 snapshot에서 복원돼도 기존 점검은 테이블 존재만 확인해 재개할 수 있었다. 쓰기가 닫힌 상태의 내용/구조/소유 시퀀스 명세를 외부 SHA256과 비교하고, 재개 직전에 다시 검사해 불일치면 계속 차단한다. Admin은 명세 보관·명시 입력·원인/대상/조치를 표시하며 응답 유실을 미실행으로 단정하지 않는다.

검증: Rust Debug/Release 각1003(ignored28), 최종 변경 PostGIS D/R28·전체/변경 Clippy·Native build, Admin265/전체·변경 lint/운영 build, 실제 최소 권한 Server/Admin/PostGIS 업무15+UI2. 유효한 입력 재사용과 실패/산출물 보존의 한계는 RESULT.ko.md에 명시한다. 설치/독립 QA/출시/PR 게시 없음.

최종 명세는 version2/postgres-record-text-v2입니다. JSON이 누락하던 M 측정값 차이도 거부합니다. 최종 실제 근거는 resources/verification/restore-consistency-20261017-exact이며 이전 지문 단계와 합산하지 않습니다. Admin BUILD_ID는 동일하게 재사용했습니다.
