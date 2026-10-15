# 피처 저장 복원 보호

- 승인: 복구 세대 보호·본인 저장 작업 조회·격리 PG 중단/재시작 및 일관/불일치 복원.
- 기준 360257a / 0.2.8; 시작 트리 깨끗함. 기존 데이터·근거 보존.
- 영향: datastore API/PostGIS/WFS/Server 및 Admin API/UI.
- 완료: 관련 Debug/Release, lint/build 및 실제 격리 시나리오.
- 복원 전에 외부 Native 설정과 DB의 세대를 명시적으로 교체한다. 전체 상태의 동일 과거 복원을 자동 감지한다고 주장하지 않는다.
- 설치/패키지/운영/커밋/푸시 제외.

- DEV_VERIFIED_FEATURE_RESTORE_GUARD: 승인 범위 구현·실제15개·필수 workspace 게이트 완료. RESULT.ko.md/checkpoint.json 참조. 원본/상태/산출물/근거 보존, 설치·운영·커푸 없음.
