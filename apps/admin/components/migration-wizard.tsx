'use client';

import { useEffect, useState } from 'react';
import Link from 'next/link';
import { useSearchParams } from 'next/navigation';
import { ArrowLeft, ArrowRight, Check, ClipboardCheck, LoaderCircle, Upload } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import type { RestMigrationReport } from '@/lib/tastegeo/migration';
import type { CompareSide } from '@/lib/tastegeo/compare';
import { bundleRootLabel, bundleRootOfPath } from '@/lib/catalog-bundle/tree-root';
import { storeKeyOf, type ApplyResult, type PlanItem } from '@/lib/catalog-bundle/import';
import { bundleSize, emptyBundle, type BundleCoverageStore, type BundleDataStore, type CatalogBundle } from '@/lib/catalog-bundle/model';
import { suggestSecrets, transferFile, verifyLayer, type VerifyState } from '@/lib/tastegeo/migration-files';
import { fetchBundle, openBundleImport } from '@/components/catalog-bundle';
import { MigrationReport } from '@/components/migration-report';
import { connectionHeaders, connectionVersionOf, useServers } from '@/components/servers/server-store';
import { Badge, type BadgeTone } from '@/components/ui/badge';
import { EmptyState, Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { buttonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { k } from '@/lib/i18n/format';
import { useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';

// GeoServer 전환 마법사 — 연결 선택 → 점검 → 데이터 → 설정 → 확인을 차례로 안내한다.
// 점검(/api/migration/rest) · 설정 이동(/api/bundle) · 레이어 비교(/api/compare)는 기존 기능을 그대로 쓰고, 데이터 파일만
// GeoServer 에서 TASTEGEO 로 바로 보낸다(/api/migration/files). GeoServer 에는 쓰지 않는다.

const STEPS = [k('연결 선택'), k('점검'), k('데이터'), k('설정'), k('확인')];
const WORKSPACE = /^[^/\\?#:]{1,160}$/;

async function errorOf(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.trim().slice(0, 300) || `HTTP ${response.status}`; }
}
const textOf = (error: unknown) => (error instanceof Error ? error.message : String(error));

async function importRequest<T>(serverId: string, bundle: CatalogBundle, dryRun: boolean): Promise<T> {
  const response = await fetch(`/api/bundle/import${dryRun ? '?dryRun=true' : ''}`, {
    method: 'POST', cache: 'no-store', headers: { 'content-type': 'application/json', ...connectionHeaders(serverId) },
    body: JSON.stringify({ server: serverId, bundle, options: { conflict: 'skip', stores: {} } }),
  });
  if (!response.ok) throw new Error(await errorOf(response));
  return response.json() as Promise<T>;
}

type StoreRow = { key: string; category: 'datastore' | 'coveragestore'; store: BundleDataStore | BundleCoverageStore };
const storeRows = (bundle: CatalogBundle): StoreRow[] => [
  ...bundle.dataStores.map((store) => ({ key: storeKeyOf('datastore', store.workspace, store.name), category: 'datastore' as const, store })),
  ...bundle.coverageStores.map((store) => ({ key: storeKeyOf('coveragestore', store.workspace, store.name), category: 'coveragestore' as const, store })),
];

export function MigrationWizard() {
  const t = useT();
  const { servers } = useServers();
  const geoservers = servers.filter((one) => one.kind === 'geoserver');
  const targets = servers.filter((one) => one.kind === 'tastegeo');
  // 탐색기에서 GeoServer 마디를 TASTEGEO 연결에 끌어 놓으면 주소에 출발 · 대상 · 범위가 실려 온다(server-explorer.tsx).
  // 연결 줄 · 워크스페이스는 workspace(빈 값 = 서버 전체), 그보다 좁은 마디(저장소 · 레이어 · 스타일 …)는 트리 경로 path 로 온다.
  const query = useSearchParams();
  const [scopePath, setScopePath] = useTabState('migration.path', query.get('path') ?? '');
  const narrow = scopePath ? bundleRootOfPath(scopePath) : null;
  const [pickedSource, setSource] = useTabState('migration.source', query.get('source') ?? '');
  const [pickedTarget, setTarget] = useTabState('migration.target', query.get('target') ?? '');
  const source = geoservers.some((one) => one.id === pickedSource) ? pickedSource : geoservers[0]?.id ?? '';
  const target = targets.some((one) => one.id === pickedTarget) ? pickedTarget : targets[0]?.id ?? '';
  const [workspace, setWorkspace] = useTabState('migration.workspace', query.get('workspace') ?? '');
  const [workspaces, setWorkspaces] = useState<string[]>([]);
  const [report, setReport] = useTabState<RestMigrationReport | null>('migration.restReport', null);
  // 설정 묶음은 클 수 있어 탭에 남기지 않는다 — 화면을 새로 열면 점검부터 다시 한다.
  const [bundle, setBundle] = useState<CatalogBundle | null>(null);
  const [step, setStep] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!source) return;
    let alive = true;
    fetch(`/api/compare/layers?server=${encodeURIComponent(source)}`, { cache: 'no-store' })
      .then((response) => (response.ok ? response.json() : { layers: [] }))
      .then((body: { layers?: string[] }) => { if (alive) setWorkspaces([...new Set((body.layers ?? []).map((one) => one.split(':')[0]).filter(Boolean))].sort()); })
      .catch(() => { if (alive) setWorkspaces([]); });
    return () => { alive = false; };
  }, [source]);

  const reset = () => { setBundle(null); setReport(null); setStep(0); setError(null); };
  const check = async () => {
    const scope = workspace.trim();
    if (!narrow && scope && !WORKSPACE.test(scope)) { setError(k('워크스페이스 이름이 올바르지 않습니다.')); return; }
    setBusy(true); setError(null); setBundle(null); setReport(null);
    try {
      const [response, exported] = await Promise.all([
        fetch(`/api/migration/rest?server=${encodeURIComponent(source)}`, { cache: 'no-store' }),
        fetchBundle(source, narrow ?? (scope ? { kind: 'workspace', workspace: scope } : { kind: 'server' })),
      ]);
      if (!response.ok) throw new Error(await errorOf(response));
      const full = await response.json() as RestMigrationReport;
      // 좁은 범위는 묶음에 담긴 저장소 · 그룹 · 스타일만 보고에 남긴다(보고 항목 이름은 「워크스페이스:이름」, 전역은 「이름」).
      const named = (one: { workspace: string | null; name: string }) => (one.workspace ? `${one.workspace}:${one.name}` : one.name);
      const inBundle = new Set([...exported.dataStores, ...exported.coverageStores, ...exported.layerGroups, ...exported.styles].map(named));
      const counts = { workspaces: exported.workspaces.length, layers: exported.layers.length };
      setReport(narrow ? { ...full, counts, items: full.items.filter((item) => inBundle.has(item.name)) }
        : scope ? { ...full, counts, items: full.items.filter((item) => item.name.startsWith(`${scope}:`)) } : full);
      setBundle(exported); setStep(1);
    } catch (caught) { setError(textOf(caught)); }
    finally { setBusy(false); }
  };

  const name = (id: string) => servers.find((one) => one.id === id)?.name ?? id;
  return (
    <Section title={t('전환 마법사')} aside={bundle ? `${name(source)} → ${name(target)}` : t('GeoServer 에는 쓰지 않습니다')}>
      <div className="flex flex-col gap-4">
        <ol aria-label={t('전환 단계')} className="m-0 flex list-none flex-wrap gap-1 p-0 text-sm">
          {STEPS.map((label, index) => (
            <li key={label}>
              <button type="button" onClick={() => setStep(index)} disabled={busy || (index > 0 && !bundle)} aria-current={step === index ? 'step' : undefined}
                className={`flex items-center gap-2 rounded-md border px-3 py-1.5 disabled:opacity-50 ${step === index ? 'border-accent font-semibold text-accent' : 'border-line'}`}>
                <span className="tabular-nums">{index + 1}</span>{t(label)}
              </button>
            </li>
          ))}
        </ol>
        {error ? <Notice tone="danger" onClose={() => setError(null)}>{t(error)}</Notice> : null}

        {step === 0 ? (
          geoservers.length === 0 || targets.length === 0 ? (
            <EmptyState>{geoservers.length === 0 ? t('GeoServer 연결이 없습니다. 연결 관리에서 더하세요.') : t('TASTEGEO 연결이 없습니다. 연결 관리에서 더하세요.')}</EmptyState>
          ) : (
            <>
              <div className="grid items-end gap-3 md:grid-cols-3">
                <label className={labelClass}>{t('원본 GeoServer')}
                  <select value={source} disabled={busy} onChange={(event) => { setSource(event.target.value); reset(); }} className={inputClass}>{geoservers.map((one) => <option key={one.id} value={one.id}>{one.name}</option>)}</select>
                </label>
                <label className={labelClass}>{t('대상 TASTEGEO')}
                  <select value={target} disabled={busy} onChange={(event) => { setTarget(event.target.value); reset(); }} className={inputClass}>{targets.map((one) => <option key={one.id} value={one.id}>{one.name}</option>)}</select>
                </label>
                {narrow ? (
                  <div className={labelClass}>{t('옮길 범위')}
                    <div className="flex items-center gap-2">
                      <span className={`${inputClass} flex-1 break-all font-mono`} data-testid="migration-scope">{bundleRootLabel(narrow)}</span>
                      <button type="button" disabled={busy} onClick={() => { setScopePath(''); reset(); }} className={buttonClass}>{t('범위 지우기')}</button>
                    </div>
                  </div>
                ) : (
                  <label className={labelClass}>{t('범위(워크스페이스, 비우면 서버 전체)')}
                    <input value={workspace} disabled={busy} onChange={(event) => { setWorkspace(event.target.value); reset(); }} list="migration-workspaces" placeholder={t('서버 전체')} className={`${inputClass} font-mono`} />
                    <datalist id="migration-workspaces">{workspaces.map((one) => <option key={one} value={one} />)}</datalist>
                  </label>
                )}
              </div>
              <div className="flex items-center gap-3">
                <button type="button" onClick={() => void check()} disabled={busy || !source || !target} className={primaryButtonClass}>
                  {busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <ClipboardCheck size={14} aria-hidden="true" />}{busy ? t('읽는 중…') : t('점검 시작')}
                </button>
                <span className="text-xs text-muted">{t('두 서버에 아무것도 쓰지 않고 읽기만 합니다. 저장소가 많으면 몇십 초 걸립니다.')}</span>
              </div>
            </>
          )
        ) : null}

        {step === 1 && bundle ? (
          <>
            {report ? <MigrationReport report={report} /> : null}
            {bundle.warnings.length ? <Notice tone="warning" title={t('읽지 못한 것')}>{bundle.warnings.slice(0, 8).join(' · ')}</Notice> : null}
            <p className="text-sm text-muted">{t('옮길 설정은 {0}개입니다.', bundleSize(bundle))}</p>
          </>
        ) : null}
        {step === 2 && bundle ? <DataStep source={source} target={target} bundle={bundle} running={busy} setRunning={setBusy} /> : null}
        {step === 3 && bundle ? <SettingsStep target={target} bundle={bundle} label={name(source)} onDone={() => setStep(4)} /> : null}
        {step === 4 && bundle ? <VerifyStep source={source} target={target} layers={bundle.layers.map((one) => `${one.workspace}:${one.name}`)} /> : null}

        {step > 0 ? (
          <div className="flex justify-between border-t border-line pt-3">
            <button type="button" onClick={() => setStep(step - 1)} disabled={busy} className={buttonClass}><ArrowLeft size={14} aria-hidden="true" />{t('이전')}</button>
            {step < STEPS.length - 1 ? <button type="button" onClick={() => setStep(step + 1)} disabled={busy} className={primaryButtonClass}>{t('다음')}<ArrowRight size={14} aria-hidden="true" /></button> : null}
          </div>
        ) : null}
      </div>
    </Section>
  );
}

