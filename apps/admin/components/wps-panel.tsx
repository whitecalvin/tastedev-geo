'use client';

import { useCallback, useEffect, useState } from 'react';
import { Eye, LoaderCircle, Play, RefreshCw, Square } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import type { WpsDescription, WpsExecution, WpsExecutionStatus, WpsProcess } from '@/lib/tastegeo/wps';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { Badge, type BadgeTone } from '@/components/ui/badge';
import { TableWrap, Td, Th } from '@/components/ui/table';
import { buttonClass, iconButtonClass, primaryButtonClass } from '@/lib/ui';
import { k } from '@/lib/i18n/format';
import { useServers } from '@/components/servers/server-store';
import { useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';

// WPS — 고른 서버의 공정(TASTEGEO 의 JTS: 기하 공정)을 골라 입력을 넣고 실행해 본다(app/api/tastegeo/wps).
// 기하는 WKT 나 GeoJSON 으로 넣고, 여러 개 받는 입력은 한 줄에 하나씩 쓴다. 피처 입력(vec:)은 레이어 이름을 쓴다.

async function errorOf(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.slice(0, 300) || `HTTP ${response.status}`; }
}

const fieldClass = 'w-full border border-line bg-surface px-2 py-1 text-sm text-ink';

const STATUS: Record<WpsExecution['status'], { label: string; tone: BadgeTone }> = {
  accepted: { label: k('대기'), tone: 'neutral' },
  running: { label: k('실행 중'), tone: 'accent' },
  succeeded: { label: k('완료'), tone: 'ok' },
  failed: { label: k('실패'), tone: 'danger' },
  dismissed: { label: k('중지됨'), tone: 'warning' },
};

const unfinished = (one: WpsExecution) => one.status === 'accepted' || one.status === 'running';

