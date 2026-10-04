import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { StoreWizard } from '@/components/store-wizard';
export default function Page() { return <StoreWizard />; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('저장소 마법사') };
}
