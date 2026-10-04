import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { LayerDetail } from '@/components/layer-detail';
export default function Page() { return <LayerDetail />; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('레이어 상세') };
}
