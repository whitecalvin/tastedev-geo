import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { DataExtract } from '@/components/data-extract';
export default function Page() { return <DataExtract />; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('데이터 추출') };
}
