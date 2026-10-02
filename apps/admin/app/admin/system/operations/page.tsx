import type { Metadata } from 'next';
import { SystemPanel } from '@/components/system-panel';
export default function Page() { return <SystemPanel section="operations" />; }

export const metadata: Metadata = { title: '운영 작업' };
