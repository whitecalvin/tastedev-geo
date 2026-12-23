'use client';

import Link from 'next/link';
import { useEffect, useMemo, useState } from 'react';
import { useSearchParams } from 'next/navigation';
import { ArrowLeft, ArrowRight, Check, ChevronRight, CircleAlert, Database, File, FileBox, Folder, FolderOpen, Image as ImageIcon, LoaderCircle, Plus, Trash2 } from 'lucide-react';
import type { ApiErrorBody, NamedResource } from '@/lib/tastegeo/types';
import { catalogHref } from '@/lib/servers/catalog-links';
import {
  EMPTY_POSTGIS, STORE_CHOICES, initialPublishItems, publishProblems, publishRequest, stem, storeProblems, storeRequest, suggestName, publicCogUrl,
  type DirectoryEntry, type PublishItem, type StoreChoice, type WizardInput,
} from '@/lib/tastegeo/store-wizard';
import { PageHeader } from '@/components/ui/page-header';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { buttonClass, codeAreaClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { activeServer, useServers } from '@/components/servers/server-store';
import { refreshServerTree } from '@/components/servers/server-explorer';
import { useT } from '@/lib/i18n/client';
import { k } from '@/lib/i18n/format';
import { useTabState } from '@/lib/tab-state';
import {useEditSession} from '@/components/edit-session';

/**
 * 저장소 마법사 — JSON 을 쓰지 않고 데이터스토어 · 커버리지스토어를 만들고 레이어를 게시한다(관리 화면 고도화 1단계).
 *   1 종류 · 워크스페이스 → 2 연결(PostGIS 정보, 또는 데이터 폴더에서 파일 · 폴더 고르기) → 3 이름 → 4 게시할 레이어 → 5 확인 · 만들기
 * 만들기는 카탈로그 API(/api/tastegeo/catalog/<자원>)를 차례로 부른다 — 저장소가 실패하면 멈추고, 레이어는 하나씩 결과를 보인다.
 * 문서 꼴(TASTEGEO · GeoServer)과 검사는 lib/tastegeo/store-wizard.ts.
 */

const STEPS = [k('종류'), k('연결'), k('이름'), k('게시'), k('만들기')] as const;
const ICONS: Record<StoreChoice, typeof Database> = { postgis: Database, geopackage: FileBox, shapefile: Folder, geotiff: ImageIcon };

type RunState = { label: string; state: 'waiting' | 'running' | 'done' | 'failed'; message?: string };

async function post(resource: string, scope: { workspace: string; store?: string }, payload: unknown): Promise<string | null> {
  const query = new URLSearchParams({ workspace: scope.workspace });
  if (scope.store) query.set('store', scope.store);
  const response = await fetch(`/api/tastegeo/catalog/${resource}?${query}`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ payload }) });
  if (response.ok) return null;
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.trim().slice(0, 300) || `HTTP ${response.status}`; }
}

