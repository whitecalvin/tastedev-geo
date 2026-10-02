import type { Metadata } from 'next';
import { MapPreview } from '@/components/map-preview';
export default function Page() { return <MapPreview />; }

export const metadata: Metadata = { title: '지도 미리보기' };
