'use client';

import { KIND_LABEL, VERDICT_LABEL, verdictCounts, type RestMigrationReport, type Verdict } from '@/lib/tastegeo/migration';
import { EmptyState } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { Badge, type BadgeTone } from '@/components/ui/badge';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { currentTag, useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';

const TONE: Record<Verdict, BadgeTone> = { supported: 'ok', partial: 'warning', unsupported: 'danger' };

/** GeoServer 연결 점검 결과 — 판정별 수와 항목 표(전환 마법사의 점검 단계). */
export function MigrationReport({ report }: { report: RestMigrationReport }) {
  const t = useT();
  const [filter, setFilter] = useTabState<Verdict | 'all' | 'problems'>('migration.restFilter', 'problems');
  const counts = verdictCounts(report.items);
  const shown = report.items.filter((item) => (filter === 'all' ? true : filter === 'problems' ? item.verdict !== 'supported' : item.verdict === filter));
  return (
    <>
      <dl className="grid grid-cols-2 gap-2 text-sm sm:grid-cols-5">
        <div className="rounded-md border border-line px-3 py-2"><dt className="text-xs text-muted">{t('워크스페이스 · 레이어')}</dt><dd className="mt-0.5 font-semibold tabular-nums">{report.counts.workspaces} · {report.counts.layers.toLocaleString(currentTag())}</dd></div>
        {(['supported', 'partial', 'unsupported'] as const).map((verdict) => (
          <button key={verdict} type="button" onClick={() => setFilter(verdict)} aria-pressed={filter === verdict} className={`rounded-md border px-3 py-2 text-left ${filter === verdict ? 'border-accent' : 'border-line'}`}>
            <dt className="text-xs text-muted">{t(VERDICT_LABEL[verdict])}</dt><dd className="mt-0.5 font-semibold tabular-nums">{counts[verdict]}</dd>
          </button>
        ))}
        <button type="button" onClick={() => setFilter(filter === 'all' ? 'problems' : 'all')} className="rounded-md border border-line px-3 py-2 text-left">
          <dt className="text-xs text-muted">{t('보기')}</dt><dd className="mt-0.5 text-sm font-semibold">{filter === 'all' ? t('모두') : filter === 'problems' ? t('손봐야 + 안 옮겨짐') : t(VERDICT_LABEL[filter])}</dd>
        </button>
      </dl>
      {report.unchecked ? <p className="text-xs text-muted">{t('항목이 많아')} {report.unchecked}{t('개는 자세히 보지 않았습니다.')}</p> : null}
      {report.errors.length ? <Notice tone="warning" title={t('읽지 못한 것')}>{report.errors.slice(0, 8).join(' · ')}{report.errors.length > 8 ? t(' 외 {0}개', report.errors.length - 8) : ''}</Notice> : null}
      {shown.length === 0 ? <EmptyState>{filter === 'problems' ? t('손볼 것이 없습니다 — 모두 그대로 옮겨집니다.') : t('해당 항목이 없습니다.')}</EmptyState> : (
        <TableWrap label={t('점검 결과')}>
          <thead><tr><Th>{t('판정')}</Th><Th>{t('종류')}</Th><Th>{t('이름')}</Th><Th>{t('형식')}</Th><Th>{t('할 일')}</Th></tr></thead>
          <tbody>
            {shown.map((item) => (
              <tr key={`${item.kind}:${item.name}`}>
                <Td label={t('판정')}><Badge tone={TONE[item.verdict]}>{t(VERDICT_LABEL[item.verdict])}</Badge></Td>
                <Td label={t('종류')} className="whitespace-nowrap">{t(KIND_LABEL[item.kind])}</Td>
                <Td label={t('이름')} className="font-mono text-xs">{item.name}</Td>
                <Td label={t('형식')} className="font-mono text-xs">{item.type}</Td>
                <Td label={t('할 일')} className="text-xs leading-relaxed">{t(item.reason)}</Td>
              </tr>
            ))}
          </tbody>
        </TableWrap>
      )}
    </>
  );
}