export function StoreWizard() {
  const t = useT();
  const params = useSearchParams();
  const servers = useServers();
  const server = activeServer(servers);
  const serverKind = server?.kind ?? 'tastegeo';

  // 단계 · 입력 · 게시할 레이어 · 만들기 결과는 탭에 남는다. 비밀번호는 남기지 않는다(이 화면에만 둔다).
  const [step, setStep] = useTabState('storeWizard.step', 0);
  const [workspaces, setWorkspaces] = useState<NamedResource[] | null>(null);
  const [saved, setSaved] = useTabState<WizardInput>('storeWizard.input', {
    serverKind, choice: params.get('kind') === 'raster' ? 'geotiff' : 'shapefile', workspace: params.get('workspace') ?? '', storeName: '', path: '', postgis: EMPTY_POSTGIS,
  });
  const [password, setPassword] = useState('');
  const {owner}=useEditSession();
  const cogScope=JSON.stringify([owner,server?.id,saved.path]);
  const [cogDraft,setCogDraft]=useState<{scope:string;value:string}|null>(null);
  const cogUrl=cogDraft?.scope===cogScope?cogDraft.value:(publicCogUrl(saved.path)??'');
  const input = useMemo<WizardInput>(() => ({ ...saved, postgis: { ...saved.postgis, password } }), [saved, password]);
  const [shapefiles, setShapefiles] = useTabState<string[]>('storeWizard.shapefiles', []);
  const [items, setItems] = useTabState<Array<PublishItem & { include: boolean }>>('storeWizard.items', []);
  const [problems, setProblems] = useState<string[]>([]);
  const [run, setRun] = useTabState<RunState[] | null>('storeWizard.run', null);
  const [running, setRunning] = useState(false);

  useEffect(() => {
    fetch('/api/tastegeo/workspaces', { cache: 'no-store' })
      .then((response) => (response.ok ? response.json() as Promise<NamedResource[]> : Promise.resolve([])))
      .then((list) => { setWorkspaces(list); setSaved((current) => (current.workspace || !list[0] ? current : { ...current, workspace: list[0].name })); })
      .catch(() => setWorkspaces([]));
  }, [setSaved]);

  const full = { ...input, serverKind };
  const choice = STORE_CHOICES.find((one) => one.id === input.choice)!;
  const set = (patch: Partial<WizardInput>) => {
    // 비밀번호는 탭 상태에서 빼고 이 화면의 상태로만 둔다.
    if (patch.postgis) { setPassword(patch.postgis.password); patch = { ...patch, postgis: { ...patch.postgis, password: '' } }; }
    setSaved((current) => ({ ...current, ...patch })); setProblems([]);
  };

  const next = () => {
    if (step === 0 && !input.workspace) { setProblems([t('워크스페이스를 고르세요. 없으면 워크스페이스부터 만드세요.')]); return; }
    if (step === 1) {
      const found = storeProblems({ ...full, storeName: full.storeName || 'store' });
      if (found.length) { setProblems(found); return; }
      if (!input.storeName) set({ storeName: suggestName(input.choice === 'postgis' ? `${input.postgis.schema || 'postgis'}` : stem(input.path)) });
    }
    if (step === 2) {
      const found = storeProblems(full);
      if (found.length) { setProblems(found); return; }
      if (items.length === 0) setItems(initialPublishItems(input.choice, input.path, shapefiles).map((one) => ({ ...one, include: input.choice !== 'postgis' && input.choice !== 'geopackage' })));
    }
    if (step === 3) {
      const found = publishProblems(items.filter((one) => one.include));
      if (found.length) { setProblems(found); return; }
    }
    setProblems([]);
    setStep((current) => Math.min(current + 1, STEPS.length - 1));
  };
  const back = () => { setProblems([]); setStep((current) => Math.max(current - 1, 0)); };

  let store: ReturnType<typeof storeRequest> | null = null;
  try { store = storeRequest(full); } catch { store = null; }
  const publishing = items.filter((one) => one.include);

  const create = async () => {
    if (!store) return;
    setRunning(true);
    const plan: RunState[] = [{ label: t('저장소 {0} 만들기', input.storeName), state: 'waiting' }, ...publishing.map((one) => ({ label: t('레이어 {0} 게시', one.name), state: 'waiting' as const }))];
    const update = (index: number, patch: Partial<RunState>) => { plan[index] = { ...plan[index], ...patch }; setRun([...plan]); };
    setRun([...plan]);
    update(0, { state: 'running' });
    const storeError = await post(store.resource, { workspace: input.workspace }, store.payload);
    if (storeError) {
      update(0, { state: 'failed', message: storeError });
      for (let index = 1; index < plan.length; index += 1) update(index, { state: 'failed', message: t('저장소를 만들지 못해 건너뜀') });
      setRunning(false);
      return;
    }
    update(0, { state: 'done' });
    for (const [offset, item] of publishing.entries()) {
      const index = offset + 1;
      update(index, { state: 'running' });
      const request = publishRequest(input.choice, item);
      const error = await post(request.resource, { workspace: input.workspace, store: input.storeName.trim() }, request.payload);
      update(index, error ? { state: 'failed', message: error } : { state: 'done' });
    }
    if (server) refreshServerTree(server.id);
    setRunning(false);
  };

  const finished = run !== null && !running;
  const failed = run?.some((one) => one.state === 'failed') ?? false;
  const storeResource = choice.raster ? 'coverage-stores' : 'datastores';

  return (
    <div className="flex flex-col gap-6">
      <PageHeader eyebrow={t('카탈로그')} title={t('저장소 마법사')} description={t('JSON 없이 저장소를 만들고 레이어를 게시합니다 — {0}.', server ? `${server.name}(${serverKind === 'geoserver' ? 'GeoServer' : 'TASTEGEO'})` : t('연결을 먼저 고르세요'))}>
        <Link href="/admin/catalog/publish" className={buttonClass}>{t('레이어 발행 마법사 · 중단 복구')}</Link>
        <Link href={catalogHref(storeResource, { workspace: input.workspace || undefined })} className={buttonClass}>{t('JSON 으로 등록')}</Link>
      </PageHeader>

      <ol className="m-0 flex list-none flex-wrap gap-1 p-0 text-[12.5px]" aria-label={t('단계')}>
        {STEPS.map((label, index) => (
          <li key={label} aria-current={index === step ? 'step' : undefined} className={`flex items-center gap-1.5 rounded-full border px-3 py-1 ${index === step ? 'border-accent text-accent' : index < step ? 'border-line text-ink' : 'border-line text-muted'}`}>
            <span className="grid size-5 place-items-center rounded-full bg-[var(--bg-row)] text-[11px]">{index < step ? <Check size={11} aria-hidden="true" /> : index + 1}</span>{t(label)}
          </li>
        ))}
      </ol>

      {problems.length ? (
        <Notice tone="danger" title={t('확인해 주세요')}>
          <ul className="m-0 list-disc pl-5">{problems.map((one) => <li key={one}>{one}</li>)}</ul>
        </Notice>
      ) : null}

      {step === 0 ? (
        <Section title={t('무엇을 연결하나요')} description={t('저장소 종류와 넣을 워크스페이스를 고릅니다.')}>
          <div className="grid gap-2 sm:grid-cols-2">
            {STORE_CHOICES.map((one) => {
              const Icon = ICONS[one.id];
              const chosen = input.choice === one.id;
              return (
                <button key={one.id} type="button" aria-pressed={chosen} onClick={() => { set({ choice: one.id, path: '', storeName: '' }); setItems([]); setShapefiles([]); }}
                  className={`flex items-center gap-3 rounded-md border px-4 py-3 text-left ${chosen ? 'border-accent bg-[var(--bg-chosen)]' : 'border-line hover:border-muted'}`}>
                  <Icon size={20} aria-hidden="true" className={chosen ? 'text-accent' : 'text-muted'} />
                  <span><span className="block font-semibold">{t(one.label)}</span><span className="block text-xs text-muted">{t(one.description)}{one.raster ? t(' — 커버리지스토어') : t(' — 데이터스토어')}</span></span>
                </button>
              );
            })}
          </div>
          <label className={`${labelClass} mt-4 max-w-sm`}>{t('워크스페이스')}<select value={input.workspace} onChange={(event) => set({ workspace: event.target.value })} className={inputClass}>
              <option value="">{workspaces === null ? t('불러오는 중…') : workspaces.length ? t('고르세요') : t('워크스페이스가 없습니다')}</option>
              {(workspaces ?? []).map((one) => <option key={one.name} value={one.name}>{one.name}</option>)}
            </select>
          </label>
        </Section>
      ) : null}

      {step === 1 ? (
        input.choice === 'postgis' ? (
          <Section title={t('PostGIS 연결')} description={serverKind === 'tastegeo'
            ? t('TASTEGEO 는 연결 정보를 카탈로그에 적지 않습니다. 서버 환경 파일(server.env)에 연결 문자열을 넣고, 여기에는 그 환경 변수 이름만 적습니다.')
            : t('GeoServer 저장소에 그대로 저장되는 연결 정보입니다.')}>
            {serverKind === 'tastegeo' ? (
              <div className="grid gap-4 sm:grid-cols-2">
                <label className={labelClass}>{t('환경 변수 이름')}<input value={input.postgis.variable} onChange={(event) => set({ postgis: { ...input.postgis, variable: event.target.value.toUpperCase() } })} className={`${inputClass} font-mono`} /></label>
                <label className={labelClass}>{t('스키마')}<input value={input.postgis.schema} onChange={(event) => set({ postgis: { ...input.postgis, schema: event.target.value } })} className={inputClass} /></label>
                <p className="text-xs text-muted sm:col-span-2">{t('server.env 에')} <code className="font-mono">{input.postgis.variable || 'POSTGIS_URL'}{t('=postgresql://&lt;계정&gt;:&lt;비밀번호&gt;@&lt;호스트&gt;:5432/&lt;DB&gt;')}</code> {t('를 넣고 서버를 다시 시작해야 연결됩니다.')}</p>
              </div>
            ) : (
              <div className="grid gap-4 sm:grid-cols-2">
                <label className={labelClass}>{t('호스트')}<input value={input.postgis.host} onChange={(event) => set({ postgis: { ...input.postgis, host: event.target.value } })} className={inputClass} /></label>
                <label className={labelClass}>{t('포트')}<input value={input.postgis.port} onChange={(event) => set({ postgis: { ...input.postgis, port: event.target.value } })} inputMode="numeric" className={inputClass} /></label>
                <label className={labelClass}>{t('데이터베이스')}<input value={input.postgis.database} onChange={(event) => set({ postgis: { ...input.postgis, database: event.target.value } })} className={inputClass} /></label>
                <label className={labelClass}>{t('스키마')}<input value={input.postgis.schema} onChange={(event) => set({ postgis: { ...input.postgis, schema: event.target.value } })} className={inputClass} /></label>
                <label className={labelClass}>{t('계정')}<input value={input.postgis.user} onChange={(event) => set({ postgis: { ...input.postgis, user: event.target.value } })} autoComplete="off" className={inputClass} /></label>
                <label className={labelClass}>{t('비밀번호')}<input type="password" value={input.postgis.password} onChange={(event) => set({ postgis: { ...input.postgis, password: event.target.value } })} autoComplete="new-password" className={inputClass} /></label>
              </div>
            )}
            <label className="mt-4 flex items-center gap-2 text-sm"><input type="checkbox" checked={input.postgis.exposePrimaryKeys === true} onChange={(event) => set({ postgis: { ...input.postgis, exposePrimaryKeys: event.target.checked } })} />{t('기본키를 속성으로 표시')}</label>
          </Section>
        ) : (
          <Section title={input.choice === 'shapefile' ? t('폴더 고르기') : t('파일 고르기')} description={t('서버의 데이터 폴더 안에서 고릅니다. 내 컴퓨터의 파일은 「데이터 올리기」에서 올립니다.')}>
            {input.choice === 'geotiff' && serverKind === 'tastegeo' && <div className="grid gap-3">
              <label className={labelClass}>COG URL<input value={cogUrl} onChange={(event) => {const value=event.target.value;const path=publicCogUrl(value)??'';setCogDraft({scope:JSON.stringify([owner,server?.id,path]),value});set({path});}} onBlur={()=>{if(cogUrl&&!publicCogUrl(cogUrl)){setProblems([t('요청이 올바르지 않습니다.')]);setCogDraft(null);}}} placeholder="https://example.com/coverage.tif" autoComplete="off" spellCheck={false} className={inputClass} /></label>
              <label className={labelClass}>{t('환경 변수 이름')}<input value={input.cogCredentialReference??''} onChange={(event)=>{if(/^[A-Z0-9_]{0,128}$/.test(event.target.value))set({cogCredentialReference:event.target.value});}} placeholder="COG_AUTH" autoComplete="off" spellCheck={false} className={inputClass} /></label>
            </div>}
            <FilePicker
              choice={input.choice}
              extensions={choice.extensions}
              selected={input.path}
              onPick={(path, shp) => { set({ path, storeName: '' }); setShapefiles(shp); setItems([]); }}
            />
            {input.choice === 'shapefile' ? (
              <div className="mt-4 grid gap-4 sm:grid-cols-2">
                <label className={labelClass}>{t('Shapefile 문자셋')}
                  <select aria-label={t('Shapefile 문자셋')} value={input.shapefileCharset ?? ''} onChange={(event) => set({ shapefileCharset: event.target.value })} className={inputClass}>
                    <option value="">{t('CPG 사용 · 없으면 ISO-8859-1')}</option>
                    {['UTF-8', 'ISO-8859-1', 'Windows-1252', 'EUC-KR'].map((encoding) => <option key={encoding} value={encoding}>{encoding}</option>)}
                  </select>
                  <span className="text-xs font-normal text-muted">{t('직접 고른 문자셋은 CPG보다 우선합니다.')}</span>
                </label>
                <label className={labelClass}>{t('Shapefile 시간대')}
                  <input aria-label={t('Shapefile 시간대')} value={input.shapefileTimezone ?? ''} maxLength={128} placeholder="Asia/Seoul" spellCheck={false} autoComplete="off" onChange={(event) => set({ shapefileTimezone: event.target.value })} className={inputClass} />
                  <span className="text-xs font-normal text-muted">{t('비우면 서버의 시스템 시간대를 사용합니다. 예: Asia/Seoul, UTC.')}</span>
                </label>
              </div>
            ) : null}
          </Section>
        )
      ) : null}

      {step === 2 ? (
        <Section title={t('저장소 이름')} description={t('워크스페이스 {0} 안에서 쓰는 이름입니다. 한글 · 영문 · 숫자 · _ · . · - 만 쓸 수 있습니다.', input.workspace)}>
          <label className={`${labelClass} max-w-sm`}>{t('이름')}<input value={input.storeName} onChange={(event) => set({ storeName: event.target.value })} className={`${inputClass} font-mono`} autoFocus /></label>
          <p className="mt-2 text-xs text-muted">{input.choice === 'postgis' ? t('PostGIS · 스키마 {0}', input.postgis.schema) : t('데이터 폴더 › {0}', input.path)}</p>
        </Section>
      ) : null}

      {step === 3 ? (
        <Section title={t('게시할 레이어')} description={input.choice === 'postgis' || input.choice === 'geopackage'
          ? t('게시할 표 이름을 넣습니다(서버가 표 목록을 알려 주지 않으므로 직접 넣습니다). 아무것도 고르지 않으면 저장소만 만듭니다.')
          : t('고른 것만 레이어로 게시합니다. 아무것도 고르지 않으면 저장소만 만듭니다.')}>
          <div className="flex flex-col gap-2">
            {items.length === 0 ? <p className="text-sm text-muted">{t('게시할 것이 없습니다.')}</p> : null}
            {items.map((item, index) => (
              <div key={index} className="grid items-end gap-2 sm:grid-cols-[auto_1fr_1fr_10rem_auto]">
                <label className="flex h-11 items-center gap-2 text-sm"><input type="checkbox" checked={item.include} onChange={(event) => setItems(items.map((one, at) => (at === index ? { ...one, include: event.target.checked } : one)))} />{t('게시')}</label>
                <label className={labelClass}><span className="text-xs font-normal text-muted">{t('원본 이름(표 · 파일)')}</span>
                  <input value={item.nativeName} onChange={(event) => setItems(items.map((one, at) => (at === index ? { ...one, nativeName: event.target.value, name: one.name || suggestName(event.target.value), include: true } : one)))} readOnly={input.choice === 'shapefile' || input.choice === 'geotiff'} className={`${inputClass} font-mono`} />
                </label>
                <label className={labelClass}><span className="text-xs font-normal text-muted">{t('레이어 이름')}</span>
                  <input value={item.name} onChange={(event) => setItems(items.map((one, at) => (at === index ? { ...one, name: event.target.value } : one)))} className={`${inputClass} font-mono`} />
                </label>
                <label className={labelClass}><span className="text-xs font-normal text-muted">{t('좌표계')}</span>
                  <input value={item.srs} onChange={(event) => setItems(items.map((one, at) => (at === index ? { ...one, srs: event.target.value } : one)))} list="store-wizard-srs" className={`${inputClass} font-mono`} />
                </label>
                {input.choice === 'postgis' || input.choice === 'geopackage'
                  ? <button type="button" onClick={() => setItems(items.filter((_, at) => at !== index))} className={buttonClass} aria-label={t('{0}번째 줄 지우기', index + 1)} title={t('줄 지우기')}><Trash2 size={14} /></button>
                  : <span />}
              </div>
            ))}
            {input.choice === 'postgis' || input.choice === 'geopackage' ? (
              <button type="button" onClick={() => setItems([...items, { name: '', nativeName: '', srs: 'EPSG:4326', include: true }])} className={`${buttonClass} w-fit`}><Plus size={14} aria-hidden="true" />{t('표 더하기')}</button>
            ) : null}
            <datalist id="store-wizard-srs">
              {['EPSG:4326', 'EPSG:3857', 'EPSG:5186', 'EPSG:5179', 'EPSG:5174', 'EPSG:2097'].map((code) => <option key={code} value={code} />)}
            </datalist>
          </div>
        </Section>
      ) : null}

      {step === 4 ? (
        <Section title={finished ? (failed ? t('일부를 만들지 못했습니다') : t('다 만들었습니다')) : t('확인하고 만들기')}>
          <dl className="grid grid-cols-[8rem_1fr] gap-x-4 gap-y-1.5 text-sm">
            <dt className="text-muted">{t('연결')}</dt><dd>{server?.name ?? '—'}</dd>
            <dt className="text-muted">{t('워크스페이스')}</dt><dd className="font-mono">{input.workspace}</dd>
            <dt className="text-muted">{t('저장소')}</dt><dd><span className="font-mono">{input.storeName}</span> <span className="text-muted">({t(choice.label)})</span></dd>
            <dt className="text-muted">{t('원본')}</dt><dd className="font-mono">{input.choice === 'postgis' ? (serverKind === 'tastegeo' ? `${input.postgis.variable} · ${input.postgis.schema}` : `${input.postgis.host}:${input.postgis.port}/${input.postgis.database} · ${input.postgis.schema}`) : input.path}</dd>
            <dt className="text-muted">{t('게시')}</dt><dd>{publishing.length ? publishing.map((one) => `${one.name}(${one.srs})`).join(', ') : t('없음 — 저장소만')}</dd>
          </dl>
          <details className="mt-4">
            <summary className="cursor-pointer text-xs text-muted">{t('보낼 문서 보기')}</summary>
            <pre className={`${codeAreaClass} mt-2 max-h-72 overflow-auto`}>{JSON.stringify(redact(store?.payload), null, 2)}</pre>
          </details>
          {run ? (
            <ol className="mt-4 flex list-none flex-col gap-1 p-0 text-sm">
              {run.map((one) => (
                <li key={t(one.label)} className="flex items-start gap-2">
                  {one.state === 'done' ? <Check size={15} className="mt-0.5 text-[var(--ok)]" aria-hidden="true" />
                    : one.state === 'failed' ? <CircleAlert size={15} className="mt-0.5 text-danger" aria-hidden="true" />
                      : one.state === 'running' ? <LoaderCircle size={15} className="mt-0.5 animate-spin text-muted" aria-hidden="true" />
                        : <span className="mt-0.5 size-[15px]" aria-hidden="true" />}
                  <span>{t(one.label)}{one.message ? <span className="block text-xs text-danger">{t(one.message)}</span> : null}</span>
                </li>
              ))}
            </ol>
          ) : null}
          {finished && !failed ? (
            <div className="mt-4 flex flex-wrap gap-2">
              <Link href={catalogHref(storeResource, { workspace: input.workspace, name: input.storeName })} className={buttonClass}>{t('저장소 보기')}</Link>
              {publishing.length ? <Link href={catalogHref('layers', { workspace: input.workspace })} className={buttonClass}>{t('레이어 보기')}</Link> : null}
              {publishing.length ? <Link href="/admin/map-preview" className={buttonClass}>{t('지도 미리보기')}</Link> : null}
            </div>
          ) : null}
        </Section>
      ) : null}

      <div className="flex flex-wrap justify-between gap-2">
        <button type="button" onClick={back} disabled={step === 0 || running || (finished && !failed)} className={buttonClass}><ArrowLeft size={14} aria-hidden="true" />{t('이전')}</button>
        {step < 4 ? (
          <button type="button" onClick={next} className={primaryButtonClass}>{t('다음')}<ArrowRight size={14} aria-hidden="true" /></button>
        ) : finished && !failed ? null : (
          <button type="button" onClick={() => void create()} disabled={running || !store || !server} className={primaryButtonClass}>
            {running ? <><LoaderCircle size={14} className="animate-spin" aria-hidden="true" />{t('만드는 중…')}</> : failed ? t('다시 시도') : t('만들기')}
          </button>
        )}
      </div>
    </div>
  );
}

