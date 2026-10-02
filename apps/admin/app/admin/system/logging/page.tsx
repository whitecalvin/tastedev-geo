import type { Metadata } from 'next';
import { SystemPanel } from '@/components/system-panel';
export default function Page() { return <SystemPanel section="logging" />; }

export const metadata: Metadata = { title: '로깅' };
