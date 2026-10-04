import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { SldEditor } from '@/components/sld-editor';
export default function Page() { return <SldEditor />; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('스타일 편집기') };
}
