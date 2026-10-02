import type { Metadata } from 'next';
import { ServicePanel } from '@/components/service-panel';
export default function Page() { return <ServicePanel service="wmts" />; }

export const metadata: Metadata = { title: 'WMTS' };
