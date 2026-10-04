import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { ServerCompare } from '@/components/server-compare';
export default function Page() { return <ServerCompare />; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('서버 비교') };
}
