'use client';

import { Fragment, useCallback, useEffect, useState } from 'react';
import { ChevronDown, ChevronRight, Eraser, LoaderCircle, Play, RefreshCw, Square, Trash2 } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import {
  formatBytes, massTruncateBody, parseCachedLayers, parseDiskQuota, parseLayerConfig, parseSeedTasks, seedProblem, seedRequestBody,
  type CachedLayerConfig, type DiskQuota, type SeedInput, type SeedTask, type SeedType,
} from '@/lib/tastegeo/tile-cache';
import { PageHeader } from '@/components/ui/page-header';
import { EmptyState, Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { buttonClass, dangerButtonClass, dangerSolidButtonClass, dialogClass, iconButtonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { activeServer, useServers } from '@/components/servers/server-store';

/**
 * 타일 캐시 — GeoWebCache REST 로 캐시하는 레이어를 보고, 타일을 미리 만들고(seed) · 다시 만들고(reseed) · 비운다(truncate).
 * GeoServer 와 TASTEGEO 모두 같은 꼴(GeoWebCache REST)로 다룬다. TASTEGEO 는 EPSG:900913 격자만 있고, 비우기 · 다시 만들기가
 * 줌과 상관없이 레이어 캐시를 통째로 지우며, 한 작업은 100만 타일까지다(대화상자에서 알린다).
 * 옛 TASTEGEO 처럼 API 가 없으면 그렇다고 알린다.
 * 돌고 있는 작업은 3초마다 다시 묻고, 모두 · 레이어별로 멈출 수 있다. 대리 API: /api/tastegeo/gwc/<경로>(lib/tastegeo/tile-cache.ts).
 */

const PAGE = 50;
const TYPE_LABELS: Record<SeedType, string> = { seed: '만들기(없는 타일만)', reseed: '다시 만들기(모두 새로)', truncate: '비우기(줌 범위)' };

async function gwc(path: string, init?: RequestInit): Promise<Response> {
  return fetch(`/api/tastegeo/gwc/${path}`, { cache: 'no-store', ...init });
}

async function errorOf(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim().slice(0, 200) || `HTTP ${response.status}`; }
}

export function TileCache() {
  const servers = useServers();
  const server = activeServer(servers);
  const [layers, setLayers] = useState<string[] | null>(null);
  const [unsupported, setUnsupported] = useState<string | null>(null);
  const [quota, setQuota] = useState<DiskQuota | null>(null);
  const [tasks, setTasks] = useState<SeedTask[]>([]);
  const [filter, setFilter] = useState('');
  const [page, setPage] = useState(1);
  const [open, setOpen] = useState<string | null>(null);
  const [configs, setConfigs] = useState<Record<string, CachedLayerConfig | 'loading' | string>>({});
  const [dialog, setDialog] = useState<{ layer: string; mode: SeedType | 'mass' } | null>(null);
  const [notice, setNotice] = useState<{ tone: 'ok' | 'danger'; text: string } | null>(null);

  const load = useCallback(async () => {
    setLayers(null); setUnsupported(null);
    const response = await gwc('layers.json');
    if (response.status === 404) { setUnsupported('이 서버에는 타일 캐시 관리 API(GeoWebCache REST)가 없습니다.'); setLayers([]); return; }
    if (!response.ok) { setUnsupported(await errorOf(response)); setLayers([]); return; }
    setLayers(parseCachedLayers(await response.json()));
    const quotaResponse = await gwc('diskquota.json');
    setQuota(quotaResponse.ok ? parseDiskQuota(await quotaResponse.json().catch(() => null)) : null);
  }, []);
  useEffect(() => { queueMicrotask(() => void load()); }, [load]);

  // 돌고 있는 작업 — 화면이 보일 때 3초마다.
  const loadTasks = useCallback(async () => {
    const response = await gwc('seed.json').catch(() => null);
    if (response?.ok) setTasks(parseSeedTasks(await response.json().catch(() => null)));
  }, []);
  useEffect(() => {
    if (unsupported) return;
    queueMicrotask(() => void loadTasks());
    const timer = window.setInterval(() => { if (document.visibilityState === 'visible') void loadTasks(); }, 3000);
    return () => window.clearInterval(timer);
  }, [loadTasks, unsupported]);

  const openConfig = async (layer: string) => {
    setOpen((current) => (current === layer ? null : layer));
    if (configs[layer] && typeof configs[layer] !== 'string') return;
    setConfigs((current) => ({ ...current, [layer]: 'loading' }));
    const response = await gwc(`layers/${encodeURIComponent(layer)}.json`);
    const parsed = response.ok ? parseLayerConfig(await response.json().catch(() => null)) : null;
    setConfigs((current) => ({ ...current, [layer]: parsed ?? (response.ok ? '설정을 읽지 못했습니다.' : `HTTP ${response.status}`) }));
  };

  const stopAll = async (layer?: string) => {
    const response = await gwc(layer ? `seed/${encodeURIComponent(layer)}` : 'seed', { method: 'POST', headers: { 'content-type': 'application/x-www-form-urlencoded' }, body: 'kill_all=all' });
    setNotice(response.ok ? { tone: 'ok', text: layer ? `${layer} 의 작업을 멈췄습니다.` : '모든 작업을 멈췄습니다.' } : { tone: 'danger', text: `멈추지 못했습니다 — ${await errorOf(response)}` });
    void loadTasks();
  };

  const needle = filter.trim().toLowerCase();
  const shown = (layers ?? []).filter((one) => one.toLowerCase().includes(needle));
  const pages = Math.max(1, Math.ceil(shown.length / PAGE));
  const pageItems = shown.slice((Math.min(page, pages) - 1) * PAGE, Math.min(page, pages) * PAGE);
  const running = tasks.filter((one) => one.status === 'running' || one.status === 'pending');

  return (
    <div className="flex flex-col gap-6">
      <PageHeader eyebrow="서비스" title="타일 캐시" description={`${server?.name ?? '연결'}의 GeoWebCache — 캐시하는 레이어의 타일을 미리 만들고, 다시 만들고, 비웁니다.`}>
        <button type="button" onClick={() => { void load(); void loadTasks(); }} className={buttonClass}><RefreshCw size={14} aria-hidden="true" />새로고침</button>
      </PageHeader>

      {notice ? <Notice tone={notice.tone} onClose={() => setNotice(null)}>{notice.text}</Notice> : null}
      {unsupported ? (
        <Notice tone="warning" title="타일 캐시를 관리할 수 없습니다">
          {unsupported}{server?.kind === 'tastegeo' ? ' 타일 캐시 관리 API 가 없는 옛 TASTEGEO 입니다. 서버를 새 판으로 올리면 쓸 수 있습니다.' : ''}
        </Notice>
      ) : null}

      {!unsupported ? (
        <>
          <dl className="grid gap-3 text-sm sm:grid-cols-3">
            <div className="rounded-md border border-line px-4 py-3"><dt className="text-xs text-muted">캐시하는 레이어</dt><dd className="mt-1 text-lg font-semibold tabular-nums">{layers === null ? '…' : layers.length.toLocaleString('ko-KR')}</dd></div>
            <div className="rounded-md border border-line px-4 py-3"><dt className="text-xs text-muted">돌고 있는 작업</dt><dd className="mt-1 text-lg font-semibold tabular-nums">{running.length}</dd></div>
            <div className="rounded-md border border-line px-4 py-3"><dt className="text-xs text-muted">디스크 한도</dt><dd className="mt-1 text-lg font-semibold">{quota ? (quota.enabled ? `${quota.limitBytes !== null ? formatBytes(quota.limitBytes) : '켜짐'}${quota.policy ? ` · ${quota.policy}` : ''}` : '꺼짐') : '—'}</dd></div>
          </dl>

          <Section title="작업" aside={running.length ? <button type="button" onClick={() => void stopAll()} className={`${dangerButtonClass} !h-8`}><Square size={13} aria-hidden="true" />모두 멈추기</button> : undefined}>
            {tasks.length === 0 ? <p className="text-sm text-muted">돌고 있는 작업이 없습니다.</p> : (
              <TableWrap label="타일 캐시 작업">
                <thead><tr><Th>작업</Th><Th>레이어</Th><Th>상태</Th><Th className="text-right">진행</Th><Th className="text-right">남은 시간</Th></tr></thead>
                <tbody>
                  {tasks.map((task) => (
                    <tr key={task.id}>
                      <Td label="작업" className="font-mono text-xs">#{task.id}</Td>
                      <Td label="레이어" className="font-mono text-xs">{task.layer ?? '—'}</Td>
                      <Td label="상태">{{ pending: '기다림', running: '도는 중', done: '끝', aborted: '멈춤', unknown: '?' }[task.status]}</Td>
                      <Td label="진행" className="text-right tabular-nums">{task.total > 0 ? `${task.done.toLocaleString('ko-KR')} / ${task.total.toLocaleString('ko-KR')} (${Math.floor((task.done / task.total) * 100)}%)` : task.done.toLocaleString('ko-KR')}</Td>
                      <Td label="남은 시간" className="text-right tabular-nums">{task.remaining > 0 ? `${Math.ceil(task.remaining / 60)}분` : '—'}</Td>
                    </tr>
                  ))}
                </tbody>
              </TableWrap>
            )}
          </Section>

          <Section title="캐시하는 레이어" aside={layers ? `${shown.length.toLocaleString('ko-KR')}개` : undefined}>
            <input value={filter} onChange={(event) => { setFilter(event.target.value); setPage(1); }} placeholder="레이어 이름으로 거르기" aria-label="레이어 거르기" className={`${inputClass} mb-3 w-full max-w-sm`} />
            {layers === null ? <p className="flex items-center gap-2 text-sm text-muted"><LoaderCircle size={14} className="animate-spin" aria-hidden="true" />불러오는 중…</p>
              : shown.length === 0 ? <EmptyState>{needle ? '맞는 레이어가 없습니다.' : '캐시하는 레이어가 없습니다.'}</EmptyState> : (
                <TableWrap label="캐시하는 레이어">
                  <thead><tr><Th className="w-10" /><Th>레이어</Th><Th className="w-56 text-right">작업</Th></tr></thead>
                  <tbody>
                    {pageItems.map((layer) => {
                      const config = configs[layer];
                      return (
                        <Fragment key={layer}>
                          <tr>
                            <Td><button type="button" onClick={() => void openConfig(layer)} className={iconButtonClass} aria-expanded={open === layer} aria-label={`${layer} 설정 ${open === layer ? '접기' : '펼치기'}`}>{open === layer ? <ChevronDown size={15} /> : <ChevronRight size={15} />}</button></Td>
                            <Td label="레이어" className="font-mono text-xs">{layer}</Td>
                            <Td className="text-right">
                              <span className="inline-flex justify-end gap-1">
                                <button type="button" onClick={() => setDialog({ layer, mode: 'seed' })} className={`${buttonClass} !h-8 !px-2 text-xs`}><Play size={13} aria-hidden="true" />만들기…</button>
                                <button type="button" onClick={() => setDialog({ layer, mode: 'truncate' })} className={`${buttonClass} !h-8 !px-2 text-xs`}><Eraser size={13} aria-hidden="true" />비우기…</button>
                                <button type="button" onClick={() => setDialog({ layer, mode: 'mass' })} className={`${iconButtonClass} hover:text-danger`} aria-label={`${layer} 캐시 통째로 비우기`} title="캐시 통째로 비우기"><Trash2 size={15} /></button>
                              </span>
                            </Td>
                          </tr>
                          {open === layer ? (
                            <tr>
                              <td colSpan={3} className="border-b border-line bg-[var(--bg-row)] px-6 py-3 text-xs">
                                {config === 'loading' || config === undefined ? '불러오는 중…' : typeof config === 'string' ? <span className="text-danger">{config}</span> : (
                                  <dl className="grid grid-cols-[7rem_minmax(0,1fr)] gap-x-3 gap-y-1">
                                    <dt className="text-muted">캐시</dt><dd>{config.enabled === false ? '꺼짐' : '켜짐'}</dd>
                                    <dt className="text-muted">형식</dt><dd className="font-mono">{config.formats.join(', ') || '—'}</dd>
                                    <dt className="text-muted">격자(gridset)</dt><dd className="font-mono">{config.gridsets.join(', ') || '—'}</dd>
                                    <dt className="text-muted">메타타일</dt><dd className="font-mono">{config.metatile ? `${config.metatile[0]} × ${config.metatile[1]}` : '—'}</dd>
                                    <dt className="text-muted">만료</dt><dd>{config.expireCache ? `${config.expireCache}초` : '없음'}</dd>
                                  </dl>
                                )}
                              </td>
                            </tr>
                          ) : null}
                        </Fragment>
                      );
                    })}
                  </tbody>
                </TableWrap>
              )}
            {pages > 1 ? (
              <div className="mt-3 flex items-center justify-end gap-2 text-sm">
                <button type="button" disabled={page <= 1} onClick={() => setPage(page - 1)} className={`${buttonClass} !h-8`}>이전</button>
                <span className="tabular-nums text-muted">{Math.min(page, pages)} / {pages}</span>
                <button type="button" disabled={page >= pages} onClick={() => setPage(page + 1)} className={`${buttonClass} !h-8`}>다음</button>
              </div>
            ) : null}
          </Section>
        </>
      ) : null}

      {dialog ? (
        <SeedDialog
          layer={dialog.layer}
          mode={dialog.mode}
          onClose={() => setDialog(null)}
          onDone={(text) => { setDialog(null); setNotice({ tone: 'ok', text }); void loadTasks(); }}
        />
      ) : null}
    </div>
  );
}

function SeedDialog({ layer, mode, onClose, onDone }: { layer: string; mode: SeedType | 'mass'; onClose: () => void; onDone: (text: string) => void }) {
  const [config, setConfig] = useState<CachedLayerConfig | null>(null);
  const [input, setInput] = useState<SeedInput>({ layer, type: mode === 'mass' ? 'truncate' : mode, gridSet: '', format: '', zoomStart: 0, zoomStop: 10, threads: 2 });
  const [confirm, setConfirm] = useState('');
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const tastegeo = activeServer(useServers())?.kind === 'tastegeo';

  useEffect(() => {
    if (mode === 'mass') return;
    let alive = true;
    gwc(`layers/${encodeURIComponent(layer)}.json`).then(async (response) => {
      const parsed = response.ok ? parseLayerConfig(await response.json().catch(() => null)) : null;
      if (!alive) return;
      setConfig(parsed);
      if (parsed) setInput((current) => ({ ...current, gridSet: current.gridSet || parsed.gridsets[0] || '', format: current.format || parsed.formats[0] || '' }));
    }).catch(() => undefined);
    return () => { alive = false; };
  }, [layer, mode]);

  const run = async () => {
    setProblem(null);
    if (mode === 'mass') {
      setBusy(true);
      const response = await gwc('masstruncate', { method: 'POST', headers: { 'content-type': 'text/xml' }, body: massTruncateBody(layer) });
      setBusy(false);
      if (response.ok) onDone(`${layer} 의 캐시를 통째로 비웠습니다.`); else setProblem(await errorOf(response));
      return;
    }
    const found = seedProblem(input);
    if (found) { setProblem(found); return; }
    setBusy(true);
    const response = await gwc(`seed/${encodeURIComponent(layer)}.json`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(seedRequestBody(input)) });
    setBusy(false);
    if (response.ok) onDone(`${layer} — ${TYPE_LABELS[input.type]} 작업을 보냈습니다(줌 ${input.zoomStart}~${input.zoomStop}). 아래 작업 표에서 진행을 봅니다.`);
    else setProblem(await errorOf(response));
  };

  const danger = mode === 'mass' || input.type === 'truncate';
  const ready = mode === 'mass' ? confirm.trim() === layer : Boolean(input.gridSet && input.format);

  return (
    <div className="fixed inset-0 z-[60] grid place-items-center bg-black/55 p-4" onMouseDown={() => { if (!busy) onClose(); }}>
      <section role="dialog" aria-modal="true" aria-label={`${layer} 타일 캐시`} className={`${dialogClass} ${danger ? 'border-danger' : 'border-accent'} w-[min(34rem,calc(100vw-2rem))]`} onMouseDown={(event) => event.stopPropagation()}>
        <div className="flex flex-col gap-4 p-5">
          <h2 className="text-lg font-bold">{mode === 'mass' ? '캐시 통째로 비우기' : '타일 만들기 · 비우기'}</h2>
          <p className="break-all font-mono text-sm">{layer}</p>
          {mode === 'mass' ? (
            <>
              <p className="text-sm text-muted">이 레이어의 모든 격자 · 형식 · 줌의 캐시 타일을 지웁니다. 다음 요청부터 다시 그려 캐시합니다.</p>
              <label className={labelClass}><span>확인을 위해 레이어 이름을 입력하세요</span><input value={confirm} onChange={(event) => setConfirm(event.target.value)} autoComplete="off" className={`${inputClass} font-mono`} autoFocus /></label>
            </>
          ) : (
            <div className="grid gap-3 sm:grid-cols-2">
              <label className={`${labelClass} sm:col-span-2`}>할 일
                <select value={input.type} onChange={(event) => setInput({ ...input, type: event.target.value as SeedType })} className={inputClass}>
                  {(Object.keys(TYPE_LABELS) as SeedType[]).map((type) => <option key={type} value={type}>{TYPE_LABELS[type]}</option>)}
                </select>
                {tastegeo ? (
                  <span className="text-xs font-normal leading-relaxed text-muted">
                    {input.type === 'seed' ? 'TASTEGEO 는 레이어 범위 안의 타일을 줌마다 그려 캐시합니다. 한 작업은 100만 타일까지입니다.' : 'TASTEGEO 는 줌과 상관없이 이 레이어의 캐시를 모두 지웁니다' + (input.type === 'reseed' ? '. 그다음 고른 줌 범위를 다시 그립니다.' : '.')}
                  </span>
                ) : null}
              </label>
              <label className={labelClass}>격자(gridset)
                <select value={input.gridSet} onChange={(event) => setInput({ ...input, gridSet: event.target.value })} className={inputClass}>
                  {(config?.gridsets ?? []).length ? config!.gridsets.map((one) => <option key={one} value={one}>{one}</option>) : <option value="">{config === null ? '불러오는 중…' : '없음'}</option>}
                </select>
              </label>
              <label className={labelClass}>형식
                <select value={input.format} onChange={(event) => setInput({ ...input, format: event.target.value })} className={inputClass}>
                  {(config?.formats ?? []).length ? config!.formats.map((one) => <option key={one} value={one}>{one}</option>) : <option value="">{config === null ? '불러오는 중…' : '없음'}</option>}
                </select>
              </label>
              <label className={labelClass}>시작 줌<input type="number" min={0} max={30} value={input.zoomStart} onChange={(event) => setInput({ ...input, zoomStart: Number(event.target.value) })} className={inputClass} /></label>
              <label className={labelClass}>끝 줌<input type="number" min={0} max={30} value={input.zoomStop} onChange={(event) => setInput({ ...input, zoomStop: Number(event.target.value) })} className={inputClass} /></label>
              <label className={labelClass}>스레드<input type="number" min={1} max={16} value={input.threads} onChange={(event) => setInput({ ...input, threads: Number(event.target.value) })} className={inputClass} /></label>
              <p className="self-end text-xs text-muted">줌이 1 올라갈 때마다 타일 수가 약 4배가 됩니다. 범위는 레이어 전체입니다.</p>
            </div>
          )}
          {problem ? <p className="text-sm text-danger">{problem}</p> : null}
          <div className="flex justify-end gap-2">
            <button type="button" onClick={onClose} disabled={busy} className={buttonClass}>취소</button>
            <button type="button" onClick={() => void run()} disabled={!ready || busy} className={danger ? dangerSolidButtonClass : primaryButtonClass}>
              {busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : null}{mode === 'mass' ? '통째로 비우기' : input.type === 'truncate' ? '비우기' : '보내기'}
            </button>
          </div>
        </div>
      </section>
    </div>
  );
}