type Progress = { state: 'running' | 'done' | 'failed'; message?: string; bytes?: number };

/** 저장소 하나의 파일을 옮긴다 — 답의 줄마다 진행량, 마지막 줄에 결과. */
async function transferStore(request: { server: string; target: string; category: string; workspace: string; store: string }, onBytes: (bytes: number) => void): Promise<void> {
  const response = await fetch('/api/migration/files', { method: 'POST', cache: 'no-store', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ ...request, targetVersion: connectionVersionOf(request.target) }) });
  if (!response.ok) throw new Error(await errorOf(response));
  const reader = response.body!.pipeThrough(new TextDecoderStream()).getReader();
  let rest = '';
  for (;;) {
    const { done, value } = await reader.read();
    if (done) throw new Error(k('파일을 옮기는 중에 연결이 끊겼습니다.'));
    const lines = (rest + value).split('\n');
    rest = lines.pop() ?? '';
    for (const line of lines) {
      const message = JSON.parse(line) as { bytes?: number; done?: true; error?: string };
      if (message.error !== undefined) throw new Error(message.error);
      if (message.done) return;
      if (message.bytes !== undefined) onBytes(message.bytes);
    }
  }
}

/** 데이터 — 파일 저장소를 옮기고, PostGIS 는 서버 환경 변수를 안내한다. */
function DataStep({ source, target, bundle, running, setRunning }: { source: string; target: string; bundle: CatalogBundle; running: boolean; setRunning: (running: boolean) => void }) {
  const t = useT();
  const [present, setPresent] = useState<Set<string> | null>(null);
  const [skipped, setSkipped] = useState<Set<string>>(new Set());
  const [progress, setProgress] = useState<Record<string, Progress>>({});
  const [error, setError] = useState<string | null>(null);
  const rows = storeRows(bundle);
  const { secrets } = suggestSecrets(bundle.dataStores, `<${t('비밀번호')}>`);

  // 대상에 이미 있는 저장소 — 미리 보기(읽기만)의 「건너뜀」.
  useEffect(() => {
    let alive = true;
    const stores = { ...emptyBundle(bundle.source, bundle.root), dataStores: bundle.dataStores, coverageStores: bundle.coverageStores };
    importRequest<{ plan: PlanItem[] }>(target, stores, true)
      .then(({ plan }) => { if (alive) setPresent(new Set(plan.filter((one) => one.action === 'skip' && one.storeKey).map((one) => one.storeKey!))); })
      .catch((caught: unknown) => { if (alive) setError(textOf(caught)); });
    return () => { alive = false; };
  }, [target, bundle]);

  const movable = rows.filter((row) => !('reason' in transferFile(row.store)) && present && !present.has(row.key));
  const chosen = movable.filter((row) => !skipped.has(row.key) && progress[row.key]?.state !== 'done');

  const run = async () => {
    setRunning(true); setError(null);
    try {
      const names = new Set(chosen.map((row) => row.store.workspace));
      const { results } = await importRequest<{ results: ApplyResult[] }>(target, { ...emptyBundle(bundle.source, bundle.root), workspaces: bundle.workspaces.filter((one) => names.has(one.name)) }, false);
      const failed = results.find((one) => !one.ok);
      if (failed) throw new Error(`${failed.key}: ${failed.message ?? failed.status}`);
      for (const { key, category, store } of chosen) {
        setProgress((before) => ({ ...before, [key]: { state: 'running' } }));
        try {
          await transferStore({ server: source, target, category, workspace: store.workspace, store: store.name }, (bytes) => setProgress((before) => ({ ...before, [key]: { state: 'running', bytes } })));
          setProgress((before) => ({ ...before, [key]: { state: 'done' } }));
        } catch (caught) { setProgress((before) => ({ ...before, [key]: { state: 'failed', message: textOf(caught) } })); }
      }
    } catch (caught) { setError(textOf(caught)); }
    finally { setRunning(false); }
  };

  const toggle = (key: string) => setSkipped((before) => { const next = new Set(before); if (!next.delete(key)) next.add(key); return next; });
  return (
    <div className="flex flex-col gap-4">
      <p className="text-sm leading-relaxed text-muted">{t('GeoServer 의 data_dir 안에 있는 Shapefile · GeoPackage · GeoTIFF · ArcGrid · WorldImage · ImageMosaic 파일을 TASTEGEO 로 보내 저장소로 만듭니다. 파일을 이미 직접 복사했다면 건너뛰고 다음 단계로 가세요.')}</p>
      {error ? <Notice tone="danger" onClose={() => setError(null)}>{t(error)}</Notice> : null}
      {rows.length === 0 ? <EmptyState>{t('옮길 저장소가 없습니다.')}</EmptyState> : (
        <TableWrap label={t('데이터 저장소')}>
          <thead><tr><Th className="w-8">{t('선택')}</Th><Th>{t('이름')}</Th><Th>{t('형식')}</Th><Th>{t('상태')}</Th></tr></thead>
          <tbody>
            {rows.map(({ key, store }) => {
              const file = transferFile(store);
              const state = progress[key];
              const can = movable.some((row) => row.key === key) && state?.state !== 'done';
              return (
                <tr key={key}>
                  <Td label={t('선택')}><input type="checkbox" aria-label={t('{0} 고르기', `${store.workspace}:${store.name}`)} disabled={!can || running} checked={can && !skipped.has(key)} onChange={() => toggle(key)} /></Td>
                  <Td label={t('이름')} className="break-all font-mono text-xs">{store.workspace}:{store.name}</Td>
                  <Td label={t('형식')} className="font-mono text-xs">{store.type}</Td>
                  <Td label={t('상태')} className="text-xs leading-relaxed">
                    {state?.state === 'running' ? <span className="inline-flex items-center gap-1 text-accent"><LoaderCircle size={13} className="animate-spin" aria-hidden="true" />{state.bytes ? t('옮기는 중… {0} MB', (state.bytes / 1024 / 1024).toFixed(1)) : t('옮기는 중…')}</span>
                      : state?.state === 'done' ? <span className="inline-flex items-center gap-1 text-[var(--ok)]"><Check size={13} aria-hidden="true" />{t('옮겼습니다.')}</span>
                        : state?.state === 'failed' ? <span className="text-danger">{t(state.message ?? '')}</span>
                          : present?.has(key) ? t('대상에 이미 있습니다.')
                            : 'kind' in store && store.kind === 'postgis' ? t('데이터는 그대로 두고 접속 정보만 설정합니다.')
                              : 'reason' in file ? t(file.reason) : present ? <span className="font-mono">{file.path}</span> : t('확인 중…')}
                  </Td>
                </tr>
              );
            })}
          </tbody>
        </TableWrap>
      )}
      {movable.length ? (
        <button type="button" onClick={() => void run()} disabled={running || !chosen.length} className={`${primaryButtonClass} self-start`}>
          {running ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <Upload size={14} aria-hidden="true" />}{t('고른 {0}개 옮기기', chosen.length)}
        </button>
      ) : null}
      {secrets.length ? (
        <Notice tone="accent" title={t('PostGIS 접속 정보')}>
          <p>{t('TASTEGEO 서버의 환경(server.env)에 아래 줄을 넣고 비밀번호를 채운 뒤 서버를 다시 시작하세요. 비밀번호는 옮기지 않습니다.')}</p>
          <pre className="mt-2 overflow-x-auto whitespace-pre-wrap break-all rounded border border-line p-2 font-mono text-xs">{secrets.map((one) => one.example).join('\n')}</pre>
        </Notice>
      ) : null}
    </div>
  );
}

