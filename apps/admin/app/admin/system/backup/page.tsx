import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { Backup } from '@/components/backup';
export default function Page() { return <Backup />; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('백업 · 복원') };
}
