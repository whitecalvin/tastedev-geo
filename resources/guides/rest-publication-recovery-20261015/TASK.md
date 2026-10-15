# REST 발행 응답 유실·중단 복구

- 승인/시작: 54a8733 / 0.2.7 / main, 깨끗한 트리. 기존 자산·운영 데이터 보존.
- Native: 발행 작업 전용 endpoint, 계정 범위/본문 결합 멱등성 키, 카탈로그와 같은 원자적 상태 파일의 결과 기록, 시간 기반 탈취 대신 커널 잠금.
- Admin: 의도에 안정된 키 저장, 유실된 결과 재요청, 소유자 확인 뒤 같은 장비의 종료된 PID만 잠금 복구. 살아 있는/다른 장비/불명확한 잠금은 거부.
- 변경 영향: 영속 상태 저장 경로·프로토콜·동시성. Native Server 전체 Debug/Release 및 Clippy/Release build, Admin 전체 unit/lint/production types/build 필요. 변하지 않은 PostGIS 원본/벤더 도구/구현 근거는 SHA 확인 후 재사용. 설치/패키지/서명/운영 영향/커푸 없음.
- 상태: DEV_VERIFIED_REST_PUBLICATION_RECOVERY. 13개 실제 격리 사례 통과, 모든 소유 프로세스 종료·원본 데이터 보존. RESULT.ko.md/checkpoint.json이 현재 근거입니다. 실제 격리 검증은 소유 Server/Admin/PostGIS와 응답 제어 proxy에서 실행. 원본 상태·중단/성공 근거 보존.
