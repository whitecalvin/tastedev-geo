import type { Metadata } from 'next';
import { ResourceManager } from '@/components/resource-manager';
export default function Page() { return <ResourceManager resource="datastores" />; }

export const metadata: Metadata = { title: '데이터스토어' };
