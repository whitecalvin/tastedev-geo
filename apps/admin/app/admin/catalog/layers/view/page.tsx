import type { Metadata } from 'next';
import { LayerDetail } from '@/components/layer-detail';
export default function Page() { return <LayerDetail />; }

export const metadata: Metadata = { title: '레이어 상세' };
