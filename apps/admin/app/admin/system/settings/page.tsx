import type { Metadata } from 'next';
import { SystemPanel } from '@/components/system-panel';
export default function Page() { return <SystemPanel section="settings" />; }

export const metadata: Metadata = { title: '전역 설정' };
