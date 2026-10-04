import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { MapPreview } from '@/components/map-preview';
export default function Page() { return <MapPreview />; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('지도 미리보기') };
}