/** 문서 보기에서 비밀번호는 가린다. */
function redact(value: unknown): unknown {
  return JSON.parse(JSON.stringify(value ?? null, (key, inner) => (inner && typeof inner === 'object' && (inner as { '@key'?: string })['@key'] === 'passwd' ? { ...inner, $: '••••' } : inner)));
}

/** 데이터 폴더 둘러보기 — 폴더를 눌러 들어가고, 맞는 확장자의 파일(Shapefile 은 폴더)을 고른다. */
function FilePicker({ choice, extensions, selected, onPick }: { choice: StoreChoice; extensions: string[]; selected: string; onPick: (path: string, shapefiles: string[]) => void }) {
  const t = useT();
  const [path, setPath] = useState(() => (choice === 'shapefile' ? selected : selected.split('/').slice(0, -1).join('/')));
  const [entries, setEntries] = useState<DirectoryEntry[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    queueMicrotask(() => { if (alive) { setEntries(null); setError(null); } });
    fetch(`/api/tastegeo/files?path=${encodeURIComponent(path)}`, { cache: 'no-store' })
      .then(async (response) => {
        const body = await response.json().catch(() => ({}));
        if (!alive) return;
        if (!response.ok) { setError((body as ApiErrorBody).message ?? `HTTP ${response.status}`); setEntries([]); return; }
        setEntries((body as { entries: DirectoryEntry[] }).entries);
      })
      .catch(() => { if (alive) { setError(t('데이터 폴더를 읽지 못했습니다.')); setEntries([]); } });
    return () => { alive = false; };
  }, [path, t]);

  const parts = path ? path.split('/') : [];
  const matches = (name: string) => extensions.some((extension) => name.toLowerCase().endsWith(extension));
  const shapefiles = (entries ?? []).filter((one) => !one.directory && matches(one.name)).map((one) => one.name);
  const join = (name: string) => (path ? `${path}/${name}` : name);

  return (
    <div className="flex flex-col gap-3">
      <nav aria-label={t('데이터 폴더 경로')} className="flex flex-wrap items-center gap-1 text-sm">
        <button type="button" onClick={() => setPath('')} className="rounded px-1.5 py-0.5 hover:bg-[var(--bg-row)]">{t('데이터 폴더')}</button>
        {parts.map((part, index) => (
          <span key={index} className="flex items-center gap-1">
            <ChevronRight size={13} className="text-muted" aria-hidden="true" />
            <button type="button" onClick={() => setPath(parts.slice(0, index + 1).join('/'))} className="rounded px-1.5 py-0.5 font-mono hover:bg-[var(--bg-row)]">{part}</button>
          </span>
        ))}
      </nav>
      {error ? <Notice tone="danger">{t(error)}</Notice> : null}
      <ul className="m-0 max-h-80 list-none overflow-y-auto rounded-md border border-line p-1" aria-label={t('폴더 내용')}>
        {entries === null ? <li className="flex items-center gap-2 px-2 py-1.5 text-sm text-muted"><LoaderCircle size={13} className="animate-spin" aria-hidden="true" />{t('불러오는 중…')}</li> : null}
        {entries?.length === 0 && !error ? <li className="px-2 py-1.5 text-sm text-muted">{t('비어 있습니다.')}</li> : null}
        {(entries ?? []).map((one) => {
          const usable = one.directory || (choice !== 'shapefile' && matches(one.name));
          const chosen = !one.directory && selected === join(one.name);
          return (
            <li key={one.name}>
              <button
                type="button"
                disabled={!usable}
                onClick={() => (one.directory ? setPath(join(one.name)) : onPick(join(one.name), []))}
                className={`flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-sm ${chosen ? 'bg-[var(--bg-chosen)] font-semibold text-accent' : usable ? 'hover:bg-[var(--bg-row)]' : 'cursor-default text-muted opacity-60'}`}
              >
                {one.directory ? <FolderOpen size={14} className="text-muted" aria-hidden="true" /> : <File size={14} className="text-muted" aria-hidden="true" />}
                <span className="truncate font-mono">{one.name}</span>
                {chosen ? <Check size={13} className="ml-auto" aria-hidden="true" /> : null}
              </button>
            </li>
          );
        })}
      </ul>
      {choice === 'shapefile' ? (
        <div className="flex flex-wrap items-center gap-3">
          <button type="button" disabled={!path || shapefiles.length === 0} onClick={() => onPick(path, shapefiles)} className={buttonClass}>
            <Check size={14} aria-hidden="true" />{t('이 폴더 고르기')}</button>
          <span className="text-xs text-muted">{path ? t('.shp {0}개', shapefiles.length) : t('폴더를 여세요')}{selected ? t(' · 고른 폴더: {0}', selected) : ''}</span>
        </div>
      ) : (
        <p className="text-xs text-muted">{selected ? t('고른 파일: {0}', selected) : t('{0} 파일을 누르세요.', extensions.join(' · '))}</p>
      )}
    </div>
  );
}