export function WpsPanel() {
  const t = useT();
  const servers = useServers();
  const [processes, setProcesses] = useState<WpsProcess[] | null>(null);
  // 고른 공정 · 입력값 · 결과 형식 · 마지막 결과는 탭에 남는다. 입력값과 결과는 공정마다(다른 공정을 고르면 빈 값부터).
  const [selected, setSelected] = useTabState('wps.process', '');
  const [description, setDescription] = useState<WpsDescription | null>(null);
  const [inputs, setInputs] = useTabState<{ process: string; values: Record<string, string> }>('wps.values', { process: '', values: {} });
  const values = inputs.process === selected ? inputs.values : {};
  const setValue = (id: string, value: string) => setInputs((current) => ({ process: selected, values: { ...(current.process === selected ? current.values : {}), [id]: value } }));
  const [format, setFormat] = useTabState<'wkt' | 'json'>('wps.format', 'wkt');
  const [output, setOutput] = useTabState<{ process: string; text: string } | null>('wps.result', null);
  const result = output && output.process === selected ? output.text : null;
  const setResult = (text: string | null) => setOutput(text === null ? null : { process: selected, text });
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // 백그라운드 실행(storeExecuteResponse) — 목록은 끝나지 않은 것이 있으면 2초마다 새로 읽는다.
  const [stored, setStored] = useTabState('wps.stored', false);
  const [executions, setExecutions] = useState<WpsExecution[] | null>(null);
  const [viewing, setViewing] = useState<(WpsExecutionStatus & { id: string }) | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const loadExecutions = useCallback(async () => {
    const response = await fetch('/api/tastegeo/wps/executions', { cache: 'no-store' }).catch(() => null);
    if (!response?.ok) { setExecutions([]); return; }
    setExecutions(await response.json() as WpsExecution[]);
  }, []);
  useEffect(() => {
    let alive = true;
    void (async () => { if (alive) await loadExecutions(); })();
    return () => { alive = false; };
  }, [loadExecutions, servers.activeId]);
  const polling = executions?.some(unfinished) ?? false;
  useEffect(() => {
    if (!polling) return;
    const timer = window.setInterval(() => void loadExecutions(), 2000);
    return () => window.clearInterval(timer);
  }, [polling, loadExecutions]);

  const view = async (id: string) => {
    const response = await fetch(`/api/tastegeo/wps/executions/${encodeURIComponent(id)}`, { cache: 'no-store' }).catch(() => null);
    if (!response?.ok) { setError(response ? await errorOf(response) : t('서버에 연결할 수 없습니다.')); return; }
    setViewing({ ...(await response.json() as WpsExecutionStatus), id });
  };
  const stop = async (id: string) => {
    const response = await fetch(`/api/tastegeo/wps/executions/${encodeURIComponent(id)}`, { method: 'DELETE' }).catch(() => null);
    if (!response?.ok) { setError(response ? await errorOf(response) : t('서버에 연결할 수 없습니다.')); return; }
    if (viewing?.id === id) setViewing(null);
    await loadExecutions();
  };

  const load = useCallback(async () => {
    setError(null); setProcesses(null);
    const response = await fetch('/api/tastegeo/wps', { cache: 'no-store' }).catch(() => null);
    if (!response) { setError(t('서버에 연결할 수 없습니다.')); return; }
    if (!response.ok) { setError(await errorOf(response)); setProcesses([]); return; }
    const list = await response.json() as WpsProcess[];
    setProcesses(list);
    setSelected((current) => (list.some((one) => one.id === current) ? current : list[0]?.id ?? ''));
  }, [t, setSelected]);
  useEffect(() => {
    let alive = true;
    void (async () => { if (alive) await load(); })();
    return () => { alive = false; };
  }, [load, servers.activeId]);

  useEffect(() => {
    if (!selected) return;
    let alive = true;
    void (async () => {
      const response = await fetch(`/api/tastegeo/wps?identifier=${encodeURIComponent(selected)}`, { cache: 'no-store' }).catch(() => null);
      if (!alive) return;
      if (!response?.ok) { setDescription(null); if (response) setError(await errorOf(response)); return; }
      // 입력값 · 결과는 공정마다 따로 남으므로 여기서 지우지 않는다(돌아왔을 때 그대로 보이게).
      setDescription(await response.json() as WpsDescription);
    })();
    return () => { alive = false; };
  }, [selected]);

  const run = async () => {
    if (!description) return;
    setBusy(true); setError(null); setResult(null); setNotice(null);
    try {
      const inputs = description.inputs.flatMap((input) => {
        const value = values[input.id] ?? '';
        // 여러 개 받는 기하 입력은 한 줄에 하나씩.
        // 여러 개 받는 입력: 기하는 한 줄에 하나, 글자 값은 쉼표로 나눈다(vec:Query 의 attribute 등).
        const parts = input.max === 1 ? [value] : input.kind === 'geometry' ? value.split('\n').filter((line) => line.trim()) : input.kind === 'literal' ? value.split(',').map((one) => one.trim()).filter(Boolean) : [value];
        return parts.map((part) => ({ input, value: part }));
      });
      const response = await fetch('/api/tastegeo/wps', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ identifier: description.id, inputs, format: description.output === 'features' ? 'json' : format, stored }) });
      if (!response.ok) { setError(await errorOf(response)); return; }
      if (stored) {
        setNotice(t('백그라운드에서 실행을 시작했습니다. 아래 목록에서 진행을 확인합니다.'));
        await loadExecutions();
        return;
      }
      setResult((await response.json() as { result: string }).result);
    } finally { setBusy(false); }
  };

  return (
    <Section
      id="wps"
      title={t('WPS 공정 실행')}
      description={t('서버의 공정(JTS: 버퍼 · 교차 · 합치기 · 면적 등)을 골라 입력을 넣고 실행합니다. 기하는 WKT 나 GeoJSON 으로 넣고, 여러 개를 받는 입력은 한 줄에 하나씩 씁니다. 계산만 하고 서버의 데이터는 바꾸지 않습니다.')}
    >
      <div className="flex flex-col gap-3">
        {error ? <Notice tone="danger" onClose={() => setError(null)}>{error}</Notice> : null}
        {notice ? <Notice tone="ok" onClose={() => setNotice(null)}>{notice}</Notice> : null}
        {processes === null ? <p className="text-sm text-muted">{t('불러오는 중…')}</p> : processes.length === 0 ? (
          <Notice tone="warning">{t('이 서버는 WPS 공정을 내놓지 않습니다(권한이 없거나 WPS 가 꺼져 있음).')}</Notice>
        ) : (
          <>
            <label className="flex flex-col gap-1 text-sm">
              <span className="text-muted">{t('공정')}</span>
              <select className={fieldClass} value={selected} onChange={(event) => setSelected(event.target.value)}>
                {processes.map((process) => <option key={process.id} value={process.id}>{process.id} — {process.title}</option>)}
              </select>
            </label>
            {description ? (
              <>
                {description.abstract ? <p className="text-xs text-muted">{description.abstract}</p> : null}
                {description.inputs.map((input) => (
                  <label key={input.id} className="flex flex-col gap-1 text-sm">
                    <span className="text-muted">
                      {input.id}{input.min === 0 ? ` ${t('(선택)')}` : ''} — {input.title}
                      {input.kind === 'literal' && input.dataType ? ` · ${input.dataType}` : ''}
                    </span>
                    {input.kind === 'features' ? (
                      <>
                        <input className={`${fieldClass} font-mono`} placeholder="topp:states" spellCheck={false}
                          value={values[input.id] ?? ''} onChange={(event) => setValue(input.id, event.target.value)} />
                        <span className="text-xs text-muted">{t('레이어 이름(작업공간:레이어) — 서버가 내 권한으로 그 레이어의 피처를 읽어 씁니다.')}</span>
                      </>
                    ) : input.kind === 'geometry' ? (
                      <textarea className={`${fieldClass} font-mono`} rows={input.max === 1 ? 3 : 5} spellCheck={false}
                        placeholder={input.max === 1 ? 'POLYGON((0 0, 2 0, 2 2, 0 2, 0 0))' : 'POLYGON((0 0, 2 0, 2 2, 0 2, 0 0))\nPOLYGON((1 1, 3 1, 3 3, 1 3, 1 1))'}
                        value={values[input.id] ?? ''} onChange={(event) => setValue(input.id, event.target.value)} />
                    ) : (
                      <input className={fieldClass} value={values[input.id] ?? ''} onChange={(event) => setValue(input.id, event.target.value)} />
                    )}
                  </label>
                ))}
                <div className="flex flex-wrap items-center gap-3">
                  {description.output === 'geometry' ? (
                    <label className="flex items-center gap-2 text-sm">
                      <span className="text-muted">{t('결과 형식')}</span>
                      <select className={fieldClass} value={format} onChange={(event) => setFormat(event.target.value === 'json' ? 'json' : 'wkt')}>
                        <option value="wkt">WKT</option>
                        <option value="json">GeoJSON</option>
                      </select>
                    </label>
                  ) : null}
                  <label className="flex items-center gap-2 text-sm">
                    <input type="checkbox" checked={stored} onChange={(event) => setStored(event.target.checked)} />
                    <span>{t('백그라운드에서 실행')}</span>
                  </label>
                  <button type="button" onClick={() => void run()} disabled={busy} className={primaryButtonClass}>
                    {busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <Play size={14} aria-hidden="true" />}
                    {t('실행')}
                  </button>
                </div>
                {result !== null ? (
                  <div className="flex flex-col gap-1 text-sm">
                    <span className="text-muted">{t('결과')}</span>
                    <pre className="max-h-80 overflow-auto whitespace-pre-wrap break-all border border-line bg-surface p-2 font-mono text-xs">{result}</pre>
                  </div>
                ) : null}
              </>
            ) : null}
          </>
        )}
        <div className="flex flex-col gap-2 border-t border-line pt-3">
          <div className="flex items-center justify-between gap-2">
            <h3 className="text-sm font-semibold">{t('백그라운드 실행')}</h3>
            <button type="button" onClick={() => void loadExecutions()} className={iconButtonClass} aria-label={t('새로 고침')} title={t('새로 고침')}><RefreshCw size={16} aria-hidden="true" /></button>
          </div>
          {executions === null ? <p className="text-sm text-muted">{t('불러오는 중…')}</p> : executions.length === 0 ? (
            <p className="text-sm text-muted">{t('백그라운드 실행이 없습니다. 끝난 실행은 1시간 동안 남습니다.')}</p>
          ) : (
            <TableWrap label={t('백그라운드 실행')}>
              <thead><tr><Th>{t('공정')}</Th><Th>{t('상태')}</Th><Th>{t('진행')}</Th><Th>{t('시작')}</Th><Th>{t('실행한 사용자')}</Th><Th className="w-24" /></tr></thead>
              <tbody>
                {executions.map((one) => (
                  <tr key={one.id}>
                    <Td label={t('공정')} className="font-mono text-xs">{one.process}</Td>
                    <Td label={t('상태')}><span title={one.message ?? undefined}><Badge tone={STATUS[one.status].tone}>{t(STATUS[one.status].label)}</Badge></span></Td>
                    <Td label={t('진행')}>
                      <div className="flex items-center gap-2">
                        <div className="h-1.5 w-24 overflow-hidden rounded bg-head" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={one.percent} aria-label={t('진행')}>
                          <div className="h-full bg-primary" style={{ width: `${one.percent}%` }} />
                        </div>
                        <span className="text-xs text-muted">{one.percent}%</span>
                      </div>
                    </Td>
                    <Td label={t('시작')} className="whitespace-nowrap text-xs">{one.created ? new Date(one.created).toLocaleString() : ''}</Td>
                    <Td label={t('실행한 사용자')} className="text-xs">{one.owner ?? ''}</Td>
                    <Td className="text-right">
                      <div className="inline-flex gap-1">
                        {one.status === 'succeeded' || one.status === 'failed' ? (
                          <button type="button" onClick={() => void view(one.id)} className={iconButtonClass} aria-label={t('결과 보기')} title={t('결과 보기')}><Eye size={16} aria-hidden="true" /></button>
                        ) : null}
                        <button type="button" onClick={() => void stop(one.id)} className={iconButtonClass} aria-label={unfinished(one) ? t('중지') : t('목록에서 지우기')} title={unfinished(one) ? t('중지') : t('목록에서 지우기')}><Square size={16} aria-hidden="true" /></button>
                      </div>
                    </Td>
                  </tr>
                ))}
              </tbody>
            </TableWrap>
          )}
          {viewing ? (
            <div className="flex flex-col gap-1 text-sm">
              <div className="flex items-center justify-between gap-2">
                <span className="text-muted">{t('실행 결과')} · <span className="font-mono text-xs">{viewing.id}</span></span>
                <button type="button" onClick={() => setViewing(null)} className={buttonClass}>{t('닫기')}</button>
              </div>
              {viewing.status === 'failed' ? <Notice tone="danger">{viewing.message ?? t('실패')}</Notice> : (
                <pre className="max-h-80 overflow-auto whitespace-pre-wrap break-all border border-line bg-surface p-2 font-mono text-xs">{viewing.result ?? ''}</pre>
              )}
            </div>
          ) : null}
        </div>
      </div>
    </Section>
  );
}
