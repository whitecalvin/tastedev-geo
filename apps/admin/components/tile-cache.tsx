'use client';

import { Fragment, useCallback, useEffect, useState } from 'react';
import { ChevronDown, ChevronRight, Eraser, LoaderCircle, Play, RefreshCw, Square, Trash2 } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import {
  expireHours, formatBytes, layerSettingsBody, layerSettingsProblem, MAX_EXPIRE_HOURS, MAX_SEED_COMBINATIONS, massTruncateBody, parameterCombinations, parseCachedLayers, parseDiskQuota, parseLayerConfig, parseSeedTasks, seedProblem, seedRequestBody,
  type CachedLayerConfig, type DiskQuota, type SeedInput, type SeedTask, type SeedType,
} from '@/lib/tastegeo/tile-cache';
import { PageHeader } from '@/components/ui/page-header';
import { EmptyState, Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { buttonClass, dangerButtonClass, dangerSolidButtonClass, dialogClass, iconButtonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { activeServer, useServers } from '@/components/servers/server-store';
import { GridSets } from '@/components/gridsets';
import { currentTag, useT } from '@/lib/i18n/client';
import { k } from '@/lib/i18n/format';
import { useTabState } from '@/lib/tab-state';

/**
 * 타일 캐시 — GeoWebCache REST 로 캐시하는 레이어를 보고, 타일을 미리 만들고(seed) · 다시 만들고(reseed) · 비운다(truncate).
 * GeoServer 와 TASTEGEO 모두 같은 꼴(GeoWebCache REST)로 다룬다. TASTEGEO 격자는 EPSG:900913(줌 0~30) · EPSG:4326(줌 0~21) · EPSG:5179 · EPSG:5186(줌 0~14)이고, 비우기 · 다시 만들기가
 * 줌과 상관없이 레이어 캐시를 통째로 지우며, 한 작업은 100만 타일까지다(대화상자에서 알린다).
 * 옛 TASTEGEO 처럼 API 가 없으면 그렇다고 알린다.
 * 돌고 있는 작업은 3초마다 다시 묻고, 모두 · 레이어별로 멈출 수 있다. 대리 API: /api/tastegeo/gwc/<경로>(lib/tastegeo/tile-cache.ts).
 */

const PAGE = 50;
const TYPE_LABELS: Record<SeedType, string> = { seed: k('만들기(없는 타일만)'), reseed: k('다시 만들기(모두 새로)'), truncate: k('비우기(줌 범위)') };

async function gwc(path: string, init?: RequestInit): Promise<Response> {
  return fetch(`/api/tastegeo/gwc/${path}`, { cache: 'no-store', ...init });
}

async function errorOf(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim().slice(0, 200) || `HTTP ${response.status}`; }
}

export function TileCache() {
  const t = useT();
  const servers = useServers();
  const server = activeServer(servers);
  const [layers, setLayers] = useState<string[] | null>(null);
  const [unsupported, setUnsupported] = useState<string | null>(null);
  const [quota, setQuota] = useState<DiskQuota | null>(null);
  const [tasks, setTasks] = useState<SeedTask[]>([]);
  // 거르기 · 쪽 · 펼친 레이어는 탭에 남는다(다른 탭에 갔다 와도 그대로).
  const [filter, setFilter] = useTabState('tileCache.filter', '');
  const [page, setPage] = useTabState('tileCache.page', 1);
  const [open, setOpen] = useTabState<string | null>('tileCache.open', null);
  const [configs, setConfigs] = useState<Record<string, CachedLayerConfig | 'loading' | string>>({});
  const [dialog, setDialog] = useState<{ layer: string; mode: SeedType | 'mass' } | null>(null);
  const [notice, setNotice] = useState<{ tone: 'ok' | 'danger'; text: string } | null>(null);

  const load = useCallback(async () => {
    setLayers(null); setUnsupported(null);
    const response = await gwc('layers.json');
    if (response.status === 404) { setUnsupported(t('이 서버에는 타일 캐시 관리 API(GeoWebCache REST)가 없습니다.')); setLayers([]); return; }
    if (!response.ok) { setUnsupported(await errorOf(response)); setLayers([]); return; }
    setLayers(parseCachedLayers(await response.json()));
    const quotaResponse = await gwc('diskquota.json');
    setQuota(quotaResponse.ok ? parseDiskQuota(await quotaResponse.json().catch(() => null)) : null);
  }, [t]);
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

  const fetchConfig = useCallback(async (layer: string) => {
    setConfigs((current) => ({ ...current, [layer]: 'loading' }));
    const response = await gwc(`layers/${encodeURIComponent(layer)}.json`);
    const parsed = response.ok ? parseLayerConfig(await response.json().catch(() => null)) : null;
    setConfigs((current) => ({ ...current, [layer]: parsed ?? (response.ok ? t('설정을 읽지 못했습니다.') : `HTTP ${response.status}`) }));
  }, [t]);
  const openConfig = async (layer: string) => {
    setOpen((current) => (current === layer ? null : layer));
    if (configs[layer] && typeof configs[layer] !== 'string') return;
    await fetchConfig(layer);
  };
  // 탭에 돌아와 펼친 레이어가 남아 있으면 그 설정을 다시 받는다.
  const restoredOpen = open !== null && configs[open] === undefined ? open : null;
  useEffect(() => { if (restoredOpen) queueMicrotask(() => void fetchConfig(restoredOpen)); }, [restoredOpen, fetchConfig]);

  const reloadConfig = async (layer: string) => {
    const response = await gwc(`layers/${encodeURIComponent(layer)}.json`);
    const parsed = response.ok ? parseLayerConfig(await response.json().catch(() => null)) : null;
    if (parsed) setConfigs((current) => ({ ...current, [layer]: parsed }));
  };

  const stopAll = async (layer?: string) => {
    const response = await gwc(layer ? `seed/${encodeURIComponent(layer)}` : 'seed', { method: 'POST', headers: { 'content-type': 'application/x-www-form-urlencoded' }, body: 'kill_all=all' });
    setNotice(response.ok ? { tone: 'ok', text: layer ? t('{0} 의 작업을 멈췄습니다.', layer) : t('모든 작업을 멈췄습니다.') } : { tone: 'danger', text: t('멈추지 못했습니다 — {0}', await errorOf(response)) });
    void loadTasks();
  };

  const needle = filter.trim().toLowerCase();
  const shown = (layers ?? []).filter((one) => one.toLowerCase().includes(needle));
  const pages = Math.max(1, Math.ceil(shown.length / PAGE));
  const pageItems = shown.slice((Math.min(page, pages) - 1) * PAGE, Math.min(page, pages) * PAGE);
  const running = tasks.filter((one) => one.status === 'running' || one.status === 'pending');

  return (
    <div className="flex flex-col gap-6">
      <PageHeader eyebrow={t('서비스')} title={t('타일 캐시')} description={t('{0}의 GeoWebCache — 캐시하는 레이어의 타일을 미리 만들고, 다시 만들고, 비웁니다.', server?.name ?? t('연결'))}>
        <button type="button" onClick={() => { void load(); void loadTasks(); }} className={buttonClass}><RefreshCw size={14} aria-hidden="true" />{t('새로고침')}</button>
      </PageHeader>

      {notice ? <Notice tone={notice.tone} onClose={() => setNotice(null)}>{t(notice.text)}</Notice> : null}
      {unsupported ? (
        <Notice tone="warning" title={t('타일 캐시를 관리할 수 없습니다')}>
          {unsupported}{server?.kind === 'tastegeo' ? t(' 타일 캐시 관리 API 가 없는 옛 TASTEGEO 입니다. 서버를 새 판으로 올리면 쓸 수 있습니다.') : ''}
        </Notice>
      ) : null}

      {!unsupported ? (
        <>
          <dl className="grid gap-3 text-sm sm:grid-cols-3">
            <div className="rounded-md border border-line px-4 py-3"><dt className="text-xs text-muted">{t('캐시하는 레이어')}</dt><dd className="mt-1 text-lg font-semibold tabular-nums">{layers === null ? '…' : layers.length.toLocaleString(currentTag())}</dd></div>
            <div className="rounded-md border border-line px-4 py-3"><dt className="text-xs text-muted">{t('돌고 있는 작업')}</dt><dd className="mt-1 text-lg font-semibold tabular-nums">{running.length}</dd></div>
            <div className="rounded-md border border-line px-4 py-3"><dt className="text-xs text-muted">{t('디스크 한도')}</dt><dd className="mt-1 text-lg font-semibold">{quota ? (quota.enabled ? `${quota.limitBytes !== null ? formatBytes(quota.limitBytes) : t('켜짐')}${quota.policy ? ` · ${quota.policy}` : ''}` : t('꺼짐')) : '—'}</dd></div>
          </dl>

          <Section title={t('작업')} aside={running.length ? <button type="button" onClick={() => void stopAll()} className={`${dangerButtonClass} !h-8`}><Square size={13} aria-hidden="true" />{t('모두 멈추기')}</button> : undefined}>
            {tasks.length === 0 ? <p className="text-sm text-muted">{t('돌고 있는 작업이 없습니다.')}</p> : (
              <TableWrap label={t('타일 캐시 작업')}>
                <thead><tr><Th>{t('작업')}</Th><Th>{t('레이어')}</Th><Th>{t('상태')}</Th><Th className="text-right">{t('진행')}</Th><Th className="text-right">{t('남은 시간')}</Th></tr></thead>
                <tbody>
                  {tasks.map((task) => (
                    <tr key={task.id}>
                      <Td label={t('작업')} className="font-mono text-xs">#{task.id}</Td>
                      <Td label={t('레이어')} className="font-mono text-xs">{task.layer ?? '—'}</Td>
                      <Td label={t('상태')}>{{ pending: t('기다림'), running: t('도는 중'), done: t('끝'), aborted: t('멈춤'), unknown: '?' }[task.status]}</Td>
                      <Td label={t('진행')} className="text-right tabular-nums">{task.total > 0 ? `${task.done.toLocaleString(currentTag())} / ${task.total.toLocaleString(currentTag())} (${Math.floor((task.done / task.total) * 100)}%)` : task.done.toLocaleString(currentTag())}</Td>
                      <Td label={t('남은 시간')} className="text-right tabular-nums">{task.remaining > 0 ? t('{0}분', Math.ceil(task.remaining / 60)) : '—'}</Td>
                    </tr>
                  ))}
                </tbody>
              </TableWrap>
            )}
          </Section>

          <Section title={t('캐시하는 레이어')} aside={layers ? t('{0}개', shown.length.toLocaleString(currentTag())) : undefined}>
            <input value={filter} onChange={(event) => { setFilter(event.target.value); setPage(1); }} placeholder={t('레이어 이름으로 거르기')} aria-label={t('레이어 거르기')} className={`${inputClass} mb-3 w-full max-w-sm`} />
            {layers === null ? <p className="flex items-center gap-2 text-sm text-muted"><LoaderCircle size={14} className="animate-spin" aria-hidden="true" />{t('불러오는 중…')}</p>
              : shown.length === 0 ? <EmptyState>{needle ? t('맞는 레이어가 없습니다.') : t('캐시하는 레이어가 없습니다.')}</EmptyState> : (
                <TableWrap label={t('캐시하는 레이어')}>
                  <thead><tr><Th className="w-10" /><Th>{t('레이어')}</Th><Th className="w-56 text-right">{t('작업')}</Th></tr></thead>
                  <tbody>
                    {pageItems.map((layer) => {
                      const config = configs[layer];
                      return (
                        <Fragment key={layer}>
                          <tr>
                            <Td><button type="button" onClick={() => void openConfig(layer)} className={iconButtonClass} aria-expanded={open === layer} aria-label={open === layer ? t('{0} 설정 접기', layer) : t('{0} 설정 펼치기', layer)}>{open === layer ? <ChevronDown size={15} /> : <ChevronRight size={15} />}</button></Td>
                            <Td label={t('레이어')} className="font-mono text-xs">{layer}</Td>
                            <Td className="text-right">
                              <span className="inline-flex justify-end gap-1">
                                <button type="button" onClick={() => setDialog({ layer, mode: 'seed' })} className={`${buttonClass} !h-8 !px-2 text-xs`}><Play size={13} aria-hidden="true" />{t('만들기…')}</button>
                                <button type="button" onClick={() => setDialog({ layer, mode: 'truncate' })} className={`${buttonClass} !h-8 !px-2 text-xs`}><Eraser size={13} aria-hidden="true" />{t('비우기…')}</button>
                                <button type="button" onClick={() => setDialog({ layer, mode: 'mass' })} className={`${iconButtonClass} hover:text-danger`} aria-label={t('{0} 캐시 통째로 비우기', layer)} title={t('캐시 통째로 비우기')}><Trash2 size={15} /></button>
                              </span>
                            </Td>
                          </tr>
                          {open === layer ? (
                            <tr>
                              <td colSpan={3} className="border-b border-line bg-[var(--bg-row)] px-6 py-3 text-xs">
                                {config === 'loading' || config === undefined ? t('불러오는 중…') : typeof config === 'string' ? <span className="text-danger">{config}</span> : (
                                  <dl className="grid grid-cols-[7rem_minmax(0,1fr)] gap-x-3 gap-y-1">
                                    <dt className="text-muted">{t('캐시')}</dt><dd>{config.enabled === false ? t('꺼짐') : t('켜짐')}</dd>
                                    <dt className="text-muted">{t('형식')}</dt><dd className="font-mono">{config.formats.join(', ') || '—'}</dd>
                                    <dt className="text-muted">{t('격자(gridset)')}</dt><dd className="font-mono">{config.gridsets.join(', ') || '—'}</dd>
                                    <dt className="text-muted">{t('메타타일')}</dt><dd className="font-mono">{config.metatile ? `${config.metatile[0]} × ${config.metatile[1]}` : '—'}</dd>
                                    <dt className="text-muted">{t('만료')}</dt><dd>{config.expireCache ? (config.expireCache % 3600 === 0 ? t('{0}시간', config.expireCache / 3600) : t('{0}초', config.expireCache)) : t('없음')}</dd>
                                    {config.quotaBytes !== null ? <><dt className="text-muted">{t('용량 한도')}</dt><dd>{config.quotaBytes ? formatBytes(config.quotaBytes) : t('없음')}</dd></> : null}
                                  </dl>
                                )}
                                {config && typeof config !== 'string' && config.quotaBytes !== null ? (
                                  <LayerSettings
                                    key={`${config.expireCache}-${config.quotaBytes}`}
                                    layer={layer}
                                    config={config}
                                    onSaved={(text) => { setNotice({ tone: 'ok', text }); void reloadConfig(layer); }}
                                    onFailed={(text) => setNotice({ tone: 'danger', text })}
                                  />
                                ) : null}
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
                <button type="button" disabled={page <= 1} onClick={() => setPage(page - 1)} className={`${buttonClass} !h-8`}>{t('이전')}</button>
                <span className="tabular-nums text-muted">{Math.min(page, pages)} / {pages}</span>
                <button type="button" disabled={page >= pages} onClick={() => setPage(page + 1)} className={`${buttonClass} !h-8`}>{t('다음')}</button>
              </div>
            ) : null}
          </Section>

          <GridSets editable={server?.kind === 'tastegeo'} onNotice={setNotice} />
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

/** 레이어 만료 · 용량 한도(TASTEGEO) — 펼친 레이어 줄 안에서 고친다. 0 이면 없음. */
function LayerSettings({ layer, config, onSaved, onFailed }: { layer: string; config: CachedLayerConfig; onSaved: (text: string) => void; onFailed: (text: string) => void }) {
  const t = useT();
  // 고치던 값은 레이어 · 저장된 설정마다 탭에 남는다(설정이 바뀌면 새 값부터).
  const version = `${layer}|${config.expireCache ?? 0}|${config.quotaBytes ?? 0}`;
  const [hours, setHours] = useTabState(`tileCache.hours.${version}`, String(expireHours(config.expireCache ?? 0)));
  const [megabytes, setMegabytes] = useTabState(`tileCache.megabytes.${version}`, String(Math.round(((config.quotaBytes ?? 0) / 1024 / 1024) * 100) / 100));
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const save = async () => {
    const expire = Number(hours || 0);
    const quota = Number(megabytes || 0);
    const found = layerSettingsProblem(expire, quota);
    setProblem(found);
    if (found) return;
    setBusy(true);
    const response = await gwc(`layers/${encodeURIComponent(layer)}.json`, { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify(layerSettingsBody(layer, expire, quota)) });
    setBusy(false);
    if (response.ok) onSaved(t('{0} 캐시 설정을 저장했습니다.', layer));
    else onFailed(t('저장하지 못했습니다 — {0}', await errorOf(response)));
  };
  return (
    <form onSubmit={(event) => { event.preventDefault(); void save(); }} className="mt-3 flex flex-wrap items-end gap-3 border-t border-line pt-3">
      <label className={labelClass}>{t('만료(시간)')}<input type="number" min={0} max={MAX_EXPIRE_HOURS} step="any" value={hours} onChange={(event) => setHours(event.target.value)} className={`${inputClass} w-32`} /></label>
      <label className={labelClass}>{t('용량 한도(MB)')}<input type="number" min={0} step="any" value={megabytes} onChange={(event) => setMegabytes(event.target.value)} className={`${inputClass} w-32`} /></label>
      <button type="submit" disabled={busy} className={`${primaryButtonClass} !h-9`}>{busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : null}{t('캐시 설정 저장')}</button>
      <p className="basis-full text-muted">{problem ? <span className="text-danger">{t(problem)}</span> : t('0 이면 없음. 만료가 지난 타일은 다음 요청 때 다시 그리고, 한도를 넘으면 이 레이어의 오래된 타일부터 지웁니다.')}</p>
    </form>
  );
}

function SeedDialog({ layer, mode, onClose, onDone }: { layer: string; mode: SeedType | 'mass'; onClose: () => void; onDone: (text: string) => void }) {
  const t = useT();
  const [config, setConfig] = useState<CachedLayerConfig | null>(null);
  const [input, setInput] = useState<SeedInput>({ layer, type: mode === 'mass' ? 'truncate' : mode, gridSet: '', format: '', zoomStart: 0, zoomStop: 10, threads: 2 });
  const [confirm, setConfirm] = useState('');
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  /** 차원(매개변수 거르개)마다 고른 값들 — 조합마다 작업 하나. */
  const [choices, setChoices] = useState<Record<string, string[]>>({});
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
      if (response.ok) onDone(t('{0} 의 캐시를 통째로 비웠습니다.', layer)); else setProblem(await errorOf(response));
      return;
    }
    const found = seedProblem(input);
    if (found) { setProblem(found); return; }
    // 차원 값을 여럿 고르면 조합마다 작업 하나(서버가 4개씩 돌리고 나머지는 대기열).
    const combos = input.type === 'truncate' ? [{}] : parameterCombinations(choices);
    if (combos.length > MAX_SEED_COMBINATIONS) { setProblem(t('차원 값 조합이 너무 많습니다({0}개). {1}개 이하로 고르세요.', combos.length, MAX_SEED_COMBINATIONS)); return; }
    setBusy(true);
    let sent = 0;
    for (const parameters of combos) {
      const response = await gwc(`seed/${encodeURIComponent(layer)}.json`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(seedRequestBody({ ...input, parameters })) });
      if (!response.ok) { setBusy(false); setProblem(sent ? t('{0}개 작업을 보낸 뒤 멈췄습니다 — {1}', sent, await errorOf(response)) : await errorOf(response)); return; }
      sent += 1;
    }
    setBusy(false);
    onDone(sent > 1
      ? t('{0} — {1} 작업 {2}개를 보냈습니다(줌 {3}~{4}, 차원 값 조합마다). 아래 작업 표에서 진행을 봅니다.', layer, t(TYPE_LABELS[input.type]), sent, input.zoomStart, input.zoomStop)
      : t('{0} — {1} 작업을 보냈습니다(줌 {2}~{3}). 아래 작업 표에서 진행을 봅니다.', layer, t(TYPE_LABELS[input.type]), input.zoomStart, input.zoomStop));
  };

  const danger = mode === 'mass' || input.type === 'truncate';
  const ready = mode === 'mass' ? confirm.trim() === layer : Boolean(input.gridSet && input.format);

  return (
    <div className="fixed inset-0 z-[60] grid place-items-center bg-black/55 p-4" onMouseDown={() => { if (!busy) onClose(); }}>
      <section role="dialog" aria-modal="true" aria-label={t('{0} 타일 캐시', layer)} className={`${dialogClass} ${danger ? 'border-danger' : 'border-accent'} w-[min(34rem,calc(100vw-2rem))]`} onMouseDown={(event) => event.stopPropagation()}>
        <div className="flex flex-col gap-4 p-5">
          <h2 className="text-lg font-bold">{mode === 'mass' ? t('캐시 통째로 비우기') : t('타일 만들기 · 비우기')}</h2>
          <p className="break-all font-mono text-sm">{layer}</p>
          {mode === 'mass' ? (
            <>
              <p className="text-sm text-muted">{t('이 레이어의 모든 격자 · 형식 · 줌의 캐시 타일을 지웁니다. 다음 요청부터 다시 그려 캐시합니다.')}</p>
              <label className={labelClass}><span>{t('확인을 위해 레이어 이름을 입력하세요')}</span><input value={confirm} onChange={(event) => setConfirm(event.target.value)} autoComplete="off" className={`${inputClass} font-mono`} autoFocus /></label>
            </>
          ) : (
            <div className="grid gap-3 sm:grid-cols-2">
              <label className={`${labelClass} sm:col-span-2`}>{t('할 일')}<select value={input.type} onChange={(event) => setInput({ ...input, type: event.target.value as SeedType })} className={inputClass}>
                  {(Object.keys(TYPE_LABELS) as SeedType[]).map((type) => <option key={type} value={type}>{t(TYPE_LABELS[type])}</option>)}
                </select>
                {tastegeo ? (
                  <span className="text-xs font-normal leading-relaxed text-muted">
                    {input.type === 'seed' ? t('TASTEGEO 는 레이어 범위 안의 타일을 줌마다 그려 캐시합니다. 한 작업은 100만 타일까지입니다.') : t('TASTEGEO 는 줌과 상관없이 이 레이어의 캐시를 모두 지웁니다') + (input.type === 'reseed' ? t('. 그다음 고른 줌 범위를 다시 그립니다.') : '.')}
                  </span>
                ) : null}
              </label>
              <label className={labelClass}>{t('격자(gridset)')}<select value={input.gridSet} onChange={(event) => setInput({ ...input, gridSet: event.target.value })} className={inputClass}>
                  {(config?.gridsets ?? []).length ? config!.gridsets.map((one) => <option key={one} value={one}>{one}</option>) : <option value="">{config === null ? t('불러오는 중…') : t('없음')}</option>}
                </select>
              </label>
              <label className={labelClass}>{t('형식')}<select value={input.format} onChange={(event) => setInput({ ...input, format: event.target.value })} className={inputClass}>
                  {(config?.formats ?? []).length ? config!.formats.map((one) => <option key={one} value={one}>{one}</option>) : <option value="">{config === null ? t('불러오는 중…') : t('없음')}</option>}
                </select>
              </label>
              <label className={labelClass}>{t('시작 줌')}<input type="number" min={0} max={30} value={input.zoomStart} onChange={(event) => setInput({ ...input, zoomStart: Number(event.target.value) })} className={inputClass} /></label>
              <label className={labelClass}>{t('끝 줌')}<input type="number" min={0} max={30} value={input.zoomStop} onChange={(event) => setInput({ ...input, zoomStop: Number(event.target.value) })} className={inputClass} /></label>
              <label className={labelClass}>{t('스레드')}<input type="number" min={1} max={16} value={input.threads} onChange={(event) => setInput({ ...input, threads: Number(event.target.value) })} className={inputClass} /></label>
              {/* 차원(TIME · ELEVATION …)이나 매개변수 거르개가 있으면 값 하나를 고른다 — 고른 값의 타일만 만든다. */}
              {input.type !== 'truncate' ? (config?.filters ?? []).map((filter) => {
                const picked = choices[filter.key] ?? [];
                const toggle = (value: string) => setChoices({ ...choices, [filter.key]: picked.includes(value) ? picked.filter((one) => one !== value) : [...picked, value] });
                return filter.values.length ? (
                  <fieldset key={filter.key} className="flex flex-col gap-1.5 sm:col-span-2">
                    <legend className="text-[13px] font-semibold">{filter.key} <span className="font-normal text-muted">{t('— 여럿 고르면 값마다 작업, 고르지 않으면 기본값')}</span></legend>
                    <div className="flex flex-wrap gap-x-4 gap-y-1">
                      {filter.values.map((value) => (
                        <label key={value} className="inline-flex items-center gap-1.5 text-sm">
                          <input type="checkbox" checked={picked.includes(value)} onChange={() => toggle(value)} />
                          <span className="font-mono">{value}</span>{value === filter.defaultValue ? <span className="text-xs text-muted">({t('기본')})</span> : null}
                        </label>
                      ))}
                      <button type="button" onClick={() => setChoices({ ...choices, [filter.key]: picked.length === filter.values.length ? [] : [...filter.values] })} className="text-xs text-accent hover:underline">
                        {picked.length === filter.values.length ? t('모두 풀기') : t('모두 고르기')}
                      </button>
                    </div>
                  </fieldset>
                ) : (
                  <label key={filter.key} className={labelClass}>{filter.key}
                    <input value={picked.join(', ')} onChange={(event) => setChoices({ ...choices, [filter.key]: event.target.value.split(',').map((one) => one.trim()).filter(Boolean) })} placeholder={filter.defaultValue || t('기본값')} className={inputClass} />
                    <span className="text-xs font-normal text-muted">{t('쉼표로 여러 값을 넣으면 값마다 작업입니다.')}</span>
                  </label>
                );
              }) : null}
              <p className="self-end text-xs text-muted">{t('줌이 1 올라갈 때마다 타일 수가 약 4배가 됩니다. 범위는 레이어 전체입니다.')}</p>
            </div>
          )}
          {problem ? <p className="text-sm text-danger">{t(problem)}</p> : null}
          <div className="flex justify-end gap-2">
            <button type="button" onClick={onClose} disabled={busy} className={buttonClass}>{t('취소')}</button>
            <button type="button" onClick={() => void run()} disabled={!ready || busy} className={danger ? dangerSolidButtonClass : primaryButtonClass}>
              {busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : null}{mode === 'mass' ? t('통째로 비우기') : input.type === 'truncate' ? t('비우기') : t('보내기')}
            </button>
          </div>
        </div>
      </section>
    </div>
  );
}
