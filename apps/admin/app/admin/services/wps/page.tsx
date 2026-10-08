import type { Metadata } from 'next';
import { WpsPanel } from '@/components/wps-panel';

// WPS — 고른 서버의 공정을 골라 실행해 본다(TASTEGEO 의 JTS: 기하 공정).
export default function Page() { return <WpsPanel />; }

export const metadata: Metadata = { title: 'WPS' };
