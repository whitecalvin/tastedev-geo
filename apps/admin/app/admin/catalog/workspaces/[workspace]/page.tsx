import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { ResourceManager } from '@/components/resource-manager';
export default async function Page({ params }: { params: Promise<{ workspace: string }> }) { await params; return <ResourceManager resource="workspaces" />; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('워크스페이스') };
}
