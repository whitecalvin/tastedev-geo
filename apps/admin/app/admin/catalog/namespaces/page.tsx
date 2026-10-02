import type { Metadata } from 'next';
import { ResourceManager } from '@/components/resource-manager';
export default function Page() { return <ResourceManager resource="namespaces" />; }

export const metadata: Metadata = { title: '네임스페이스' };
