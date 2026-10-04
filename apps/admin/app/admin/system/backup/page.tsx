import type { Metadata } from 'next';
import { Backup } from '@/components/backup';
export default function Page() { return <Backup />; }

export const metadata: Metadata = { title: '백업 · 복원' };
