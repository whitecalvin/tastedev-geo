import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { ResourceManager } from '@/components/resource-manager';
export default function Page() { return <ResourceManager resource="wfs-stores" />; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('외부 WFS 저장소') };
}
