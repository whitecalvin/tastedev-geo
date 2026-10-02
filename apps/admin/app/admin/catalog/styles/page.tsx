import type { Metadata } from 'next';
import { ResourceManager } from '@/components/resource-manager';
export default function Page() { return <ResourceManager resource="styles" />; }

export const metadata: Metadata = { title: '스타일' };
