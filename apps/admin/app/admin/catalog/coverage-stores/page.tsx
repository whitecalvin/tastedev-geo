import type { Metadata } from 'next';
import { ResourceManager } from '@/components/resource-manager';
export default function Page() { return <ResourceManager resource="coverage-stores" />; }

export const metadata: Metadata = { title: '커버리지스토어' };
