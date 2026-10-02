# TASTEGEO 상표

2026-10-02 TASTEDEV 제품군 꼴(소프트 타입 · 남색과 파랑)로 새로 그렸습니다. 예전의 초록 · 주황 "T + 지형층" 상표는 걷어냈습니다.

## 마크

지도 레이어 세 장을 쌓은 모양입니다. 맨 위는 파랑으로 채운 마름모 판(지금 보는 레이어)이고, 그 아래 남색 쉐브론 두 장이 데이터 · 서비스 층입니다.
제품군 마크(FILES · FTP · MAIL · SSH · CAD · ZIP · ETL)와 같은 규칙을 따릅니다.

- 획 두께는 1024 격자에서 100이고 끝과 꺾임은 둥글습니다.
- 색은 남색과 파랑 두 가지, 파랑은 강조 하나에만 씁니다.
- 지구본 · 핀 · 나침반은 쓰지 않습니다.

## 워드마크

두 가지를 씁니다.

- **가로 · 세로 로고(기본)** — TASTEDEV 제품군 공통 둥근 `tastedev` 워드마크(남색 `#102A4C`) 아래에 스카이블루 `GEO`(Segoe UI Semibold).
  다른 제품(FILES · MAIL …)의 소프트 타입 로고와 같은 배치 · 같은 규격입니다. 공유 카드에는 슬로건 "세상의 앱을, 더 좋은 취향으로 다시 개발하다."가 붙습니다.
- **스플래시 로고** — `TASTE` + `GEO` 를 한 줄에 대문자로, Segoe UI Bold. 제품군 대문자 스플래시 v2 격자(680×160, 마크 칸 128, T 첫 열 x=184)와 같습니다.

| 바탕 | TASTE | GEO | 마크 |
| --- | --- | --- | --- |
| 밝은 바탕 | 남색 `#102A4C` | 스카이블루 `#469BEA` | 원색 |
| 어두운 바탕 | `#ECE8F6` | 스카이블루 그대로 | 남색 → `#ECE8F6` |

## 색

| 이름 | 값 | 쓰임 |
| --- | --- | --- |
| 마크 남색 | `#0E2B51` | 쉐브론 |
| 마크 파랑 | `#4099F0` | 맨 위 판 |
| 글자 남색 | `#102A4C` | 밝은 바탕 워드마크 |
| 스카이블루 | `#469BEA` | `GEO` |
| 셸 바탕 | `#0F1215` | 관리자 셸 · 공유 카드 · PWA 테마색 |

## 파일

| 파일 | 쓰임 |
| --- | --- |
| `mark.svg` | 벡터 마크(그린 좌표 그대로) |
| `mark-1024.png`, `mark-1024-reverse.png` | 마크 래스터(밝은 · 어두운 바탕) |
| `app-icon-1024.png` | 흰 판 위 앱 아이콘 |
| `logo-horizontal.png`, `logo-horizontal-reverse.png` | 가로 로고 `tastedev` + `GEO`(밝은 · 어두운 바탕), 1500×360 |
| `logo-stacked.png` | 세로 로고 1024×1024 |
| `splash-logo@2x.png`, `splash-logo-dark@2x.png` | 대문자 스플래시 로고 `TASTEGEO` 680×160 |
| `../pwa/*` | favicon · PWA 아이콘 · 공유 카드 |
| `../platform/windows/tastegeo.ico`, `../platform/macos/tastegeo.icns`, `../platform/linux/<크기>/tastegeo.png` | 설치본 아이콘 |

원본과 생성 스크립트는 TASTEDEV 작업 공간의 `resources/branding/tastedev-geo-soft-type-20261002/` 입니다 —
`make-geo-brand.py`(마크 · 대문자 워드마크 · 아이콘) 다음 `make-geo-family.py`(제품군 꼴 로고 · 인증 로고 · 공유 카드 · 히어로 · 브랜드 보드).
웹 관리자(`apps/admin`)는 같은 파일을 `public/brand` · `public/icons` · `app/` 에 복사해 씁니다.
