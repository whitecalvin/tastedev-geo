import type { Metadata } from 'next';
import { ResourceManager } from '@/components/resource-manager';
export default function Page() { return <ResourceManager resource="feature-types" />; }

export const metadata: Metadata = { title: '피처 타입' };
