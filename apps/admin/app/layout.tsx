import type { Metadata, Viewport } from 'next';
import { TooltipLayer } from '@/components/ui/tooltip-layer';
import { I18nProvider } from '@/lib/i18n/client';
import { catalogFor, getLang, getT, langChosen } from '@/lib/i18n/server';
import 'flag-icons/css/flag-icons.min.css';
import './pretendard.css';
import './shell.css';
import './globals.css';
import './announcements.css';

// 꼴은 tastedev-admin 과 같다(사용자 결정 2026-10-02): 어두운 IDE 셸이 기본, 레일 맨 아래 단추로 밝은 쪽.
// 아이콘 · 공유 카드는 app/icon.png · apple-icon.png · favicon.ico · opengraph-image.png 를 Next 가 붙인다.
// 원본: resources/branding/tastedev-geo-soft-type-20261002/make-geo-brand.py
// 설명은 화면 언어로(요청마다).
export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  const description = t('TASTEGEO 공간정보 서버 운영 콘솔');
  return {
    metadataBase: new URL(process.env.NEXT_PUBLIC_SITE_URL ?? 'http://localhost:3000'),
    title: {
      default: 'TASTEGEO Admin',
      template: '%s · TASTEGEO Admin',
    },
    description,
    manifest: '/manifest.webmanifest',
    robots: { index: false, follow: false },
    openGraph: { type: 'website', siteName: 'TASTEDEV', title: 'TASTEGEO Admin', description },
    twitter: { card: 'summary_large_image', title: 'TASTEGEO Admin', description },
  };
}

export const viewport: Viewport = {
  themeColor: '#0f1215',
  viewportFit: 'cover',
};

export default async function RootLayout({ children }: Readonly<{ children: React.ReactNode }>) {
  // 화면 언어 — 쿠키(고른 것) 또는 Accept-Language. 그 언어 카탈로그 하나만 화면에 실어 보낸다(lib/i18n).
  const [lang, chosen] = await Promise.all([getLang(), langChosen()]);
  return (
    // 그리기 전에 남긴 테마를 먼저 적어 밝은 쪽을 고른 사람에게 어두운 화면이 번쩍이지 않게 한다(public/theme-init.js).
    <html lang={lang} data-theme="dark" suppressHydrationWarning>
      <head>
        {/* eslint-disable-next-line @next/next/no-sync-scripts -- 그리기 전에 테마를 적어야 하므로 일부러 막는 스크립트(작은 같은 출처 파일) */}
        <script src="/theme-init.js" />
      </head>
      <body className="min-h-dvh">
        <I18nProvider lang={lang} catalog={catalogFor(lang)} chosen={chosen}>
          {children}
          {/* 앱 꼴 툴팁 — 화면의 title 을 이 말풍선으로 띄운다(components/ui/tooltip-layer.tsx). */}
          <TooltipLayer />
        </I18nProvider>
      </body>
    </html>
  );
}