/** 설정 — 기존 가져오기 창을 PostGIS 비밀 참조를 채워 연다. */
function SettingsStep({ target, bundle, label, onDone }: { target: string; bundle: CatalogBundle; label: string; onDone: () => void }) {
  const t = useT();
  const open = () => openBundleImport({ serverId: target, source: { bundle, label }, workspace: null, stores: suggestSecrets(bundle.dataStores, '').settings, onDone });
  return (
    <div className="flex flex-col gap-3">
      <p className="text-sm leading-relaxed text-muted">{t('워크스페이스 · 저장소 · 레이어 · 스타일 · 레이어 그룹 · 타일 설정 · 접근 규칙을 옮깁니다. 적용 전에 항목마다 할 일을 보이며, 적용한 뒤에도 되돌릴 수 있습니다.')}</p>
      <p className="text-sm leading-relaxed text-muted">{t('데이터 단계에서 파일로 만든 저장소는 되돌리기에 들어가지 않습니다. 필요하면 카탈로그에서 지우세요.')}</p>
      <button type="button" onClick={open} className={`${primaryButtonClass} self-start`}>{t('옮길 설정 확인…')}</button>
    </div>
  );
}

const VERIFY_LABEL: Record<VerifyState, string> = { same: k('같음'), different: k('다름'), missing: k('대상에 없음'), unknown: k('확인하지 못함') };
const VERIFY_TONE: Record<VerifyState, BadgeTone> = { same: 'ok', different: 'danger', missing: 'danger', unknown: 'warning' };
type Verified = { layer: string; state: VerifyState; hits: [number | null, number | null]; detail: string[] };

