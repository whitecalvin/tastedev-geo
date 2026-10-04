import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { SystemPanel } from '@/components/system-panel';
export default function Page() { return <SystemPanel section="security" />; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('보안') };
}
