# TasteGeo brand assets

## Brand

| File | Purpose |
| --- | --- |
| `brand/logo-mark.svg` | Deterministic, scalable symbol |
| `brand/logo-horizontal.svg` | Deterministic product wordmark |
| `brand/logo-horizontal-generated.png` | Generated transparent presentation lockup |
| `brand/app-icon-master.png` | High-resolution app-icon source |
| `brand/brand-board.png` | Identity overview and visual direction |
| `brand/pwa-wide-master.png` | Wide campaign/PWA source artwork |
| `brand/pwa-portrait-master.png` | Portrait launch-art source |
| `brand/BRAND_GUIDE.md` | Meaning, colors, typography, and usage |

## PWA exports

| File | Size | Recommended use |
| --- | ---: | --- |
| `pwa/favicon-32.png` | 32×32 | Browser favicon |
| `pwa/apple-touch-icon-180.png` | 180×180 | Apple home-screen icon |
| `pwa/pwa-icon-192.png` | 192×192 | PWA standard icon |
| `pwa/pwa-icon-512.png` | 512×512 | PWA standard icon |
| `pwa/pwa-icon-maskable-512.png` | 512×512 | PWA maskable icon |
| `pwa/og-image-1200x630.png` | 1200×630 | Open Graph/social preview |
| `pwa/pwa-install-wide-1280x720.png` | 1280×720 | Wide install presentation |
| `pwa/pwa-launch-portrait-1170x2532.png` | 1170×2532 | Portrait launch artwork |
| `pwa/manifest.webmanifest` | — | Ready-to-adapt manifest |

The Rust server does not currently expose a PWA shell, so these files are packaged without changing server routes. When a web shell is added, copy or serve the `pwa` directory from its public root and link it from the document head:

```html
<link rel="manifest" href="/pwa/manifest.webmanifest">
<link rel="icon" type="image/png" sizes="32x32" href="/pwa/favicon-32.png">
<link rel="apple-touch-icon" sizes="180x180" href="/pwa/apple-touch-icon-180.png">
<meta name="theme-color" content="#0B1110">
<meta property="og:image" content="/pwa/og-image-1200x630.png">
```
