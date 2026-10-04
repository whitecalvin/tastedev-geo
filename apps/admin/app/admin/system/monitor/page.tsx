import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { Monitor } from '@/components/monitor';
export default function Page() { return <Monitor />; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('모니터링') };
}
