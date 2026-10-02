import type { Metadata } from 'next';
import { getDashboardSnapshot } from '@/lib/tastegeo/dashboard';
import { DashboardView } from '@/components/dashboard-view';

export const metadata: Metadata = { title: '대시보드' };
export const dynamic = 'force-dynamic';

export default async function DashboardPage() {
  return <DashboardView initial={await getDashboardSnapshot()} />;
}
