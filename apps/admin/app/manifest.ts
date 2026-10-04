import type { MetadataRoute } from 'next';
import { getLang, getT } from '@/lib/i18n/server';

// 설치 앱(PWA) 정보 — 설명 · 언어는 요청한 브라우저의 화면 언어로(쿠키 · Accept-Language).

export default async function manifest(): Promise<MetadataRoute.Manifest> {
  const [t, lang] = await Promise.all([getT(), getLang()]);
  return {
    id: '/',
    name: 'TASTEGEO Admin',
    short_name: 'TASTEGEO',
    description: t('TASTEGEO 공간정보 서버 운영 콘솔'),
    lang,
    start_url: '/',
    scope: '/',
    display: 'standalone',
    background_color: '#0f1215',
    theme_color: '#0f1215',
    categories: ['developer', 'productivity', 'utilities'],
    icons: [
      { src: '/icons/icon-192.png', sizes: '192x192', type: 'image/png', purpose: 'any' },
      { src: '/icons/icon-512.png', sizes: '512x512', type: 'image/png', purpose: 'any' },
      { src: '/icons/maskable-512.png', sizes: '512x512', type: 'image/png', purpose: 'maskable' },
    ],
  };
}
