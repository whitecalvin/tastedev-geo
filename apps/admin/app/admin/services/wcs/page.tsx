import type { Metadata } from 'next';
import { ServicePanel } from '@/components/service-panel';
export default function Page() { return <ServicePanel service="wcs" />; }

export const metadata: Metadata = { title: 'WCS' };
