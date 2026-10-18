import type { Metadata } from 'next';
import { notFound } from 'next/navigation';
import { requireAdminSession } from '@/lib/auth/session';
import { getServerStore } from '@/lib/servers/active';
import { toView } from '@/lib/servers/connections';
import { getT } from '@/lib/i18n/server';
import { ServerSummary } from '@/components/servers/server-summary';

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('서버 연결 요약') };
}

export default async function ServerSummaryPage({ searchParams }: { searchParams: Promise<{ id?: string | string[] }> }) {
  const { id } = await searchParams;
  const user = await requireAdminSession(typeof id === 'string' ? `/admin/servers/view?id=${encodeURIComponent(id)}` : '/admin/servers');
  const store = getServerStore();
  const connection = typeof id === 'string' ? store.get(id) : undefined;
  if (!connection) notFound();
  return <ServerSummary connection={toView(connection)} canProbe={user?.role === 'admin'} canEdit={user?.role === 'admin' && store.editable && !connection.builtin} />;
}
