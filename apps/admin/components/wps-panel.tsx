'use client';

import { useCallback, useEffect, useState } from 'react';
import { LoaderCircle, Play } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import type { WpsDescription, WpsProcess } from '@/lib/tastegeo/wps';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { primaryButtonClass } from '@/lib/ui';
import { useServers } from '@/components/servers/server-store';
import { useT } from '@/lib/i18n/client';

// WPS — 고른 서버의 공정(TASTEGEO 의 JTS: 기하 공정)을 골라 입력을 넣고 실행해 본다(app/api/tastegeo/wps).
// 기하는 WKT 나 GeoJSON 으로 넣고, 여러 개 받는 입력은 한 줄에 하나씩 쓴다. 피처 입력(vec:)은 레이어 이름을 쓴다.

async function errorOf(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.slice(0, 300) || `HTTP ${response.status}`; }
}

const fieldClass = 'w-full border border-line bg-surface px-2 py-1 text-sm text-ink';

export function WpsPanel() {
  const t = useT();
  const servers = useServers();
  const [processes, setProcesses] = useState<WpsProcess[] | null>(null);
  const [selected, setSelected] = useState('');
  const [description, setDescription] = useState<WpsDescription | null>(null);
  const [values, setValues] = useState<Record<string, string>>({});
  const [format, setFormat] = useState<'wkt' | 'json'>('wkt');
  const [result, setResult] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    setError(null); setProcesses(null);
    const response = await fetch('/api/tastegeo/wps', { cache: 'no-store' }).catch(() => null);
    if (!response) { setError(t('서버에 연결할 수 없습니다.')); return; }
    if (!response.ok) { setError(await errorOf(response)); setProcesses([]); return; }
    const list = await response.json() as WpsProcess[];
    setProcesses(list);
    setSelected((current) => (list.some((one) => one.id === current) ? current : list[0]?.id ?? ''));
  }, [t]);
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
      setDescription(await response.json() as WpsDescription);
      setValues({}); setResult(null);
    })();
    return () => { alive = false; };
  }, [selected]);

  const run = async () => {
    if (!description) return;
    setBusy(true); setError(null); setResult(null);
    try {
      const inputs = description.inputs.flatMap((input) => {
        const value = values[input.id] ?? '';
        // 여러 개 받는 기하 입력은 한 줄에 하나씩.
        // 여러 개 받는 입력: 기하는 한 줄에 하나, 글자 값은 쉼표로 나눈다(vec:Query 의 attribute 등).
        const parts = input.max === 1 ? [value] : input.kind === 'geometry' ? value.split('\n').filter((line) => line.trim()) : input.kind === 'literal' ? value.split(',').map((one) => one.trim()).filter(Boolean) : [value];
        return parts.map((part) => ({ input, value: part }));
      });
      const response = await fetch('/api/tastegeo/wps', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ identifier: description.id, inputs, format: description.output === 'features' ? 'json' : format }) });
      if (!response.ok) { setError(await errorOf(response)); return; }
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
                          value={values[input.id] ?? ''} onChange={(event) => setValues((current) => ({ ...current, [input.id]: event.target.value }))} />
                        <span className="text-xs text-muted">{t('레이어 이름(작업공간:레이어) — 서버가 내 권한으로 그 레이어의 피처를 읽어 씁니다.')}</span>
                      </>
                    ) : input.kind === 'geometry' ? (
                      <textarea className={`${fieldClass} font-mono`} rows={input.max === 1 ? 3 : 5} spellCheck={false}
                        placeholder={input.max === 1 ? 'POLYGON((0 0, 2 0, 2 2, 0 2, 0 0))' : 'POLYGON((0 0, 2 0, 2 2, 0 2, 0 0))\nPOLYGON((1 1, 3 1, 3 3, 1 3, 1 1))'}
                        value={values[input.id] ?? ''} onChange={(event) => setValues((current) => ({ ...current, [input.id]: event.target.value }))} />
                    ) : (
                      <input className={fieldClass} value={values[input.id] ?? ''} onChange={(event) => setValues((current) => ({ ...current, [input.id]: event.target.value }))} />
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
      </div>
    </Section>
  );
}
