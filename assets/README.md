# TASTEGEO brand assets

상표의 뜻과 색은 `brand/BRAND_GUIDE.md` 를 보세요. 원본과 생성 스크립트는 TASTEDEV 작업 공간의
`resources/branding/tastedev-geo-soft-type-20261002/make-geo-brand.py` 입니다(2026-10-02, 제품군 소프트 타입 꼴).

## Brand

| File | Purpose |
| --- | --- |
| `brand/mark.svg` | 벡터 마크 |
| `brand/mark-1024.png` · `brand/mark-1024-reverse.png` | 마크 래스터(밝은 · 어두운 바탕) |
| `brand/app-icon-1024.png` | 흰 판 위 앱 아이콘 |
| `brand/logo-horizontal.png` · `brand/logo-horizontal-reverse.png` | 가로 로고 `tastedev` + `GEO`(밝은 · 어두운 바탕) |
| `brand/logo-stacked.png` | 세로 로고 |
| `brand/splash-logo@2x.png` · `brand/splash-logo-dark@2x.png` | 대문자 스플래시 로고 `TASTEGEO` |
| `brand/BRAND_GUIDE.md` | 뜻 · 색 · 쓰임 |

## PWA exports

| File | Size | Recommended use |
| --- | ---: | --- |
| `pwa/favicon-32.png` | 32×32 | Browser favicon |
| `pwa/apple-touch-icon-180.png` | 180×180 | Apple home-screen icon |
| `pwa/pwa-icon-192.png` | 192×192 | PWA standard icon |
| `pwa/pwa-icon-512.png` | 512×512 | PWA standard icon · Linux 설치본 아이콘(`tools/prepare-linux-release.ps1`) |
| `pwa/pwa-icon-maskable-512.png` | 512×512 | PWA maskable icon |
| `pwa/og-image-1200x630.png` | 1200×630 | Open Graph/social preview |
| `pwa/manifest.webmanifest` | — | Ready-to-adapt manifest |

## Platform icons

| File | Use |
| --- | --- |
| `platform/windows/tastegeo.ico` | Windows 설치본 · 서비스 아이콘(16~256) |
| `platform/macos/tastegeo.icns` | macOS 앱 아이콘(32~1024) |
| `platform/linux/<size>/tastegeo.png` | Linux hicolor 아이콘(16~512) |

The Rust server does not expose a web shell. 웹 관리자는 `apps/admin`(Next.js) 이고, 같은 상표를 자기 `public/` 에 두고 씁니다.
