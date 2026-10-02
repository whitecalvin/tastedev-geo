import type { Metadata } from 'next';
import { ResourceManager } from '@/components/resource-manager';
export default function Page() { return <ResourceManager resource="layer-groups" />; }

export const metadata: Metadata = { title: '레이어 그룹' };
