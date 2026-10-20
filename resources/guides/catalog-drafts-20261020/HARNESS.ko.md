# 검증 하네스 재사용

이 폴더 루트의 mjs는 resources/verification/catalog-drafts-20261020 원본과 동일한 상대 경로 깊이에 보관했다. 제품 루트를 기준으로 현재 유효한 Native Release 실행 파일과 apps/admin/.runtime/catalog-drafts-20261020 production 산출물, 설치된 Playwright/tsx를 사용한다. 현재 소스와 산출물 해시는 각 manifest에 있다.

원래 실행 명령은 gates/actual-business*.json의 file/args/cwd로 확인한다. 재실행 시 원본 또는 이 폴더의 하네스를 사용할 수 있으나 actual-1~4 대신 존재하지 않는 새 실행 디렉터리 이름을 인자로 지정한다. 기존 로그/fixture에 덮어쓰지 않는다.6920/3322가 비어 있어야 하며 별도 임시 자격 증명/카탈로그로 시작한다. 성공·실패 모두 생성된 실행별 state에는 시험용 자격 증명이 들어갈 수 있으므로 추적할 때는 결과와 필요한 화면·해시만 선별한다.

business.mjs는 최초 실패를 보존한 기록이다. URI 선택자 및 종료 helper를 바로잡은 business-resume.mjs가 첫11사례, business-private-resume.mjs가 다음5신규사례, business-additional.mjs가 다음7신규사례를 담당한다. 중복 readiness/version 사례를 빼면23고유사례다. 과거 실패 스크립트 자체를 다시 실행할 필요는 없다. 이번 작업은 설치/운영 실행을 승인하지 않는다.
