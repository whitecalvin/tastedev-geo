import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { ControlFlowPanel } from '@/components/control-flow';
export default function Page() { return <ControlFlowPanel />; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('요청 제한') };
}
