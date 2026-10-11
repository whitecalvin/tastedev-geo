import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { TileCache } from '@/components/tile-cache';
import { TilePackages } from '@/components/tile-packages';
export default function Page() { return <div className="flex flex-col gap-8"><TileCache /><TilePackages /></div>; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('타일 캐시') };
}
