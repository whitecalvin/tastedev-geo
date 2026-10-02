import type { Metadata } from 'next';
import { ServicePanel } from '@/components/service-panel';
export default function Page() { return <ServicePanel service="wfs" />; }

export const metadata: Metadata = { title: 'WFS' };
