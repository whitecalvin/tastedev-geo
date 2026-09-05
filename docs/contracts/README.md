# 핵심 호환성 계약

기계 판독형 정본은 `tests/contracts/core-contracts.json`이다. 문서와 테스트 도구는 환경의 실제 값 대신 `${TARGET_VERSION}` 자리표시자를 유지한다.

계약은 OWS 공통 dispatch, WMS, WFS, WMTS, WCS 및 핵심 카탈로그 REST CRUD의 버전, 메서드, 필수·선택 입력, 성공·오류 포맷, Java 근거와 필수 시험 범주를 정의한다.

## 검증

```text
pwsh tools/test-contracts.ps1
```

검증기는 다음을 거부한다.

- 중복되거나 인벤토리에 없는 기능 ID
- 필수 계약 필드 누락
- 허용되지 않은 HTTP 메서드
- 존재하지 않는 기준 Java 근거 경로
- 환경 값이 직접 기록된 target version

서비스의 세부 기본값과 정확한 예외 코드는 기준 서버 캡처 fixture가 준비되는 `P0-05`에서 관찰 결과와 연결한다. 관찰되지 않은 동작은 추정하여 계약하지 않는다.
