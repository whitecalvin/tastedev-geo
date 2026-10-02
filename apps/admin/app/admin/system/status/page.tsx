import type { Metadata } from 'next';
import { SystemPanel } from '@/components/system-panel';
export default function Page() { return <SystemPanel section="status" />; }

export const metadata: Metadata = { title: '시스템 상태' };
