import type { Metadata } from 'next';
import { SystemPanel } from '@/components/system-panel';
export default function Page() { return <SystemPanel section="security" />; }

export const metadata: Metadata = { title: '보안' };
