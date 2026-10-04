'use client';

import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { ChevronRight, Plus } from 'lucide-react';
import { KIND_LABELS } from '@/lib/servers/kinds';
import { PageHeader } from '@/components/ui/page-header';
import { EmptyState, Section } from '@/components/ui/section';
import { buttonClass } from '@/lib/ui';
import { KindIcon } from './server-badges';
import { selectServer, useServers } from './server-store';
import { useT } from '@/lib/i18n/client';

/**
 * 연결 고르기 — 고른 연결이 없을 때의 첫 화면(대시보드 자리). DB 관리 도구처럼 고르기 전에는 어느 서버에도 접속하지 않는다.
 * 고르면 그 연결의 대시보드가 열린다(server-store 의 selectServer 가 쿠키를 적고 화면을 새로 그린다).
 */
export function ChooseConnection() {
  const t = useT();
  const router = useRouter();
  const servers = useServers();
  return (
    <div className="flex flex-col gap-8">
      <PageHeader eyebrow={t('연결')} title={t('사용할 연결 고르기')} description={t('고른 연결의 서버에만 접속합니다. 고르기 전에는 어느 서버에도 접속하지 않습니다.')}>
        <Link href="/admin/servers?action=add" className={buttonClass}><Plus size={14} aria-hidden="true" />{t('연결 더하기')}</Link>
      </PageHeader>
      <Section title={t('연결')} aside={t('{0}개', servers.servers.length)}>
        {servers.servers.length === 0 ? <EmptyState>{servers.error ?? t('등록된 연결이 없습니다.')}</EmptyState> : (
          <ul className="m-0 grid list-none gap-2 p-0 sm:grid-cols-2">
            {servers.servers.map((one) => (
              <li key={one.id}>
                <button
                  type="button"
                  onClick={() => { void selectServer(one.id, router); }}
                  className="flex w-full items-center gap-3 rounded-md border border-line bg-surface px-4 py-3 text-left hover:border-accent"
                >
                  <KindIcon kind={one.kind} size={18} />
                  <span className="min-w-0 flex-1">
                    <span className="block truncate font-semibold">{one.name}</span>
                    <span className="block truncate font-mono text-xs text-muted">{KIND_LABELS[one.kind]} · {one.baseUrl}</span>
                  </span>
                  <ChevronRight size={16} aria-hidden="true" className="shrink-0 text-muted" />
                </button>
              </li>
            ))}
          </ul>
        )}
      </Section>
    </div>
  );
}
