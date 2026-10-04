import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { TileCache } from '@/components/tile-cache';
export default function Page() { return <TileCache />; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('타일 캐시') };
}
