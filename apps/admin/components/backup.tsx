'use client';

import { useState } from 'react';
import { ArchiveRestore, DatabaseBackup, FileUp, LoaderCircle, ShieldCheck } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import {
  backupFileName, connectionsToRestore, makeBundle, parseBundle, summarizeState, SUMMARY_LABELS,
  type BackupBundle, type StateSummary,
} from '@/lib/tastegeo/backup';
import { PageHeader } from '@/components/ui/page-header';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { buttonClass, dangerSolidButtonClass, dialogClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { activeServer, refreshServers, useServers } from '@/components/servers/server-store';
import { currentTag, useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';

type Tone = { tone: 'ok' | 'danger' | 'warning'; text: string };

async function errorOf(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.trim().slice(0, 300) || `HTTP ${response.status}`; }
}

async function restoreControlFlow(text: string): Promise<Response> {
  const current = await fetch('/api/tastegeo/control-flow', { cache: 'no-store' });
  if (!current.ok) return current;
  const previous = (await current.clone().json() as { text: string }).text;
  if (previous === text) return current;
  return fetch('/api/tastegeo/control-flow', { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ text, previous }) });
}

function Summary({ summary }: { summary: StateSummary }) {
  const t = useT();
  return (
    <dl className="grid grid-cols-3 gap-2 text-sm sm:grid-cols-6">
      {SUMMARY_LABELS.map(([key, label]) => (
        <div key={key} className="rounded-md border border-line px-3 py-2"><dt className="text-xs text-muted">{t(label)}</dt><dd className="mt-0.5 font-semibold tabular-nums">{summary[key].toLocaleString(currentTag())}</dd></div>
      ))}
    </dl>
  );
}

/**
 * 백업 · 복원 — 고른 연결의 카탈로그(TASTEGEO: /admin/state)와 관리 콘솔의 연결 목록을 한 JSON 파일로 받고, 그 파일로 되살린다.
 * 복원은 먼저 서버에서 검사(dryRun: 문서 검사 + 런타임 다시 짓기)하고, 「RESTORE」를 입력해야 바꾼다. 연결은 같은 이름이 없는 것만 더한다.
 * 비밀 값은 파일에 없다 — 연결의 비밀번호 · 토큰은 복원 뒤 연결 관리에서 다시 넣는다.
 */
