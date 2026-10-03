import type { Metadata } from 'next';
import { getDashboardSnapshot } from '@/lib/tastegeo/dashboard';
import { DashboardView } from '@/components/dashboard-view';
import { ChooseConnection } from '@/components/servers/choose-connection';

export const metadata: Metadata = { title: '대시보드' };
export const dynamic = 'force-dynamic';

export default async function DashboardPage() {
  // 연결을 고르기 전에는 어느 서버에도 묻지 않고 고르기 화면을 보인다.
  const snapshot = await getDashboardSnapshot();
  return snapshot ? <DashboardView initial={snapshot} /> : <ChooseConnection />;
}
