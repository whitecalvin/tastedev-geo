import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { ServerCompare } from '@/components/server-compare';
import { CatalogDiff } from '@/components/catalog-diff';

// 서버 비교 — 레이어 하나 맞대기(위)와 설정 차이 · 골라 옮기기(아래).
export default function Page() { return <div className="flex flex-col gap-8"><ServerCompare /><CatalogDiff /></div>; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('서버 비교') };
}