export function Backup() {
  const t = useT();
  const servers = useServers();
  const server = activeServer(servers);
  const tastegeo = server?.kind === 'tastegeo';
  const [withState, setWithState] = useTabState('backup.withState', true);
  const [withConnections, setWithConnections] = useTabState('backup.withConnections', true);
  const [busy, setBusy] = useState<'download' | 'check' | 'restore' | null>(null);
  const [notice, setNotice] = useState<Tone | null>(null);
  const [loaded, setLoaded] = useState<{ name: string; bundle: BackupBundle } | null>(null);
  const [checked, setChecked] = useState<StateSummary | null>(null);
  const [restoreState, setRestoreState] = useState(true);
  const [restoreConnections, setRestoreConnections] = useState(true);
  const [confirming, setConfirming] = useState(false);
  const [confirm, setConfirm] = useState('');

  const download = async () => {
    setBusy('download'); setNotice(null);
    try {
      let state: Record<string, unknown> | null = null;
      let controlFlow: string | null = null;
      if (withState && tastegeo) {
        const response = await fetch('/api/tastegeo/state', { cache: 'no-store' });
        if (!response.ok) { setNotice({ tone: 'danger', text: t('카탈로그를 받지 못했습니다 — {0}', await errorOf(response)) }); return; }
        state = await response.json() as Record<string, unknown>;
        const limits = await fetch('/api/tastegeo/control-flow', { cache: 'no-store' });
        if (limits.ok) controlFlow = (await limits.json() as { text: string }).text;
        // 404 는 요청 제한이 없는 이전 서버다.
        else if (limits.status !== 404) { setNotice({ tone: 'danger', text: t('요청 제한을 받지 못했습니다 — {0}', await errorOf(limits)) }); return; }
      }
      const bundle = makeBundle({
        state,
        controlFlow,
        source: state && server ? { name: server.name, kind: server.kind, baseUrl: server.baseUrl } : null,
        connections: withConnections ? servers.servers : null,
      });
      const url = URL.createObjectURL(new Blob([JSON.stringify(bundle, null, 2)], { type: 'application/json' }));
      const link = document.createElement('a');
      link.href = url; link.download = backupFileName(bundle); link.click();
      window.setTimeout(() => URL.revokeObjectURL(url), 1000);
      const summary = summarizeState(state);
      setNotice({ tone: 'ok', text: t('백업을 내려받았습니다{0}{1}.', summary ? t(' — 레이어 {0}개 · 스타일 {1}개', summary.layers, summary.styles) : '', bundle.connections.length ? t(' · 연결 {0}개(비밀 값 없이)', bundle.connections.length) : '') });
    } finally { setBusy(null); }
  };

  const open = async (file: File | undefined) => {
    setNotice(null); setChecked(null); setLoaded(null);
    if (!file) return;
    if (file.size > 16 * 1024 * 1024) { setNotice({ tone: 'danger', text: t('16MB 를 넘는 파일은 올릴 수 없습니다.') }); return; }
    const parsed = parseBundle(await file.text());
    if ('error' in parsed) { setNotice({ tone: 'danger', text: parsed.error }); return; }
    setLoaded({ name: file.name, bundle: parsed.bundle });
    setRestoreState(Boolean(parsed.bundle.state)); setRestoreConnections(parsed.bundle.connections.length > 0);
  };

  const check = async () => {
    if (!loaded?.bundle.state) return;
    setBusy('check'); setNotice(null); setChecked(null);
    try {
      const response = await fetch('/api/tastegeo/state?dryRun=true', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(loaded.bundle.state) });
      if (!response.ok) { setNotice({ tone: 'danger', text: t('검사에서 걸렸습니다 — {0}', await errorOf(response)) }); return; }
      const body = await response.json() as { summary?: StateSummary };
      setChecked(body.summary ?? summarizeState(loaded.bundle.state));
      setNotice({ tone: 'ok', text: t('이 서버에서 그대로 켤 수 있는 카탈로그입니다. 복원하면 지금 카탈로그를 통째로 바꿉니다.') });
    } finally { setBusy(null); }
  };

  const restore = async () => {
    if (!loaded) return;
    setConfirming(false); setConfirm(''); setBusy('restore'); setNotice(null);
    const done: string[] = [];
    try {
      if (restoreState && loaded.bundle.state) {
        const response = await fetch('/api/tastegeo/state', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(loaded.bundle.state) });
        if (!response.ok) { setNotice({ tone: 'danger', text: t('카탈로그를 복원하지 못했습니다 — {0}', await errorOf(response)) }); return; }
        const summary = summarizeState(loaded.bundle.state);
        done.push(t('카탈로그(레이어 {0}개)', summary?.layers ?? 0));
        if (loaded.bundle.controlFlow !== null) {
          const limits = await restoreControlFlow(loaded.bundle.controlFlow);
          if (!limits.ok) { setNotice({ tone: 'danger', text: t('카탈로그는 복원했지만 요청 제한은 복원하지 못했습니다 — {0}', await errorOf(limits)) }); return; }
          done.push(t('요청 제한'));
        }
      }
      if (restoreConnections && loaded.bundle.connections.length) {
        const { add, skip } = connectionsToRestore(loaded.bundle.connections, servers.servers);
        let added = 0; const failed: string[] = [];
        for (const one of add) {
          const response = await fetch('/api/servers', {
            method: 'POST', headers: { 'content-type': 'application/json' },
            body: JSON.stringify({ name: one.name, kind: one.kind, baseUrl: one.baseUrl, authMode: one.authMode, username: one.username, secret: '', timeoutMs: one.timeoutMs }),
          });
          if (response.ok) added += 1; else failed.push(`${one.name}(${await errorOf(response)})`);
        }
        await refreshServers();
        done.push(t('연결 {0}개 더함{1}{2}', added, skip.length ? t(', 같은 이름 {0}개 건너뜀', skip.length) : '', failed.length ? t(', 실패: {0}', failed.join(', ')) : ''));
        if (add.some((one) => one.hadSecret)) done.push(t('비밀번호 · 토큰은 연결 관리에서 다시 넣으세요'));
      }
      setNotice({ tone: 'ok', text: t('복원했습니다 — {0}.', done.join(' · ') || t('바꾼 것 없음')) });
    } finally { setBusy(null); }
  };

  const bundle = loaded?.bundle;
  const summary = summarizeState(bundle?.state ?? null);

  return (
    <div className="flex flex-col gap-6">
      <PageHeader eyebrow={t('시스템')} title={t('백업 · 복원')} description={t('{0}의 카탈로그와 이 관리 콘솔의 연결 목록을 한 파일로 받고, 그 파일로 되살립니다. 비밀 값은 담지 않습니다.', server?.name ?? t('연결'))} />
      {notice ? <Notice tone={notice.tone} onClose={() => setNotice(null)}>{t(notice.text)}</Notice> : null}

      <div className="grid gap-8 xl:grid-cols-2">
        <Section title={t('백업 받기')}>
          <div className="flex flex-col gap-3 text-sm">
            <label className="inline-flex items-start gap-2">
              <input type="checkbox" checked={withState && tastegeo} disabled={!tastegeo} onChange={(event) => setWithState(event.target.checked)} className="mt-1" />
              <span>{t('서버 카탈로그 · 서비스 설정')}<span className="block text-xs text-muted">{tastegeo ? t('워크스페이스 · 저장소 · 레이어 · 스타일 · 그룹과 WMS · WFS · WMTS · WCS 설정, 요청 제한. 저장소 비밀은 환경 변수 이름만 담깁니다.') : t('GeoServer 는 REST 로 카탈로그 전체를 내주지 않습니다(GeoServer 의 백업 · 복원 확장이나 data_dir 복사를 쓰세요).')}</span></span>
            </label>
            <label className="inline-flex items-start gap-2">
              <input type="checkbox" checked={withConnections} onChange={(event) => setWithConnections(event.target.checked)} className="mt-1" />
              <span>{t('관리 콘솔의 연결 목록')}<span className="block text-xs text-muted">{t('기본 연결을 뺀')} {servers.servers.filter((one) => !one.builtin).length}{t('개. 비밀번호 · 토큰은 빼고 담습니다.')}</span></span>
            </label>
            <div><button type="button" onClick={() => void download()} disabled={busy !== null || (!(withState && tastegeo) && !withConnections)} className={primaryButtonClass}>
              {busy === 'download' ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <DatabaseBackup size={14} aria-hidden="true" />}{t('백업 내려받기')}</button></div>
          </div>
        </Section>

        <Section title={t('복원하기')}>
          <div className="flex flex-col gap-3 text-sm">
            <label className={`${buttonClass} w-fit cursor-pointer`}>
              <FileUp size={14} aria-hidden="true" />{t('백업 파일 고르기')}<input type="file" accept="application/json,.json" className="sr-only" onChange={(event) => { void open(event.target.files?.[0]); event.target.value = ''; }} />
            </label>
            {bundle ? (
              <div className="flex flex-col gap-3">
                <p className="text-xs text-muted">
                  <span className="font-mono">{loaded.name}</span>
                  {bundle.createdAt ? ` · ${new Date(bundle.createdAt).toLocaleString(currentTag())}` : t(' · 서버에서 받은 상태 문서')}
                  {bundle.source ? t(' · 원래 서버 {0}', bundle.source.name) : ''}
                </p>
                {summary ? <Summary summary={summary} /> : null}
                <label className="inline-flex items-start gap-2">
                  <input type="checkbox" checked={restoreState && Boolean(bundle.state) && tastegeo} disabled={!bundle.state || !tastegeo} onChange={(event) => { setRestoreState(event.target.checked); setChecked(null); }} className="mt-1" />
                  <span>{t('카탈로그를')} {server?.name ?? t('이 연결')} {t('에 복원')}<span className="block text-xs text-muted">{!bundle.state ? t('이 파일에는 카탈로그가 없습니다.') : !tastegeo ? t('TASTEGEO 연결에서만 복원할 수 있습니다.') : t('지금 카탈로그를 이 파일의 것으로 통째로 바꿉니다. 먼저 검사하세요.')}</span></span>
                </label>
                <label className="inline-flex items-start gap-2">
                  <input type="checkbox" checked={restoreConnections && bundle.connections.length > 0} disabled={!bundle.connections.length || !servers.editable} onChange={(event) => setRestoreConnections(event.target.checked)} className="mt-1" />
                  <span>{t('연결')} {bundle.connections.length}{t('개 더하기')}<span className="block text-xs text-muted">{t('같은 이름이 이미 있으면 건너뜁니다')}{bundle.connections.length ? t(' — 새로 더할 것 {0}개', connectionsToRestore(bundle.connections, servers.servers).add.length) : ''}.</span></span>
                </label>
                {checked ? <p className="inline-flex items-center gap-1.5 text-xs text-ok"><ShieldCheck size={13} aria-hidden="true" />{t('서버 검사 통과 — 레이어')} {checked.layers}{t('개 · 저장소')} {checked.stores}{t('개')}</p> : null}
                <div className="flex flex-wrap gap-2">
                  {restoreState && bundle.state && tastegeo ? (
                    <button type="button" onClick={() => void check()} disabled={busy !== null} className={buttonClass}>
                      {busy === 'check' ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <ShieldCheck size={14} aria-hidden="true" />}{t('서버에서 검사')}</button>
                  ) : null}
                  <button
                    type="button"
                    onClick={() => setConfirming(true)}
                    disabled={busy !== null || (!(restoreState && bundle.state && tastegeo) && !(restoreConnections && bundle.connections.length)) || Boolean(restoreState && bundle.state && tastegeo && !checked)}
                    title={restoreState && bundle.state && tastegeo && !checked ? t('먼저 「서버에서 검사」를 누르세요') : undefined}
                    className={dangerSolidButtonClass}
                  >
                    {busy === 'restore' ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <ArchiveRestore size={14} aria-hidden="true" />}{t('복원')}</button>
                </div>
              </div>
            ) : <p className="text-xs text-muted">{t('이 화면에서 받은 백업이나 서버의 tastegeo-state.json 을 올립니다. 파일은 검사 · 복원할 때만 서버로 보냅니다.')}</p>}
          </div>
        </Section>
      </div>

      {confirming && bundle ? (
        <div className="fixed inset-0 z-[60] grid place-items-center bg-black/55 p-4">
          <section role="alertdialog" aria-modal="true" aria-label={t('복원 확인')} className={`${dialogClass} border-danger`}>
            <div className="flex flex-col gap-4 p-5">
              <h2 className="text-lg font-bold">{t('복원할까요?')}</h2>
              <p className="text-sm leading-relaxed text-muted">
                {restoreState && bundle.state && tastegeo ? t('{0} 의 카탈로그를 이 백업으로 통째로 바꿉니다. 지금 있는 워크스페이스 · 레이어 가운데 백업에 없는 것은 사라집니다. ', server?.name) : ''}
                {restoreConnections && bundle.connections.length ? t('연결 목록에 없는 연결을 더합니다.') : ''}
              </p>
              <label className={labelClass}><span>{t('확인을 위해')} <code className="rounded-sm bg-head px-1 font-mono">RESTORE</code> {t('를 입력하세요')}</span><input value={confirm} onChange={(event) => setConfirm(event.target.value)} autoComplete="off" className={`${inputClass} font-mono`} autoFocus /></label>
              <div className="flex flex-wrap justify-end gap-2">
                <button type="button" onClick={() => { setConfirming(false); setConfirm(''); }} className={buttonClass}>{t('취소')}</button>
                <button type="button" disabled={confirm !== 'RESTORE'} onClick={() => void restore()} className={dangerSolidButtonClass}>{t('복원')}</button>
              </div>
            </div>
          </section>
        </div>
      ) : null}
    </div>
  );
}
