import type { Metadata } from 'next';
import { ResourceManager } from '@/components/resource-manager';
export default async function Page({ params }: { params: Promise<{ workspace: string }> }) { await params; return <ResourceManager resource="workspaces" />; }

export const metadata: Metadata = { title: '워크스페이스' };
