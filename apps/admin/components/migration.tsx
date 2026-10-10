'use client';

import { useEffect, useState } from 'react';
import Link from 'next/link';
import { ClipboardCheck, FolderSearch, LoaderCircle } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import {
  FILE_CLASS_LABEL, issueText, KIND_LABEL, VERDICT_LABEL, verdictCounts,
  type RestMigrationReport, type Verdict,
} from '@/lib/tastegeo/migration';
import { SUMMARY_LABELS, type StateSummary } from '@/lib/tastegeo/backup';
import { PageHeader } from '@/components/ui/page-header';
import { EmptyState, Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { Badge, type BadgeTone } from '@/components/ui/badge';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { activeServer, useServers } from '@/components/servers/server-store';
import { currentTag, useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';

const TONE: Record<Verdict, BadgeTone> = { supported: 'ok', partial: 'warning', unsupported: 'danger' };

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

/** GeoServer 연결을 REST 로 읽어 가른다. */
function RestCheck() {
  const t = useT();
  const servers = useServers();
  const geoservers = servers.servers.filter((one) => one.kind === 'geoserver');
  const [picked, setServer] = useTabState('migration.restServer', geoservers[0]?.id ?? '');
  // 남아 있던 연결이 그사이 지워졌으면 첫 GeoServer 로.
  const server = geoservers.some((one) => one.id === picked) ? picked : (geoservers[0]?.id ?? '');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [report, setReport] = useTabState<RestMigrationReport | null>('migration.restReport', null);
  const [filter, setFilter] = useTabState<Verdict | 'all' | 'problems'>('migration.restFilter', 'problems');

  const run = async () => {
    setBusy(true); setError(null); setReport(null);
    try {
      const response = await fetch(`/api/migration/rest?server=${encodeURIComponent(server)}`, { cache: 'no-store' });
      if (!response.ok) { setError(await errorOf(response)); return; }
      setReport(await response.json() as RestMigrationReport);
    } catch { setError(t('관리 콘솔에 닿지 못했습니다.')); }
    finally { setBusy(false); }
  };

  const counts = report ? verdictCounts(report.items) : null;
  const shown = report?.items.filter((item) => (filter === 'all' ? true : filter === 'problems' ? item.verdict !== 'supported' : item.verdict === filter)) ?? [];

  return (
    <Section title={t('GeoServer 연결 점검')} aside={t('REST 로 읽기만')}>
      <div className="flex flex-col gap-4">
        <p className="text-sm leading-relaxed text-muted">{t('GeoServer 의 저장소 · 레이어 그룹 · 스타일 종류를 읽어, TASTEGEO 가 data_dir 에서 가져오는 규칙대로 「그대로 · 손봐야 · 안 옮겨짐」으로 가릅니다. 저장소가 많으면 몇십 초 걸립니다.')}</p>
        {geoservers.length === 0 ? <EmptyState>{t('GeoServer 연결이 없습니다. 연결 관리에서 더하세요.')}</EmptyState> : (
          <div className="flex flex-wrap items-end gap-2">
            <label className={labelClass}>GeoServer
              <select value={server} onChange={(event) => setServer(event.target.value)} className={inputClass}>
                {geoservers.map((one) => <option key={one.id} value={one.id}>{one.name}</option>)}
              </select>
            </label>
            <button type="button" onClick={() => void run()} disabled={busy || !server} className={primaryButtonClass}>
              {busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <ClipboardCheck size={14} aria-hidden="true" />}{busy ? t('읽는 중…') : t('점검')}
            </button>
          </div>
        )}
        {error ? <Notice tone="danger" onClose={() => setError(null)}>{t(error)}</Notice> : null}
        {report && counts ? (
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
            {/* 옮기는 길 — 설정은 REST 로(트리 복사 · 붙여넣기, 서버 비교의 골라 옮기기), 데이터 파일은 data_dir 로. */}
            <Notice tone="accent" title={t('옮기는 방법')}>
              <ul className="m-0 list-disc space-y-1 pl-5 text-[13px] leading-relaxed">
                <li>{t('설정은 연결 트리에서 워크스페이스 · 서버의 「설정 복사」 → TASTEGEO 연결의 「설정 붙여넣기」로, 또는 서버 비교의 「설정 차이 · 골라 옮기기」로 옮깁니다. 적용 전에 미리 보기를 보입니다.')}</li>
                <li>{t('PostGIS 저장소는 TASTEGEO 서버 환경 변수에 접속 문자열(postgresql://…)을 넣고, 가져오기 창의 「비밀 참조」 칸에 그 변수 이름(예: TASTEGEO_PG_MAIN)을 적습니다. 비밀번호는 옮기지 않습니다.')}</li>
                <li>{t('Shapefile · GeoPackage · GeoTIFF 파일은 TASTEGEO 의 data_dir 안으로 복사하고 file:상대 경로로 적습니다.')}</li>
              </ul>
              <Link href="/admin/servers/compare#catalog-diff" className="mt-2 inline-block text-[13px] font-semibold text-accent">{t('설정 차이 · 골라 옮기기 열기')}</Link>
            </Notice>
            {report.unchecked ? <p className="text-xs text-muted">{t('항목이 많아')} {report.unchecked}{t('개는 자세히 보지 않았습니다.')}</p> : null}
            {report.errors.length ? <Notice tone="warning" title={t('읽지 못한 것')}>{report.errors.slice(0, 8).join(' · ')}{report.errors.length > 8 ? t(' 외 {0}개', report.errors.length - 8) : ''}</Notice> : null}
            {shown.length === 0 ? <EmptyState>{filter === 'problems' ? t('손볼 것이 없습니다 — 모두 그대로 옮겨집니다.') : t('해당 항목이 없습니다.')}</EmptyState> : (
              <TableWrap label={t('점검 결과')}>
                <thead><tr><Th>{t('판정')}</Th><Th>{t('종류')}</Th><Th>{t('이름')}</Th><Th>{t('형식')}</Th><Th>{t('할 일')}</Th></tr></thead>
                <tbody>
                  {shown.map((item) => (
                    <tr key={`${item.kind}:${item.name}`}>
                      <Td label={t('판정')}><Badge tone={TONE[item.verdict]}>{VERDICT_LABEL[item.verdict]}</Badge></Td>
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
        ) : null}
      </div>
    </Section>
  );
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

/** 마이그레이션 점검 — GeoServer 에서 TASTEGEO 로 옮기기 전, 무엇이 그대로 오고 무엇을 손봐야 하는지. */
export function Migration() {
  const t = useT();
  return (
    <div className="flex flex-col gap-6">
      <PageHeader eyebrow={t('연결')} title={t('마이그레이션 점검')} description={t('GeoServer 의 카탈로그를 TASTEGEO 로 옮길 때 그대로 오는 것 · 손봐야 할 것 · 안 옮겨지는 것을 미리 봅니다.')} />
      <RestCheck />
      <DataDirCheck />
    </div>
  );
}
