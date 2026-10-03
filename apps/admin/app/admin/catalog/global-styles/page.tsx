import type { Metadata } from 'next';
import { ResourceManager } from '@/components/resource-manager';
export default function Page() { return <ResourceManager resource="global-styles" />; }

export const metadata: Metadata = { title: '전역 스타일' };
