import type { Metadata } from 'next';
import { CswPanel } from '@/components/csw-panel';

// CSW — 고른 서버의 카탈로그 서비스 주소와 레코드 검색.
export default function Page() { return <CswPanel />; }

export const metadata: Metadata = { title: 'CSW' };
