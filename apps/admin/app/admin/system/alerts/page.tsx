import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { Alerts } from '@/components/alerts';
export default function Page() { return <Alerts />; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('알림') };
}
