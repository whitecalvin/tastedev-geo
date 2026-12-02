'use client';

import { useEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import { Check, CircleAlert, LoaderCircle, Undo2, X } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import { bundleSize, bundleWorkspaces, parseBundle, type BundleRoot, type CatalogBundle } from '@/lib/catalog-bundle/model';
import { CATEGORY_ORDER, storeDefaults, storeFields, type ApplyResult, type PlanItem, type StoreSettings } from '@/lib/catalog-bundle/import';
import { bundleRootLabel } from '@/lib/catalog-bundle/tree-root';
import { CATEGORY_LABEL } from '@/lib/catalog-bundle/labels';
import type { UndoResult } from '@/lib/catalog-bundle/snapshot';
import { undoSnapshot, UndoResults } from '@/components/catalog-snapshots';
import { buttonClass, dangerButtonClass, dialogClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { connectionHeaders, useServers } from '@/components/servers/server-store';
import { k } from '@/lib/i18n/format';
import { tr, useT } from '@/lib/i18n/client';

// 설정 내보내기 · 가져오기 · 복사 · 붙여넣기 — 트리 메뉴(components/servers/server-explorer.tsx)에서 부른다.
// 내보내기는 /api/bundle/export 로 중립 묶음(lib/catalog-bundle)을 받아 파일로 · 앱 클립보드로, 가져오기는 이 창이
// /api/bundle/import?dryRun=true 로 미리 보고(대상에 쓰지 않음), 저장소 연결 정보를 받은 뒤 적용한다.
// GeoServer ↔ TASTEGEO 어느 쪽이든 서로 옮긴다. 비밀 값은 묶음에 없으므로 대상에 맞게 이 창에서 넣는다.

// ── 앱 클립보드 ───────────────────────────────────────────────────────────

export type CopiedBundle = { bundle: CatalogBundle; label: string };
let copied: CopiedBundle | null = null;
const clipListeners = new Set<() => void>();
const subscribeClip = (listen: () => void) => { clipListeners.add(listen); return () => { clipListeners.delete(listen); }; };
export function useCopiedBundle(): CopiedBundle | null { return useSyncExternalStore(subscribeClip, () => copied, () => null); }
export function copiedBundle(): CopiedBundle | null { return copied; }

async function errorOf(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.replace(/\s+/g, ' ').trim().slice(0, 200) || `HTTP ${response.status}`; }
}

export async function fetchBundle(serverId: string, root: BundleRoot): Promise<CatalogBundle> {
  const response = await fetch('/api/bundle/export', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ server: serverId, root }), cache: 'no-store' });
  if (!response.ok) throw new Error(await errorOf(response));
  const bundle = parseBundle(await response.json());
  if (!bundle) throw new Error(tr('설정 묶음 파일이 아닙니다.'));
  return bundle;
}

const fileSafe = (value: string) => value.replace(/[^\p{L}\p{N}._-]+/gu, '-').replace(/^-+|-+$/g, '').slice(0, 80) || 'bundle';

/** 결과 알림(트리 위 줄) — 성공 · 실패 글. 부르는 쪽이 보인다. */
export type BundleNotice = { tone: 'ok' | 'danger'; text: string };

/** 고른 노드의 설정을 JSON 파일로 내려받는다. */
export async function exportBundleFile(serverId: string, serverName: string, root: BundleRoot): Promise<BundleNotice> {
  try {
    const bundle = await fetchBundle(serverId, root);
    const blob = new Blob([`${JSON.stringify(bundle, null, 2)}\n`], { type: 'application/json' });
    const link = document.createElement('a');
    link.href = URL.createObjectURL(blob);
    link.download = `tastegeo-settings-${fileSafe(serverName)}-${fileSafe(bundleRootLabel(root))}-${bundle.createdAt.slice(0, 10)}.json`;
    document.body.append(link);
    link.click();
    link.remove();
    window.setTimeout(() => URL.revokeObjectURL(link.href), 10_000);
    return { tone: bundle.warnings.length ? 'danger' : 'ok', text: bundle.warnings.length ? tr('설정 {0}개를 내보냈습니다. 읽지 못한 것 {1}개는 빠졌습니다.', bundleSize(bundle), bundle.warnings.length) : tr('설정 {0}개를 내보냈습니다.', bundleSize(bundle)) };
  } catch (error) {
    return { tone: 'danger', text: tr('내보내지 못했습니다: {0}', error instanceof Error ? error.message : String(error)) };
  }
}

