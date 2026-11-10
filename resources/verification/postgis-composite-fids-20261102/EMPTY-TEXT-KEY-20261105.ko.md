# WFS1.1 UseExisting 빈 문자 구성 요소

상태: **DEV_VERIFIED_USE_EXISTING_EMPTY_TEXT_SCOPE**. 전체 B 통합 판정은 별도다.

고정 GeoServer는 `literal_assets..173`을 WFS1.1 UseExisting로 추가·삭제했지만 Native205c31cf는 거부했다. 기존 일반 FID 조회의 빈 문자열 지원과 달리, PostGIS의 UseExisting 경로가 모든 빈 구성 요소를 일괄 거부하고 있었다. 실제 응답 `use-existing-empty-205c31cf.json`과 원시 XML을 보존했다.

제품은 구성 요소의 개수 일치를 유지하고, 각 열의 타입 변환에서 유효성을 판단하도록 수정했다. 빈 text는 허용하고 빈 숫자 등은 계속 거부한다. 실제 최소 권한 DB 회귀에 `.73` 추가→정확한 조회→빈 tenant 확인→롤백을 추가했으며 기존 잘못된 개수/숫자 검사를 유지했다. 직전 생산 소스를 정확히 재구성해 Native205c31cf의 입력 해시와 일치시켰다(`empty-key-source-delta.json`). 다른 조회·생성·잠금·처리 결과·복구·Admin 코드는 바뀌지 않았다.

PostGIS 전체 Debug36/Release36(각21 ignored), 실제 DB Debug/Release 각1, 관련 엄격 Clippy, Native Release 개발 빌드가 통과했다. 새 Native는 `06757efc8ba9ad9b83942262079b3e2bd992a02d5fbd2afb2ef13cb9d255f980`/0.2.35다. 이전 실행 파일·계정·복구 세대·운영/검증 데이터·키를 유지한 채 소유 Native만 정상 전환했다.

새 실행 파일에서 고정 기준의 기존 요청/원시 해시를 재사용해 실제 WFS1.1 빈 문자 키 삽입·삭제 일치와 빈 숫자 키 거부를 확인했다. 원래 문자13행 해시도 복원됐다(`use-existing-empty-06757efc.json`). Admin116gQLJfD4cUtxOR1GEHT는 변경하지 않았고 서버 기록 복원·충돌·권한의 성공 근거를 유지한다.

입력이 무효화된 소유 단계 검사만 중단했고 로그/컴파일 캐시를 보존했다. 현재 소스의 `composite-phase-gates.py`를 Debug부터 재개했다. 전체 단계 합격은 그 결과와 요구사항별 근거 대조 이후에만 판정한다. 변경 PostGIS 서식은 통과했고, 전체 서식 검사에서 확인한 datastore-api의 기존 줄바꿈 바이트는 직전 후보와 같아 보존·구분했다. 외부 의존성 freetype-sys의 기존 경고도 새 제품 경고0 주장으로 숨기지 않았다.

25개 언어 출시 원고에 실제 수정 사항을 병합했다. 패키지·설치·운영 배포·버전·태그·커푸는 하지 않았다.