/** 확인 — 레이어마다 두 서버의 존재 · 피처 수 · 경위도 범위를 비교한다(읽기만). */
function VerifyStep({ source, target, layers }: { source: string; target: string; layers: string[] }) {
  const t = useT();
  const [results, setResults] = useState<Verified[]>([]);
  const [running, setRunning] = useState(false);

  const run = async () => {
    setRunning(true); setResults([]);
    const read = async (server: string, layer: string): Promise<CompareSide> => {
      const response = await fetch(`/api/compare/layer?server=${encodeURIComponent(server)}&layer=${encodeURIComponent(layer)}`, { cache: 'no-store' });
      if (!response.ok) throw new Error(await errorOf(response));
      return response.json() as Promise<CompareSide>;
    };
    let next = 0;
    await Promise.all(Array.from({ length: Math.min(4, layers.length) }, async () => {
      while (next < layers.length) {
        const layer = layers[next++];
        let result: Verified;
        try {
          const [left, right] = await Promise.all([read(source, layer), read(target, layer)]);
          result = { layer, hits: [left.hits, right.hits], ...verifyLayer(left, right) };
        } catch (caught) { result = { layer, hits: [null, null], state: 'unknown', detail: [textOf(caught)] }; }
        setResults((before) => [...before, result]);
      }
    }));
    setRunning(false);
  };

  const rank: VerifyState[] = ['missing', 'different', 'unknown', 'same'];
  const shown = [...results].sort((a, b) => rank.indexOf(a.state) - rank.indexOf(b.state) || a.layer.localeCompare(b.layer));
  const same = results.filter((one) => one.state === 'same').length;
  return (
    <div className="flex flex-col gap-3">
      <p className="text-sm leading-relaxed text-muted">{t('레이어가 대상에 있는지, 피처 수와 경위도 범위가 같은지 비교합니다. 그려진 지도는 서버 비교에서 나란히 확인하세요.')}</p>
      <div className="flex flex-wrap items-center gap-3">
        <button type="button" onClick={() => void run()} disabled={running || !layers.length} className={primaryButtonClass}>
          {running ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <ClipboardCheck size={14} aria-hidden="true" />}{t('레이어 {0}개 확인', layers.length)}
        </button>
        {results.length ? <span role="status" className="text-sm">{t('{0}/{1} 확인 · 같음 {2}', results.length, layers.length, same)}</span> : null}
        <Link href="/admin/servers/compare" className="text-[13px] font-semibold text-accent">{t('서버 비교 열기')}</Link>
      </div>
      {!running && results.length === layers.length && results.length > 0 && same === results.length ? (
        <Notice tone="ok" title={t('모든 레이어가 같습니다')}>{t('클라이언트의 서비스 주소를 TASTEGEO 로 바꾸기 전에 자주 쓰는 지도를 서버 비교에서 한 번 더 확인하세요.')}</Notice>
      ) : null}
      {shown.length ? (
        <TableWrap label={t('레이어 확인 결과')}>
          <thead><tr><Th>{t('상태')}</Th><Th>{t('이름')}</Th><Th className="text-right">{t('피처 수(원본 → 대상)')}</Th><Th>{t('내용')}</Th></tr></thead>
          <tbody>
            {shown.map((one) => (
              <tr key={one.layer}>
                <Td label={t('상태')}><Badge tone={VERIFY_TONE[one.state]}>{t(VERIFY_LABEL[one.state])}</Badge></Td>
                <Td label={t('이름')} className="break-all font-mono text-xs">{one.layer}</Td>
                <Td label={t('피처 수(원본 → 대상)')} className="text-right tabular-nums">{one.hits[0] ?? '–'} → {one.hits[1] ?? '–'}</Td>
                <Td label={t('내용')} className="text-xs leading-relaxed">{one.detail.map((line) => t(line)).join(' · ')}</Td>
              </tr>
            ))}
          </tbody>
        </TableWrap>
      ) : null}
    </div>
  );
}
