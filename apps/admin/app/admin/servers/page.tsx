import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { ServerManager } from '@/components/servers/server-manager';

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('연결 관리') };
}

export default function ServersPage() {
  return <ServerManager />;
}
