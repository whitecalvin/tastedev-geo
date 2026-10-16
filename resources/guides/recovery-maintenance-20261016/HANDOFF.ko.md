# 개발 검증 인계

DEV_VERIFIED_RECOVERY_MAINTENANCE. 현재 작업은 미커밋이며 READY_FOR_QA/QA_VERIFIED로 승격하지 않는다. 기준 main d7c415ff6fa8c65ef6ac704d13e003b4350a5275, 개발 소스0.2.9, 실제 입력/산출물/빌드 연결은 checkpoint.json과 각 manifest를 따른다.

Native SHA-256: 9f26529812ea3625dacea8169b583a387cee0244850ebe959f0190cad85c2d83. 최종 Admin BUILD_ID: R8Og5G_Ln73KhAKHrjoA2. 이전 업무 검증 Admin: ExakrSF5Cnie3ToVOeIqT. 공통 entry 해시만으로 두 빌드를 합치지 않는다. 전체 파일은 artifact-manifest.json에 있다.

[검증 결과와 재사용/미검증 범위](RESULT.ko.md), [운영자 migration과 복구 절차](PROTOCOL.ko.md), [소스 변경 설명 초안](PR.md)을 읽는다. 전용 환경은 종료되어 있으며 DB/초안 snapshot/원본·최종 산출물은 보존되어 있다. 기존 DB에 fixtures 명령을 다시 실행하지 않는다. 재실행이 필요하면 소유권/종료 기록과 마지막 성공 게이트를 확인하고 유효한 결과를 유지한다.

설치 패키지 생성·설치/업그레이드/롤백은 사용자 담당이다. 독립 QA, 고객 IdP, 최소권한 DB 역할 수용, 다중 노드/DB, PITR/손상, 전체 접근성과 공개 릴리스 수용은 별도다.