/** 고른 노드의 설정을 앱 클립보드에 담는다(시스템 클립보드에도 JSON 으로 — 다른 탭에 붙여넣을 수 있게). */
export async function copyBundle(serverId: string, serverName: string, root: BundleRoot): Promise<BundleNotice> {
  try {
    const bundle = await fetchBundle(serverId, root);
    copied = { bundle, label: `${serverName} › ${bundleRootLabel(root)}` };
    for (const listen of clipListeners) listen();
    void navigator.clipboard?.writeText(JSON.stringify(bundle)).catch(() => undefined);
    return { tone: 'ok', text: tr('설정 {0}개를 복사했습니다. 다른 연결이나 워크스페이스에 붙여넣으세요.', bundleSize(bundle)) };
  } catch (error) {
    return { tone: 'danger', text: tr('복사하지 못했습니다: {0}', error instanceof Error ? error.message : String(error)) };
  }
}

/** 붙여넣을 묶음 — 앱 클립보드, 없으면 시스템 클립보드의 JSON. */
export async function bundleToPaste(): Promise<CopiedBundle | null> {
  if (copied) return copied;
  const text = await navigator.clipboard?.readText().catch(() => '') ?? '';
  try { const bundle = parseBundle(JSON.parse(text)); return bundle ? { bundle, label: bundle.source.name } : null; } catch { return null; }
}

/** 파일을 골라 묶음으로 — 고르지 않으면 null, 형식이 다르면 오류. */
export function pickBundleFile(): Promise<CopiedBundle | null> {
  return new Promise((resolve, reject) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = 'application/json,.json';
    input.addEventListener('change', () => {
      const file = input.files?.[0];
      if (!file) { resolve(null); return; }
      file.text().then((text) => {
        let bundle: CatalogBundle | null = null;
        try { bundle = parseBundle(JSON.parse(text)); } catch { /* 아래에서 */ }
        if (bundle) resolve({ bundle, label: file.name }); else reject(new Error(tr('설정 묶음 파일이 아닙니다.')));
      }, reject);
    });
    input.addEventListener('cancel', () => resolve(null));
    input.click();
  });
}

// ── 가져오기 창 ───────────────────────────────────────────────────────────

type ImportOpen = { serverId: string; source: CopiedBundle; workspace: string | null; stores?: Record<string, StoreSettings>; onDone?: () => void } | null;
let current: ImportOpen = null;
const listeners = new Set<() => void>();
const emit = () => { for (const listen of listeners) listen(); };
/** 가져오기 창을 연다 — workspace 를 주면 워크스페이스 하나짜리 묶음을 그 워크스페이스로 붙여넣는다. */
export function openBundleImport(next: NonNullable<ImportOpen>) { current = next; emit(); }
function closeImport() { current = null; emit(); }

export function BundleImportHost() {
  const open = useSyncExternalStore((listen) => { listeners.add(listen); return () => { listeners.delete(listen); }; }, () => current, () => null);
  return open ? <ImportDialog key={`${open.serverId}|${open.workspace}|${open.source.bundle.createdAt}|${open.source.label}`} open={open} /> : null;
}

const ACTION_LABEL: Record<PlanItem['action'], string> = { create: k('만들기'), update: k('바꾸기'), skip: k('건너뜀'), blocked: k('막힘') };
const ACTION_TONE: Record<PlanItem['action'], string> = {
  create: 'text-[var(--ok)]', update: 'text-accent', skip: 'text-muted', blocked: 'text-danger',
};
const FIELD_LABEL: Record<keyof StoreSettings, string> = {
  secretReference: k('비밀 참조(연결 문자열을 담은 환경 변수 이름)'), url: k('파일 경로(url)'), host: k('호스트'), port: k('포트'),
  database: k('데이터베이스'), schema: k('스키마'), user: k('사용자'), password: k('비밀번호'),
};

