import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { Migration } from '@/components/migration';
export default function Page() { return <Migration />; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('마이그레이션 점검') };
}
