'use client';

import Link from 'next/link';
import { useEffect, useState } from 'react';
import { useRouter } from 'next/navigation';
import { Pencil, RefreshCw, Trash2 } from 'lucide-react';
import { AUTH_LABELS, KIND_LABELS, type ServerConnectionView } from '@/lib/servers/kinds';
import { useT, currentTag } from '@/lib/i18n/client';
import { buttonClass, dangerButtonClass } from '@/lib/ui';
import { PageHeader } from '@/components/ui/page-header';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { probeServer, refreshServers, selectServer, useServers } from './server-store';
import { k } from '@/lib/i18n/format';

export function ServerSummary({ connection, canEdit, canProbe }: { connection: ServerConnectionView; canEdit: boolean; canProbe: boolean }) {
  const t = useT(), router = useRouter(), servers = useServers();
  const [problem, setProblem] = useState<string | null>(null);
  const status = servers.statuses[connection.id];
  const active = servers.activeId === connection.id;
  useEffect(() => {
    if (active && canProbe && !status) void probeServer(connection.id);
  }, [active, canProbe, connection.id, status]);
  async function activate() {
    setProblem(await selectServer(connection.id, router, `/admin/servers/view?id=${encodeURIComponent(connection.id)}`));
  }
  async function refresh() {
    await refreshServers();
    if (canProbe) await probeServer(connection.id);
    router.refresh();
  }
  const labels: Record<string, string> = { online: k('연결됨'), offline: k('연결되지 않음'), checking: k('확인 중…') };
  const rows: [string, string][] = [
    [k('연결 이름'), connection.name], [k('종류'), KIND_LABELS[connection.kind]], [k('주소'), connection.baseUrl],
    [k('현재 사용 여부'), t(active ? k('현재 사용 중') : k('현재 사용하지 않음'))],
    [k('연결 상태'), t(status ? labels[status.state] : k('아직 확인하지 않음'))],
    [k('응답 시간'), status?.ms != null ? `${status.ms} ms` : '—'],
    [k('마지막 확인 시각'), status?.checkedAt ? new Date(status.checkedAt).toLocaleString(currentTag()) : '—'],
    [k('서버 버전'), status?.version || '—'], [k('인증 방식'), t(AUTH_LABELS[connection.authMode])],
    ...(connection.authMode === 'basic' ? [[k('계정 이름'), connection.username] as [string, string]] : []),
    [k('비밀 값'), t(connection.hasSecret ? k('저장됨 · 값은 표시하지 않음') : k('저장된 비밀 값 없음'))],
    [k('요청 제한 시간'), `${connection.timeoutMs} ms`],
  ];
  return <div className="space-y-5" data-server-summary={connection.id}>
    <PageHeader title={t('서버 연결 요약')} description={connection.name}>
      <button type="button" className={buttonClass} disabled={status?.state === 'checking'} onClick={() => void refresh()}><RefreshCw size={14} aria-hidden="true" />{t('다시 확인')}</button>
      {canEdit ? <Link href={`/admin/servers?action=edit&id=${encodeURIComponent(connection.id)}`} className={buttonClass}><Pencil size={14} aria-hidden="true" />{t('연결 수정')}</Link> : null}
      {canEdit && !connection.builtin ? <Link href={`/admin/servers?action=delete&id=${encodeURIComponent(connection.id)}`} className={dangerButtonClass}><Trash2 size={14} aria-hidden="true" />{t('삭제…')}</Link> : null}
    </PageHeader>
    {problem ? <Notice tone="danger">{t(problem)}</Notice> : null}
    {connection.builtin ? <Notice tone="accent">{t('기본 연결은 읽기 전용입니다. 수정·삭제·되돌리기는 운영자 설정에서 관리하세요.')}{connection.overridden ? <> {t('기존에 저장된 기본 연결 설정을 사용 중이며 그대로 보존합니다.')}</> : null}</Notice> : null}
    <Section title={t('연결 정보')}>
      <dl className="grid min-w-0 grid-cols-[minmax(7rem,auto)_minmax(0,1fr)] gap-x-5 gap-y-3 text-sm">
        {rows.map(([label, value]) => <div key={label} className="contents"><dt className="text-muted">{t(label)}</dt><dd className="min-w-0 break-all">{value}</dd></div>)}
      </dl>
    </Section>
    {!active ? <button type="button" className={buttonClass} onClick={() => void activate()}>{t('이 연결 사용')}</button> : null}
    <p className="text-sm text-muted">{t('카탈로그와 OGC 서비스 현황은 이 서버 아래의 대시보드 노드에서 확인하세요.')}</p>
  </div>;
}
