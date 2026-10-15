# 피처 저장 결과 복구
- 시작: main 5477eac / 0.2.8, 작업 트리 clean. 운영 DB/기존 자료 보존.
- 구현: PostGIS 동일 트랜잭션의 키/계정 범위/요청 지문/결과, Native WFS 연결, Admin 결과 우선 조회 및 소유자별 저장 의도 보존.
- 검증 계획: 영향을 받는 datastore-api/PostGIS/WFS/Server Debug 및 lint/Release, 관련 Release 회귀; Admin 전체 단위/lint/production. 기존 성공 근거는 입력 확인 후 재사용. 별도 소유 클러스터·Server·Admin·fault proxy의 실제 CRUD/응답 유실/중단/재로그인/계정/충돌.
- 상태 DEV_VERIFIED_FEATURE_SAVE_RECOVERY. Native410/410, Admin255, actual18 사례와 소유 프로세스 종료 확인. RESULT.ko.md/checkpoint.json을 따릅니다. 설치/패키지/운영 변경/릴리스/커푸 없음.
