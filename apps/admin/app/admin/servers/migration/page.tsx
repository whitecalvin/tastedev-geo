import type { Metadata } from 'next';
import { Migration } from '@/components/migration';
export default function Page() { return <Migration />; }

export const metadata: Metadata = { title: '마이그레이션 점검' };
