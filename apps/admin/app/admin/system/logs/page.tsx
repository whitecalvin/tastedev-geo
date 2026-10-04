import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { ServerLog } from '@/components/server-log';
export default function Page() { return <ServerLog />; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('서버 로그') };
}
