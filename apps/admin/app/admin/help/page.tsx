import Link from 'next/link';
import { PageHeader } from '@/components/ui/page-header';
import { Section } from '@/components/ui/section';
import { getT } from '@/lib/i18n/server';
import { k } from '@/lib/i18n/format';

export const metadata = { title: k('도움말') };
export default async function Page() {
  const t = await getT();
  return <div className="flex flex-col gap-5">
    <PageHeader title={t('도움말')} description={t('서버 API 사용법과 요청 예제를 확인합니다.')} />
    <Section title={t('API 안내')}>
      <Link href="/admin/help/rest-api" className="text-accent underline">{t('REST API 문서 · 샘플 테스트')}</Link>
      <p className="mt-2 text-sm text-muted">{t('경로·메서드·인증·요청 및 응답 예제를 읽고 선택한 연결에서 샘플을 실행합니다.')}</p>
      <Link href="/admin/services/ogc" className="mt-3 inline-block text-accent underline">{t('OGC API · 피처 샘플')}</Link>
    </Section>
  </div>;
}
