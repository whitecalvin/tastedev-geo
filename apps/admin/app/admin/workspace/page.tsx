import Link from 'next/link';
import { getT } from '@/lib/i18n/server';
import { buttonClass } from '@/lib/ui';
import { WorkspaceDrafts } from '@/components/workspace-drafts';

export default async function EmptyWorkspacePage() {
  const t = await getT();
  return (
    <section className="mx-auto max-w-xl px-6 py-16" aria-labelledby="empty-workspace-title">
      <h1 id="empty-workspace-title" className="text-lg font-semibold text-ink">{t('열린 화면이 없습니다')}</h1>
      <p className="mt-3 text-sm text-muted">{t('왼쪽 서버 트리에서 작업할 화면을 선택하세요.')}</p>
      <div className="mt-6 flex flex-wrap gap-3">
        <Link className={buttonClass} href="/admin/dashboard">{t('대시보드 열기')}</Link>
        <Link className={buttonClass} href="/admin/servers">{t('연결 관리')}</Link>
      </div>
      <WorkspaceDrafts />
    </section>
  );
}
