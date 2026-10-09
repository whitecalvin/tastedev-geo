import type { Metadata } from 'next';
import { DataUpload } from '@/components/data-upload';

// 데이터 올리기 — Shapefile(zip) · GeoPackage · GeoTIFF 를 올려 저장소와 레이어를 만든다.
export default function Page() { return <DataUpload />; }

export const metadata: Metadata = { title: 'Upload' };
