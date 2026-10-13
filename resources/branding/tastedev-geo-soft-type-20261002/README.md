# TASTEGEO 상표 (2026-10-02)

제품군 소프트 타입 꼴(남색 + 파랑, 굵고 둥근 선)로 새로 그린 TASTEGEO 마크 · 워드마크 · 아이콘. 예전 초록 · 주황 상표(T + 지형층)를 갈음한다.

- 마크: 지도 레이어 세 장 — 맨 위 채운 마름모 판(파랑 `#4099F0`), 아래 쉐브론 두 장(남색 `#0E2B51`), 획 100/1024. 처음 시안(마름모 테두리 + 가운데 점)은 눈처럼 보여 버렸다.
- 워드마크: `TASTE`(남색 `#102A4C`, 어두운 바탕 `#ECE8F6`) + `GEO`(스카이블루 `#469BEA`), workspace 공용 대문자 스플래시 v2 격자(`../../../../../../resources/branding/tastedev-uppercase-splash-20261002`)와 같다.
- 만든 것: `logo/`(mark.svg 진짜 벡터 · mark-1024 · 반전본 · 64/128 · app-icon-1024 · logo-horizontal · 반전본), `splash/`, `favicon/`, `pwa/`,
  `platform/windows/tastegeo.ico`, `platform/linux/<크기>/tastegeo.png`, `social/og-1200x630.png`, `preview.png`.
- 다시 만들기: `C:\Users\whitecalvin\anaconda3\python.exe make-geo-brand.py`(Pillow, Segoe UI Bold · 맑은 고딕).
- 제품 저장소 사본: `sources/v1.0/tastedev-geo/assets/`(brand · pwa · platform, 옛 파일 이름 유지), 웹 관리자 `sources/v1.0/tastedev-geo/apps/admin/public/{brand,icons}` · `app/{icon.png,apple-icon.png,favicon.ico,opengraph-image.png}`.

## 제품군 꼴 이미지 묶음 — `tastedev-geo/` (2026-10-02, 사용자 요청 "브랜드 이미지 생성하기 TASTEDEV 컨셉에 맞게")

`make-geo-family.py` 가 workspace 공용 `../../../../../../resources/branding/tastedev-soft-type-navy-blue-20260921/export-assets.cjs` 와 같은 배치 · 규격으로 만든다. 생성 결과는 이 제품 resources 안에 둔다.
공통 둥근 `tastedev` 워드마크(그 묶음의 `tastedev/logo/wordmark.png`) + 스카이블루 `GEO` + 슬로건 "세상의 앱을, 더 좋은 취향으로 다시 개발하다."

- `logo/`: mark-1024 · app-icon-1024 · logo-horizontal(1500×360) · 반전본 · logo-stacked(1024)
- `auth/`: google-120 · google-512 · naver-140 · kakao-128 · github-app-200(투명 · 흰 바탕) — TASTEGEO 서비스 로고(각 회사 상표 아님)
- `pwa/` · `favicon/`(ICO 10프레임) · `platform/{windows/app.ico, macos/app.icns, linux/<크기>/tastedev-geo.png}`
- `social/og-1200x630.png`(흰 카드) · `social/hero-1600x650.png` · `splash/splash-logo@2x.png` · `brand-board/tastedev-geo-brand-board-1600x900.png`
- 순서: `make-geo-brand.py` → `make-geo-family.py`. 래스터만(가짜 SVG 없음), 벡터는 `logo/mark.svg` 하나.
