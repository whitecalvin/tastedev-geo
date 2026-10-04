import type { Metadata } from 'next';
import { ServerLog } from '@/components/server-log';
export default function Page() { return <ServerLog />; }

export const metadata: Metadata = { title: '서버 로그' };