function ImportDialog({ open }: { open: NonNullable<ImportOpen> }) {
  const t = useT();
  const servers = useServers();
  const server = servers.servers.find((one) => one.id === open.serverId);
  const target = server?.kind === 'geoserver' ? 'geoserver' as const : 'tastegeo' as const;
  const { bundle } = open.source;
  const workspaces = bundleWorkspaces(bundle);
  // 워크스페이스 마디에 붙여넣으면 — 워크스페이스 하나짜리 묶음(서버 전체가 아닌)을 그 워크스페이스로 바꾼다.
  const retarget = open.workspace && bundle.root.kind !== 'server' && workspaces.length === 1 && workspaces[0] !== open.workspace ? open.workspace : null;
  const [conflict, setConflict] = useState<'skip' | 'overwrite'>('skip');
  const [stores, setStores] = useState<Record<string, StoreSettings>>(open.stores ?? {});
  const [plan, setPlan] = useState<PlanItem[] | null>(null);
  const [planError, setPlanError] = useState<string | null>(null);
  const [planning, setPlanning] = useState(false);
  const [results, setResults] = useState<ApplyResult[] | null>(null);
  const [applying, setApplying] = useState(false);
  const [applyError, setApplyError] = useState<string | null>(null);
  // 적용하며 남긴 스냅샷 — 바로 되돌릴 수 있다(가져오기 기록에서도).
  const [snapshotId, setSnapshotId] = useState<string | null>(null);
  const [undoState, setUndoState] = useState<'idle' | 'confirm' | 'running'>('idle');
  const [undone, setUndone] = useState<UndoResult[] | null>(null);
  const [undoError, setUndoError] = useState<string | null>(null);
  const sequence = useRef(0);
  // 연결 정보를 받을 저장소 — 만들거나 바꿀 것, 정보가 모자라 막힌 것. 한 번 보인 칸은 값을 넣어도 남긴다.
  const [shown, setShown] = useState<string[]>([]);
  const acceptPlan = (next: PlanItem[]) => {
    setPlan(next);
    const want = next.filter((one) => one.storeKey && (one.action === 'create' || one.action === 'update' || one.needs?.length)).map((one) => one.storeKey!);
    setShown((before) => (want.every((one) => before.includes(one)) ? before : [...new Set([...before, ...want])]));
  };

  const body = useMemo(() => JSON.stringify({ server: open.serverId, bundle, targetWorkspace: retarget ?? undefined, options: { conflict, stores } }), [open.serverId, bundle, retarget, conflict, stores]);
  // 미리 보기 — 고칠 때마다(잠깐 쉰 뒤) 다시. 대상에는 읽기만 한다.
  useEffect(() => {
    if (results) return;
    const id = ++sequence.current;
    const timer = window.setTimeout(() => {
      setPlanning(true);
      fetch('/api/bundle/import?dryRun=true', { method: 'POST', headers: { 'content-type': 'application/json', ...connectionHeaders(open.serverId) }, body, cache: 'no-store' })
        .then(async (response) => {
          if (id !== sequence.current) return;
          if (!response.ok) { setPlanError(await errorOf(response)); setPlan(null); return; }
          acceptPlan(((await response.json()) as { plan: PlanItem[] }).plan); setPlanError(null);
        })
        .catch((error: unknown) => { if (id === sequence.current) setPlanError(error instanceof Error ? error.message : String(error)); })
        .finally(() => { if (id === sequence.current) setPlanning(false); });
    }, plan ? 450 : 0);
    return () => window.clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- 본문이 바뀔 때만(plan 은 첫 지연을 정하는 데만)
  }, [body, results]);

  useEffect(() => {
    const escape = (event: KeyboardEvent) => { if (event.key === 'Escape' && !applying) closeImport(); };
    window.addEventListener('keydown', escape);
    return () => window.removeEventListener('keydown', escape);
  }, [applying]);

  const storeRows = shown.map((key) => {
    const [category, workspace, ...rest] = key.split(':');
    const name = rest.join(':');
    const store = category === 'datastore'
      // 계획의 열쇠는 붙여넣을 워크스페이스로 바뀐 이름 — 바꿔 넣을 때는 묶음 안 이름(원래 워크스페이스)으로 찾는다.
      ? bundle.dataStores.find((one) => (retarget !== null || one.workspace === workspace) && one.name === name)
      : bundle.coverageStores.find((one) => (retarget !== null || one.workspace === workspace) && one.name === name);
    if (!store) return null;
    const defaults: StoreSettings = 'kind' in store ? storeDefaults(store, target) : { url: store.url ?? undefined };
    return { key, label: `${workspace}:${name}`, store, defaults, fields: storeFields(store, target), item: plan?.find((one) => one.storeKey === key) };
  }).filter((one): one is NonNullable<typeof one> => one !== null && one.fields.length > 0);

  const counts = { create: 0, update: 0, skip: 0, blocked: 0 };
  for (const one of plan ?? []) counts[one.action] += 1;
  const writes = counts.create + counts.update;
  const finished = results !== null;
  const failed = results?.filter((one) => !one.ok).length ?? 0;

  const setField = (key: string, field: keyof StoreSettings, value: string) => setStores((before) => ({ ...before, [key]: { ...before[key], [field]: value } }));
  const apply = async () => {
    setApplying(true); setApplyError(null);
    try {
      const response = await fetch('/api/bundle/import', { method: 'POST', headers: { 'content-type': 'application/json', ...connectionHeaders(open.serverId) }, body, cache: 'no-store' });
      if (!response.ok) { setApplyError(await errorOf(response)); return; }
      const payload = await response.json() as { plan: PlanItem[]; results: ApplyResult[]; snapshotId?: string | null };
      setPlan(payload.plan); setResults(payload.results); setSnapshotId(payload.snapshotId ?? null);
      open.onDone?.();
    } catch (error) {
      setApplyError(error instanceof Error ? error.message : String(error));
    } finally { setApplying(false); }
  };

  const title = t('설정 가져오기 — {0}', server?.name ?? open.serverId);
  const rows = finished ? results : plan;
  return (
    <div className="fixed inset-0 z-[60] grid place-items-center bg-black/55 p-4" onMouseDown={() => { if (!applying) closeImport(); }}>
      <section role="dialog" aria-modal="true" aria-label={title} className={`${dialogClass} border-accent w-[min(46rem,calc(100vw-2rem))]`} onMouseDown={(event) => event.stopPropagation()}>
        <div className="flex max-h-[calc(100vh-2rem)] flex-col gap-4 overflow-y-auto p-5">
          <div className="flex items-start justify-between gap-3">
            <h2 className="text-lg font-bold">{title}</h2>
            {!applying ? <button type="button" onClick={closeImport} aria-label={t('닫기')} className="grid size-8 place-items-center rounded text-muted hover:text-ink"><X size={16} /></button> : null}
          </div>
          <p className="text-sm text-[var(--ink-soft)]">
            {t('가져올 것: {0} ({1} 「{2}」에서 내보냄, 설정 {3}개)', open.source.label, bundle.source.kind === 'geoserver' ? 'GeoServer' : 'TASTEGEO', bundle.source.name, bundleSize(bundle))}
            {retarget ? <span className="block">{t('워크스페이스 {0} 의 것을 {1} 에 붙여넣습니다.', workspaces[0], retarget)}</span> : null}
            <span className="block text-xs text-muted">{t('먼저 대상에 무엇이 있는지 읽어(쓰지 않고) 할 일을 보입니다. 비밀번호 같은 비밀 값은 묶음에 없으므로 아래에 넣으세요.')}</span>
          </p>

          {!finished ? (
            <fieldset className="flex flex-wrap gap-4 text-sm" disabled={applying}>
              <legend className="mb-1 text-[13px] font-semibold">{t('대상에 이미 있으면')}</legend>
              <label className="flex items-center gap-1.5"><input type="radio" name="bundle-conflict" checked={conflict === 'skip'} onChange={() => setConflict('skip')} />{t('건너뛰기')}</label>
              <label className="flex items-center gap-1.5"><input type="radio" name="bundle-conflict" checked={conflict === 'overwrite'} onChange={() => setConflict('overwrite')} />{t('덮어쓰기')}</label>
            </fieldset>
          ) : null}

          {!finished && storeRows.length ? (
            <section aria-label={t('저장소 연결 정보')} className="flex flex-col gap-3">
              <h3 className="text-[13px] font-semibold">{t('저장소 연결 정보 ({0} 에 맞게)', target === 'geoserver' ? 'GeoServer' : 'TASTEGEO')}</h3>
              {storeRows.map((row) => (
                <div key={row.key} className="rounded border border-line p-3">
                  <p className="mb-2 flex flex-wrap items-baseline gap-2 text-sm">
                    <span className="font-mono">{row.label}</span>
                    <span className="text-xs text-muted">{'kind' in row.store ? row.store.type : row.store.type}</span>
                    {row.item?.needs?.length ? <span className="text-xs text-danger">{t('넣어야 할 칸: {0}', row.item.needs.map((one) => t(FIELD_LABEL[one])).join(', '))}</span> : null}
                  </p>
                  <div className="grid gap-2 sm:grid-cols-2">
                    {row.fields.map((field) => (
                      <label key={field} className={`${labelClass} ${field === 'secretReference' || field === 'url' ? 'sm:col-span-2' : ''}`}>
                        {t(FIELD_LABEL[field])}
                        <input
                          value={stores[row.key]?.[field] ?? row.defaults[field] ?? ''}
                          onChange={(event) => setField(row.key, field, event.target.value)}
                          type={field === 'password' ? 'password' : 'text'}
                          autoComplete={field === 'password' ? 'new-password' : 'off'}
                          placeholder={field === 'secretReference' ? 'TASTEGEO_PG_MAIN' : field === 'url' && target === 'tastegeo' ? 'file:data/roads.gpkg' : undefined}
                          disabled={applying}
                          className={`${inputClass} font-mono`}
                        />
                      </label>
                    ))}
                  </div>
                </div>
              ))}
            </section>
          ) : null}

          <section aria-label={finished ? t('가져오기 결과') : t('미리 보기')} className="flex flex-col gap-2">
            <h3 className="flex items-center gap-2 text-[13px] font-semibold">
              {finished ? t('결과') : t('미리 보기')}
              {planning && !finished ? <LoaderCircle size={13} className="animate-spin text-muted" aria-hidden="true" /> : null}
              {plan && !finished ? <span className="font-normal text-muted">{t('만들기 {0} · 바꾸기 {1} · 건너뜀 {2} · 막힘 {3}', counts.create, counts.update, counts.skip, counts.blocked)}</span> : null}
            </h3>
            {planError ? <p role="alert" className="text-sm text-danger">{planError}</p> : null}
            {rows ? (
              <ul className="m-0 max-h-72 list-none overflow-y-auto rounded border border-line p-0 text-sm">
                {[...rows].sort((a, b) => CATEGORY_ORDER.indexOf(a.category) - CATEGORY_ORDER.indexOf(b.category)).map((one) => {
                  const result = finished ? one as ApplyResult : null;
                  return (
                    <li key={`${one.category}|${one.key}`} className="flex items-start gap-2 border-b border-line px-3 py-1.5 last:border-b-0">
                      {result ? (result.ok ? <Check size={14} className="mt-0.5 shrink-0 text-[var(--ok)]" aria-hidden="true" /> : <CircleAlert size={14} className="mt-0.5 shrink-0 text-danger" aria-hidden="true" />)
                        : <span className={`w-14 shrink-0 text-xs font-semibold ${ACTION_TONE[one.action]}`}>{t(ACTION_LABEL[one.action])}</span>}
                      <span className="w-24 shrink-0 text-xs text-muted">{t(CATEGORY_LABEL[one.category])}</span>
                      <span className="min-w-0">
                        <span className="break-all font-mono">{one.key}</span>
                        {result && !result.ok && result.message ? <span className="block text-xs text-danger">{t(result.message)}</span> : null}
                        {!result && one.reason ? <span className={`block text-xs ${one.action === 'blocked' ? 'text-danger' : 'text-muted'}`}>{t(one.reason)}</span> : null}
                      </span>
                    </li>
                  );
                })}
                {!rows.length ? <li className="px-3 py-1.5 text-muted">{t('할 일이 없습니다.')}</li> : null}
              </ul>
            ) : null}
            {bundle.warnings.length ? <p className="text-xs text-muted">{t('내보낼 때 읽지 못한 것 {0}개는 묶음에 없습니다.', bundle.warnings.length)}</p> : null}
          </section>

          {applyError ? <p role="alert" className="text-sm text-danger">{applyError}</p> : null}
          {finished ? <p className={`text-sm ${failed ? 'text-danger' : 'text-muted'}`}>{failed ? t('{0}개는 했고 {1}개는 못 했습니다.', results.length - failed, failed) : t('{0}개 모두 했습니다.', results.length)}</p> : null}
          {undone ? <section aria-label={t('되돌리기 결과')}><UndoResults results={undone} /></section> : null}
          {undoError ? <p role="alert" className="text-sm text-danger">{undoError}</p> : null}

          <div className="flex justify-end gap-2">
            {finished && snapshotId && !undone ? (undoState === 'idle' ? (
              <button type="button" onClick={() => setUndoState('confirm')} className={dangerButtonClass}><Undo2 size={14} aria-hidden="true" />{t('되돌리기…')}</button>
            ) : (
              <button
                type="button"
                disabled={undoState === 'running'}
                onClick={() => {
                  setUndoState('running'); setUndoError(null);
                  void undoSnapshot(snapshotId, open.serverId).then((outcome) => {
                    if ('error' in outcome) { setUndoError(outcome.error); setUndoState('idle'); return; }
                    setUndone(outcome.results); open.onDone?.();
                  });
                }}
                className={dangerButtonClass}
              >
                {undoState === 'running' ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <Undo2 size={14} aria-hidden="true" />}{t('정말 되돌리기')}
              </button>
            )) : null}
            {finished ? <button type="button" onClick={closeImport} className={primaryButtonClass}>{t('닫기')}</button> : (
              <>
                <button type="button" onClick={closeImport} disabled={applying} className={buttonClass}>{t('취소')}</button>
                <button type="button" onClick={() => void apply()} disabled={!plan || planning || applying || writes === 0} className={primaryButtonClass}>
                  {applying ? <><LoaderCircle size={14} className="animate-spin" aria-hidden="true" />{t('가져오는 중…')}</> : t('{0}개 가져오기', writes)}
                </button>
              </>
            )}
          </div>
        </div>
      </section>
    </div>
  );
}
