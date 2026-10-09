import type { Metadata } from 'next';
import { OgcApiPanel } from '@/components/ogc-api-panel';

// OGC API — 고른 서버의 OGC API – Features · Tiles · Styles 주소와 컬렉션.
export default function Page() { return <OgcApiPanel />; }

export const metadata: Metadata = { title: 'OGC API' };
