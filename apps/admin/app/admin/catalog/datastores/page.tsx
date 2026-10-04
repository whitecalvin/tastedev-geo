import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { ResourceManager } from '@/components/resource-manager';
export default function Page() { return <ResourceManager resource="datastores" />; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('데이터스토어') };
}
