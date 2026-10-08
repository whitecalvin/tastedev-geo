import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { SystemPanel } from '@/components/system-panel';
import { SampleData } from '@/components/sample-data';

// 운영 작업 — Reload · Reset(위)과 GeoServer 샘플 데이터 넣기(아래, TASTEGEO 연결).
export default function Page() { return <div className="flex flex-col gap-8"><SystemPanel section="operations" /><SampleData /></div>; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('운영 작업') };
}
