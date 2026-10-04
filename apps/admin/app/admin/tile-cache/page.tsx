import type { Metadata } from 'next';
import { TileCache } from '@/components/tile-cache';
export default function Page() { return <TileCache />; }

export const metadata: Metadata = { title: '타일 캐시' };
