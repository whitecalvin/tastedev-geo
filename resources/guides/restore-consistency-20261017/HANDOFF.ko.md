# DEV 인계

상태: DEV_VERIFIED_RESTORE_CONSISTENCY, 미커밋이므로 READY_FOR_QA 아님. 기준 main2c40677/0.2.10, 정확한 현재 source-inputs.json과 artifact-manifest.json을 함께 사용한다.

운영/고객 DB에는 자동 적용하지 않는다. PROTOCOL.ko.md의 운영자 migration·대상 등록·최소 권한·모든 작성자 중단을 확인한다. 별도 QA 소유 디렉터리/포트/새 fixture에서 TASK.md와 재현 도구를 사용하며 기존 root를 다시 초기화하지 않는다. 실패/성공 gate와 fixture 단계를 확인하고 실패 또는 무효화된 단계만 재개한다. browser.mjs는 결과 mark가 있으면 통과 사례를 건너뛴다.

검증 절차: 닫힌 source capture/외부 보관/실제 편집 및 SQL backup → 각 별도 DB 일관·데이터/결과/구조/시퀀스 불일치 restore → rotate/외부 세대 재시작/verify/resume → 최소 권한 취소/중단/동시 재개/응답 유실 → Admin 양테마·390px·키보드·DB 무변경 → 소유 경로/PID/포트 확인 종료. 실제 명령·결과·범위/제한은 RESULT.ko.md와 gates.json에 기록한다. 설치 패키지 생성/시험은 사용자 담당이다.

최종 명세는 version2/postgres-record-text-v2입니다. JSON이 누락하던 M 측정값 차이도 거부합니다. 최종 실제 근거는 resources/verification/restore-consistency-20261017-exact이며 이전 지문 단계와 합산하지 않습니다. Admin BUILD_ID는 동일하게 재사용했습니다.
