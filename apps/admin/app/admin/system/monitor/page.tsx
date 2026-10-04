import type { Metadata } from 'next';
import { Monitor } from '@/components/monitor';
export default function Page() { return <Monitor />; }

export const metadata: Metadata = { title: '모니터링' };
