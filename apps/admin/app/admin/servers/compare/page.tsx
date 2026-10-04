import type { Metadata } from 'next';
import { ServerCompare } from '@/components/server-compare';
export default function Page() { return <ServerCompare />; }

export const metadata: Metadata = { title: '서버 비교' };
