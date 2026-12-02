'use client';

import { useEffect, useState } from 'react';
import { FolderSearch, LoaderCircle } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import { FILE_CLASS_LABEL, issueText } from '@/lib/tastegeo/migration';
import { SUMMARY_LABELS, type StateSummary } from '@/lib/tastegeo/backup';
import { MigrationWizard } from '@/components/migration-wizard';
import { PageHeader } from '@/components/ui/page-header';
import { EmptyState, Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { activeServer, useServers } from '@/components/servers/server-store';
import { currentTag, useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';

type DataDirReport = {
  imported: boolean;
  error?: string;
  summary?: StateSummary;
  issueCounts?: Record<string, number>;
  issues?: Array<{ path: string; code: string }>;
  issuesTruncated?: boolean;
  files: { total: number; bytes: number; classes: Record<string, number>; flagged: Array<{ path: string; class: string; reason: string }>; externalDependencies: string[] };
};

async function errorOf(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.trim().slice(0, 300) || `HTTP ${response.status}`; }
}

/** TASTEGEO 서버가 data_dir 복사본에 실제 가져오기를 돌린 보고. */
function DataDirCheck() {
  const t = useT();
  const servers = useServers();
  const server = activeServer(servers);
  const tastegeo = server?.kind === 'tastegeo';
  const [sources, setSources] = useState<{ configured: boolean; sources: string[] } | null>(null);
  const [source, setSource] = useTabState('migration.dataDirSource', '');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [report, setReport] = useTabState<DataDirReport | null>('migration.dataDirReport', null);

  useEffect(() => {
    if (!tastegeo) return;
    let alive = true;
    fetch('/api/tastegeo/migration/sources', { cache: 'no-store' }).then(async (response) => {
      if (!alive) return;
      if (!response.ok) { setError(response.status === 404 ? t('이 TASTEGEO 서버에는 마이그레이션 보고 API 가 없습니다(새 판으로 올리세요).') : await errorOf(response)); return; }
      const body = await response.json() as { configured: boolean; sources: string[] };
      setSources(body); setSource((current) => (body.sources.includes(current) ? current : body.sources[0] ?? ''));
    }).catch(() => undefined);
    return () => { alive = false; };
  }, [tastegeo, server?.id, t, setSource]);

  const run = async () => {
    setBusy(true); setError(null); setReport(null);
    try {
      const response = await fetch('/api/tastegeo/migration/report', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ source }) });
      if (!response.ok) { setError(await errorOf(response)); return; }
      setReport(await response.json() as DataDirReport);
    } catch { setError(t('관리 콘솔에 닿지 못했습니다.')); }
    finally { setBusy(false); }
  };

  return (
    <Section title={t('data_dir 점검')} aside={tastegeo ? t('{0} 에서 실제 가져오기', server?.name) : t('TASTEGEO 연결에서')}>
      <div className="flex flex-col gap-4">
        <p className="text-sm leading-relaxed text-muted">{t('GeoServer 의 data_dir 를 TASTEGEO 서버의 마이그레이션 폴더(TASTEGEO_MIGRATION_ROOT, 패키지 기본 /var/lib/tastegeo/migration) 아래에 복사해 두면, 서버가 자기 가져오기를 그대로 돌려 결과를 알려 줍니다. 설정 값은 보고에 담기지 않습니다.')}</p>
        {!tastegeo ? <EmptyState>{t('TASTEGEO 연결을 고르면 쓸 수 있습니다.')}</EmptyState>
          : sources && !sources.configured ? <Notice tone="warning">{t('이 서버에 마이그레이션 폴더가 설정되지 않았습니다. 서버 환경(server.env)에 TASTEGEO_MIGRATION_ROOT 를 넣고 서버를 다시 시작하세요.')}</Notice>
            : sources ? (
              sources.sources.length === 0 ? <EmptyState>{t('마이그레이션 폴더가 비어 있습니다. data_dir 를 하위 폴더로 복사하세요.')}</EmptyState> : (
                <div className="flex flex-wrap items-end gap-2">
                  <label className={labelClass}>{t('폴더')}<select value={source} onChange={(event) => setSource(event.target.value)} className={`${inputClass} font-mono`}>
                      {sources.sources.map((one) => <option key={one} value={one}>{one}</option>)}
                    </select>
                  </label>
                  <button type="button" onClick={() => void run()} disabled={busy || !source} className={primaryButtonClass}>
                    {busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <FolderSearch size={14} aria-hidden="true" />}{busy ? t('분석 중…') : t('분석')}
                  </button>
                </div>
              )
            ) : null}
        {error ? <Notice tone="danger" onClose={() => setError(null)}>{t(error)}</Notice> : null}
        {report ? (
          <>
            {report.imported && report.summary ? (
              <dl className="grid grid-cols-3 gap-2 text-sm sm:grid-cols-6">
                {SUMMARY_LABELS.map(([key, label]) => <div key={key} className="rounded-md border border-line px-3 py-2"><dt className="text-xs text-muted">{t(label)}</dt><dd className="mt-0.5 font-semibold tabular-nums">{report.summary![key].toLocaleString(currentTag())}</dd></div>)}
              </dl>
            ) : <Notice tone="danger" title={t('가져오기가 멈췄습니다')}>{report.error}</Notice>}
            <p className="text-xs text-muted">
              {t('파일')} {report.files.total.toLocaleString(currentTag())}{t('개 ·')} {Object.entries(report.files.classes).map(([key, count]) => `${FILE_CLASS_LABEL[key] ? t(FILE_CLASS_LABEL[key]) : key} ${count}`).join(' · ')}
              {report.files.externalDependencies.length ? t(' · 바깥 의존: {0}', report.files.externalDependencies.join(', ')) : ''}
            </p>
            {report.issueCounts && Object.keys(report.issueCounts).length ? (
              <TableWrap label={t('가져오기 문제')}>
                <thead><tr><Th>{t('문제')}</Th><Th className="text-right">{t('수')}</Th><Th>{t('예')}</Th></tr></thead>
                <tbody>
                  {Object.entries(report.issueCounts).sort((a, b) => b[1] - a[1]).map(([code, count]) => (
                    <tr key={code}>
                      <Td label={t('문제')}><span className="block">{t(issueText(code))}</span><span className="font-mono text-[11px] text-muted">{code}</span></Td>
                      <Td label={t('수')} className="text-right tabular-nums">{count}</Td>
                      <Td label={t('예')} className="break-all font-mono text-xs">{report.issues?.filter((issue) => issue.code === code).slice(0, 3).map((issue) => issue.path).join(', ')}</Td>
                    </tr>
                  ))}
                </tbody>
              </TableWrap>
            ) : report.imported ? <EmptyState>{t('가져오기 문제가 없습니다.')}</EmptyState> : null}
            {report.files.flagged.length ? (
              <details className="text-sm"><summary className="cursor-pointer text-muted">{t('읽지 않는 파일')} {report.files.flagged.length}{t('개')}</summary>
                <ul className="mt-2 flex flex-col gap-0.5 font-mono text-xs">{report.files.flagged.map((one) => <li key={one.path}>{one.path} <span className="text-muted">— {FILE_CLASS_LABEL[one.class] ? t(FILE_CLASS_LABEL[one.class]) : one.class}</span></li>)}</ul>
              </details>
            ) : null}
          </>
        ) : null}
      </div>
    </Section>
  );
}

/** GeoServer 전환 — 마법사로 설정 · 데이터를 옮기고, 서버에 복사해 둔 data_dir 은 따로 점검한다. */
export function Migration() {
  const t = useT();
  return (
    <div className="flex flex-col gap-6">
      <PageHeader eyebrow={t('연결')} title={t('GeoServer 전환')} description={t('GeoServer 의 설정과 데이터를 TASTEGEO 로 옮깁니다. 점검하고, 옮기고, 두 서버가 같은지 확인합니다.')} />
      <MigrationWizard />
      <DataDirCheck />
    </div>
  );
}
