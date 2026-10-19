# 같은 화면을 다시 누를 때 트리 선택 수정

DEV_VERIFIED_TREE_SAME_ROUTE_SELECTION · baseline23e63c0/0.2.13 + 이전 로그인 수정과 이번 미커밋 입력.

서버 연결 줄 선택은 pickedConnection에 남고 pathname/search effect에서만 해제됐다. 이미 대시보드인 상태에서 서버 줄 → 대시보드를 누르면 같은 URL이므로 effect가 실행되지 않아 서버 줄 선택이 남았다. 이전 로그인 수정의 최종 산출물로 실제 브라우저에서 같은 증상을 재현했다.

하위 화면 활성화 때 즉시 pickedConnection을 해제한다. 트리 검색으로 이미 열린 화면을 골라도 같은 규칙을 적용하고 속성 판의 선택도 일치시킨다. 노드의 aria-selected를 실제 화면 선택/기존 다중 선택에 맞췄다. 서버 전환/폴더 펼침·Ctrl/Shift 분기·색/치수·라우팅 계약을 바꾸지 않는다.

검증: 수정 전 재현1, 수정 후 최종 standalone에서 마우스·Enter·Space·트리 검색4 경로 및 밝게/어둡게 반복 확인. URL이 바뀌지 않아도 서버 aria-selected=false, 대시보드 aria-current=page/aria-selected=true. 양 테마 캡처를 직접 시각 검토했다. tree status만 브라우저 fixture로 대체해 실제 Native/DB 상태 합격으로 표시하지 않는다. 전용 loopback3314/가짜 계정·전용state 경로만 사용했고 소유 browser/Node 종료 및 포트 해제를 확인했다.

전체ESLint·새 production build/TypeScript PASS. Admin270 단위 검증은 변경되지 않은 이전 입력/로그를 확인해 재사용했다(unit-reuse.json). 새 UI 컴포넌트는 단위 suite의 import 대상이 아니며 변경 동작은 실제 브라우저 회귀로 검증한다. 의미 없는 JS Debug/Release 이중 실행, 무관한 Rust/DB/설치 시험은 하지 않았다. Next 생성 tsconfig include만 원래 바이트로 복원하고 컴파일 설정은 동일하게 유지했다.

최종 BUILD_ID: GYYtPKHld-oHUgsvA0wEY. 앞선 로그인 redirect12개 입력 hash가 동일함을 확인했다. 운영 서비스/설치본에는 반영하지 않았고 버전/패키징/배포/커밋·푸시는 실행하지 않았다. 현재 변경과 이전 검증 근거를 보존했다.
