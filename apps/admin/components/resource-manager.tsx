'use client';

import { createLatestRequest } from '@/lib/map/latest-request';
import { tabVersion } from '@/lib/servers/tab-binding';

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import Link from 'next/link';
import { useSearchParams } from 'next/navigation';
import { ChevronLeft, ChevronRight, FileUp, Pencil, Plus, RefreshCw, Search, Trash2, X, Wand2, Map as MapIcon, Code2, Palette } from 'lucide-react';
import { extractResourceList, isStyleResource, resourceDefinitions, type ResourceId } from '@/lib/tastegeo/resources';
import { layerViewHref } from '@/lib/tastegeo/layer-detail';
import { styleEditorHref } from '@/lib/tastegeo/sld-editor';
import { applyForm, formProblems, formValues, hasForm } from '@/lib/tastegeo/resource-forms';
import { ResourceForm } from '@/components/resource-form';
import { FileEditPreparation } from '@/components/file-edit-preparation';
import { openBulk } from '@/components/bulk-actions';
import { useServers } from '@/components/servers/server-store';
import type { ApiErrorBody, NamedResource } from '@/lib/tastegeo/types';
import { PageHeader } from '@/components/ui/page-header';
import { EmptyState } from '@/components/ui/section';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { Loading, Notice } from '@/components/ui/notice';
import { buttonClass, codeAreaClass, dangerButtonClass, dangerSolidButtonClass, dialogClass, iconButtonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { JsonViewer } from './json-viewer';
import { useT } from '@/lib/i18n/client';
import { useCatalogDraft } from '@/components/catalog-draft';
import { useEditSession } from '@/components/edit-session';
import { useTabDirty } from '@/components/workspace-tabs';
import { CATALOG_VERSION, hasPrivatePlaceholder, sanitizeCatalogText } from '@/lib/catalog-draft';
import { roleAtLeast } from '@/lib/auth/roles';
import { useTabState } from '@/lib/tab-state';

type Scope = { workspace?: string; store?: string };
const PAGE_SIZE = 20;

function apiUrl(resource: ResourceId, scope: Scope, name?: string, extra?: Record<string, string>) {
  const path = `/api/tastegeo/catalog/${resource}${name ? `/${encodeURIComponent(name)}` : ''}`;
  const query = new URLSearchParams();
  if (scope.workspace) query.set('workspace', scope.workspace);
  if (scope.store) query.set('store', scope.store);
  for (const [key, value] of Object.entries(extra ?? {})) query.set(key, value);
  return `${path}?${query}`;
}

export function ResourceManager({ resource }: { resource: ResourceId }) {
  const t = useT();
  const { owner, role, check: checkSession, expired } = useEditSession();
  const canWrite = roleAtLeast(role, 'editor');
  const definition = resourceDefinitions[resource];
  // 범위 · 찾기 · 쪽 · 고른 줄 · 체크 · 열린 편집 창은 탭에 남는다(다른 탭에 갔다 와도 그대로).
  const [scope, setScope] = useTabState<Scope>('resource.scope', {});
  const [workspaces, setWorkspaces] = useState<NamedResource[]>([]);
  const [items, setItems] = useState<NamedResource[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiErrorBody | null>(null);
  const [query, setQuery] = useTabState('resource.query', '');
  const [page, setPage] = useTabState('resource.page', 1);
  const [selected, setSelected] = useState<{ name: string; value: unknown } | null>(null);
  // 트리에서 고른 항목 — 상세 창을 덮어 띄우지 않고 표에서 그 줄을 칠해 보인다(속성은 오른쪽 속성 판). 상세 창은 이름을 누를 때만.
  const [focused, setFocused] = useTabState<string | null>('resource.focused', null);
  // 묶음 작업 — 체크 칸으로 여러 개 고르고 한 번에 지우기 · (레이어) 기본 스타일 바꾸기(components/bulk-actions.tsx).
  // 탭 상태는 JSON 으로 남기므로 배열로 두고, 화면에서는 Set 으로 쓴다.
  const [checkedList, setCheckedList] = useTabState<string[]>('resource.checked', []);
  const checked = useMemo(() => new Set(checkedList), [checkedList]);
  const setChecked = useCallback((next: Set<string> | ((current: Set<string>) => Set<string>)) => setCheckedList((current) => [...(typeof next === 'function' ? next(new Set(current)) : next)]), [setCheckedList]);
  const servers = useServers();
  // 편집 — view 가 form 이면 양식 칸(values)이, json 이면 글(text)이 지금 값이다. 바꿀 때 서로 옮긴다.
  const { editor, setEditor, restored, visible: editorVisible, suspend: suspendEditor } = useCatalogDraft(owner);
  const editorRef = useRef(editor);
  useEffect(() => { editorRef.current = editor; }, [editor]);
  const [editorReads] = useState(createLatestRequest);
  useEffect(() => () => editorReads.cancel(), [editorReads]);
  const recoveredScope = useRef(false);
  useEffect(() => {
    if (recoveredScope.current || !restored || !editor || editor.serverId !== servers.activeId) return;
    recoveredScope.current = true;
    // Recover only this account's original scope, never legacy unowned view state.
    setScope(editor.scope);
  }, [restored, editor, servers.activeId, setScope]);
  useTabDirty(editor !== null);
  const [comparison, setComparison] = useState<{ body: string; version: string | null; missing: boolean } | null>(null);
  const [formIssues, setFormIssues] = useState<Array<{ field: string; message: string }>>([]);
  const [danger, setDanger] = useState<{ name: string; confirmation: string; recurse: boolean; version: string | null } | null>(null);
  const [saving, setSaving] = useState(false);
  const [notice, setNotice] = useState<{ kind: 'success' | 'error'; text: string } | null>(null);
  // 객체 나무(components/servers/server-explorer.tsx)에서 열면 ?workspace=&store=&name=&action= — 범위를 미리 고르고
  // 그 항목의 상세(또는 action=create · edit · delete 창)를 연다. action 은 한 번 받으면 주소에서 지운다(새로 읽어도 다시 열리지 않게).
  // 범위 · 이름이 바뀌면 셸이 본문을 새로 그리고(components/admin-shell.tsx), action 만 바뀌면 이 화면이 그대로 받는다.
  const searchParams = useSearchParams();
  const connectionVersion = tabVersion(searchParams);
  const queryWorkspace = searchParams.get('workspace')?.slice(0, 160) || undefined;
  const queryStore = searchParams.get('store')?.slice(0, 160) || undefined;
  const queryName = searchParams.get('name')?.slice(0, 160) || null;
  const rawAction = searchParams.get('action');
  const queryAction = rawAction === 'create' || rawAction === 'edit' || rawAction === 'delete' ? rawAction : null;
  const [pending, setPending] = useState<{ name: string | null; action: 'open' | 'create' | 'edit' | 'delete' } | null>(null);
  const firstQuery = useRef(true);
  // 이 탭에서 주소의 범위 · 이름을 이미 받았으면(다른 탭에 갔다 돌아옴) 남은 범위 · 고른 줄을 덮어쓰지 않는다.
  const [appliedQuery, setAppliedQuery] = useTabState('resource.appliedQuery', '');
  const appliedQueryRef = useRef(appliedQuery);
  useEffect(() => { appliedQueryRef.current = appliedQuery; }, [appliedQuery]);
  useEffect(() => {
    const initial = firstQuery.current;
    firstQuery.current = false;
    if (!initial && !queryAction) { queueMicrotask(() => setFocused(queryName)); return; }
    const queryKey = JSON.stringify([queryWorkspace ?? '', queryStore ?? '', queryName ?? '']);
    const restored = !queryAction && appliedQueryRef.current === queryKey;
    queueMicrotask(() => {
      if (restored) return;
      setAppliedQuery(queryKey);
      if (queryWorkspace || queryStore) { setScope({ workspace: queryWorkspace, store: queryStore }); setChecked(new Set()); }
      if (queryAction) setPending({ name: queryName, action: queryAction });
      else if (queryName) setPending({ name: queryName, action: 'open' });
    });
    if (rawAction !== null) {
      const next = new URLSearchParams(window.location.search);
      next.delete('action');
      const text = next.toString();
      window.history.replaceState(null, '', `${window.location.pathname}${text ? `?${text}` : ''}`);
    }
  }, [queryWorkspace, queryStore, queryName, queryAction, rawAction, setFocused, setScope, setChecked, setAppliedQuery]);

  const scopeReady = definition.scope === 'none' || Boolean(scope.workspace && (definition.scope !== 'workspace-store' || scope.store));
  useEffect(() => {
    if (definition.scope === 'none') return;
    const controller = new AbortController();
    fetch('/api/tastegeo/workspaces', { signal: controller.signal })
      .then((response) => response.ok ? response.json() as Promise<NamedResource[]> : Promise.resolve([] as NamedResource[]))
      .then((value) => {
        if (controller.signal.aborted) return;
        setWorkspaces(value);
        if (value[0]?.name) setScope((current) => current.workspace ? current : { ...current, workspace: value[0].name });
      }).catch(() => undefined);
    return () => controller.abort();
  }, [definition.scope, setScope]);

  const requestNumber = useRef(0);
  const workspace = scope.workspace, store = scope.store;
  const load = useCallback(async (signal?: AbortSignal) => {
    const request = ++requestNumber.current;
    if (!scopeReady) { setItems([]); setLoading(false); setError(null); return; }
    setLoading(true); setError(null);
    try {
      const response = await fetch(apiUrl(resource, { workspace, store }), { cache: 'no-store', signal, headers: { 'x-tastegeo-draft-owner': owner } });
      if (response.status === 401) { expired(); return; }
      const payload = await response.json();
      if (request !== requestNumber.current || signal?.aborted) return;
      if (!response.ok) throw payload;
      setItems(extractResourceList(resource, payload));
    } catch (caught) {
      if (request === requestNumber.current && !signal?.aborted) setError(caught as ApiErrorBody);
    } finally {
      if (request === requestNumber.current && !signal?.aborted) setLoading(false);
    }
  }, [resource, workspace, store, scopeReady, owner, expired]);
  useEffect(() => {
    const controller = new AbortController();
    queueMicrotask(() => { if (!controller.signal.aborted) void load(controller.signal); });
    return () => { controller.abort(); requestNumber.current += 1; };
  }, [load]);

  const filtered = useMemo(() => items.filter((item) => item.name.toLowerCase().includes(query.toLowerCase())), [items, query]);
  // 칠한 줄이 있는 쪽으로 넘기고 그 줄이 보이게 한다.
  useEffect(() => {
    if (!focused) return;
    const index = filtered.findIndex((item) => item.name === focused);
    if (index < 0) return;
    queueMicrotask(() => {
      setPage(Math.floor(index / PAGE_SIZE) + 1);
      window.setTimeout(() => document.querySelector(`[data-row="${CSS.escape(focused)}"]`)?.scrollIntoView({ block: 'nearest' }), 0);
    });
  }, [focused, filtered, setPage]);
  const pages = Math.max(1, Math.ceil(filtered.length / PAGE_SIZE));
  const pageItems = filtered.slice((page - 1) * PAGE_SIZE, page * PAGE_SIZE);

  const openDetail = async (name: string) => {
    setNotice(null);
    try { const response = await fetch(apiUrl(resource, scope, name), { cache: 'no-store' }); const value = await response.json(); if (!response.ok) throw value; setSelected({ name, value }); }
    catch (caught) { setNotice({ kind: 'error', text: (caught as ApiErrorBody).message ?? t('상세 정보를 불러오지 못했습니다.') }); }
  };

  const openEditor = async (mode: 'create' | 'edit', name = '') => {
    if (!canWrite) return;
    const request = editorReads.begin();
    const previous = editorRef.current;
    const same = previous && previous.mode === mode && previous.serverId === servers.activeId
      && previous.scope.workspace === scope.workspace && previous.scope.store === scope.store
      && (mode === 'create' || previous.name === name);
    if (same) { setEditor(previous); return; }
    const current = () => request.isCurrent() && editorRef.current === previous;

    if (!(await checkSession())) return;
    setNotice(null); setComparison(null);
    setFormIssues([]);
    const view = hasForm(resource) ? 'form' as const : 'json' as const;
    try {
    if (mode === 'create') {
      const response = await fetch(apiUrl(resource, scope), { cache: 'no-store', signal: request.signal, headers: { 'x-tastegeo-draft-owner': owner } });
      if (response.status === 401) { expired(); return; }
      if (!response.ok) { setNotice({ kind: 'error', text: t('현재 데이터를 확인하지 못했습니다.') }); return; }
      await response.body?.cancel();
      const sample = definition.sample(scope);
      if (!current()) return;
      setEditor({ connectionVersion, version: response.headers.get(CATALOG_VERSION), baseline: '', serverId: servers.activeId ?? '', scope: { ...scope }, mode, name: '', text: typeof sample === 'string' ? sample : JSON.stringify(sample, null, 2), view, values: typeof sample === 'string' ? {} : formValues(resource, sample) });
      return;
    }
      const isStyle = isStyleResource(resource);
      const response = await fetch(apiUrl(resource, scope, name, isStyle ? { format: 'sld' } : undefined), { cache: 'no-store', signal: request.signal, headers: { 'x-tastegeo-draft-owner': owner } });
      if (response.status === 401) { expired(); return; }
      const value = isStyle ? await response.text() : await response.json();
      if (!response.ok) throw (isStyle ? { message: value } : value);
      if (!current()) return;
      setEditor({ connectionVersion, version: response.headers.get(CATALOG_VERSION), baseline: isStyle ? value as string : JSON.stringify(value, null, 2), serverId: servers.activeId ?? '', scope: { ...scope }, mode, name, text: isStyle ? value as string : JSON.stringify(value, null, 2), view, values: isStyle ? {} : formValues(resource, value) });
    } catch (caught) { if (!current()) return; setNotice({ kind: 'error', text: (caught as ApiErrorBody).message ?? t('수정할 데이터를 불러오지 못했습니다.') }); }
  };
  const save = async () => {
    if (!canWrite) return;
    if (!editor || !(await checkSession())) return;
    if (editor.serverId !== servers.activeId || editor.scope.workspace !== scope.workspace || editor.scope.store !== scope.store) { setNotice({ kind: 'error', text: t('초안의 서버와 조회 범위가 현재 화면과 다릅니다. 원래 화면에서 복구하세요.') }); return; }
    if (editor.connectionVersion !== connectionVersion) { setNotice({ kind: 'error', text: t('초안의 실행 대상이 변경되었습니다. 현재 데이터 비교 후 저장 기준을 명시적으로 갱신하세요.') }); return; }
    if (!editor.version) { setNotice({ kind: 'error', text: t('현재 데이터 비교와 서버의 안전한 저장 지원이 필요합니다.') }); return; }
    setSaving(true); setNotice(null);
    try {
      let payload: unknown = editor.text;
      if (!isStyleResource(resource)) { try { payload = JSON.parse(editor.text); } catch { throw new Error(t('JSON 형식을 확인하세요.')); } }
      let saveName = editor.name.trim();
      if (editor.view === 'form') {
        const problems = formProblems(resource, editor.values, editor.mode);
        setFormIssues(problems);
        if (problems.length) throw new Error(t('양식에서 표시한 칸을 고치세요.'));
        payload = applyForm(resource, payload, editor.values);
        // 만들 때는 양식의 이름(네임스페이스는 접두어)이 곧 이름이다.
        if (editor.mode === 'create') saveName = String(editor.values.name ?? editor.values.prefix ?? '').trim();
      }
      if (editor.mode === 'create' && !saveName) throw new Error(t('{0} 이름이 필요합니다.', definition.singular));
      if (hasPrivatePlaceholder(payload)) throw new Error(t('초안에 보관하지 않은 비밀 값을 다시 입력하세요.'));
      const response = await fetch(apiUrl(resource, scope, editor.mode === 'edit' ? editor.name : undefined), { method: editor.mode === 'create' ? 'POST' : 'PUT', headers: { 'content-type': 'application/json', 'x-tastegeo-draft-owner': owner, 'x-tastegeo-catalog-draft': '1', [CATALOG_VERSION]: editor.version }, body: JSON.stringify({ name: saveName, payload }) });
      if (response.status === 401) { expired(); return; }
      const body = await response.text();
      if (response.status === 409) { let code = ''; try { code = JSON.parse(body).code; } catch {} if (code === 'ACCOUNT_CHANGED') { await checkSession(); return; } }
      if ([404, 409, 412, 428].includes(response.status)) throw new Error(t('서버 데이터가 바뀌었거나 삭제됐습니다. 초안을 보존했습니다. 현재 데이터를 비교하세요.'));
      if (!response.ok) { let parsed: ApiErrorBody | null = null; try { parsed = JSON.parse(body); } catch {} throw new Error(parsed?.message ?? body ?? t('저장하지 못했습니다.')); }
      setEditor(null); setSelected(null); setNotice({ kind: 'success', text: t('{0}을(를) 저장했습니다.', definition.singular) }); await load();
    } catch (caught) { setNotice({ kind: 'error', text: caught instanceof Error ? caught.message : t('저장하지 못했습니다.') }); }
    finally { setSaving(false); }
  };
  const compareCurrent = async () => {
    if (!editor || !(await checkSession())) return;
    if (editor.serverId !== servers.activeId || editor.scope.workspace !== scope.workspace || editor.scope.store !== scope.store) { setNotice({ kind: 'error', text: t('초안의 서버와 조회 범위가 현재 화면과 다릅니다. 원래 화면에서 복구하세요.') }); return; }
    try {
      const response = await fetch(apiUrl(resource, editor.scope, editor.mode === 'edit' ? editor.name : undefined, isStyleResource(resource) && editor.mode === 'edit' ? { format: 'sld' } : undefined), { cache: 'no-store', headers: { 'x-tastegeo-draft-owner': owner } });
      if (response.status === 401) { expired(); return; }
      if (response.status === 404) { setComparison({ missing: true, body: '', version: null }); return; }
      if (!response.ok) throw new Error(t('현재 데이터를 확인하지 못했습니다.'));
      const text = await response.text();
      setComparison({ missing: false, body: sanitizeCatalogText(text), version: response.headers.get(CATALOG_VERSION) });
    } catch (caught) { setNotice({ kind: 'error', text: caught instanceof Error ? caught.message : t('현재 데이터를 확인하지 못했습니다.') }); }
  };
  const closeEditor = () => {
    suspendEditor(); setComparison(null);
  };
  const discardEditor = async () => {
    if (!await checkSession() || !window.confirm(t('보관한 초안을 삭제할까요? 이 동작은 되돌릴 수 없습니다.'))) return;
    setEditor(null); setComparison(null);
  };
  const prepareDelete = async (name: string) => {
    if (!canWrite) return;
    if (!(await checkSession())) return;
    try {
      const response = await fetch(apiUrl(resource, scope, name), { cache: 'no-store', headers: { 'x-tastegeo-draft-owner': owner } });
      if (response.status === 401) { expired(); return; }
      if (!response.ok) throw new Error(t('현재 데이터를 확인하지 못했습니다.'));
      setDanger({ name, confirmation: '', recurse: resource === 'wms-layers', version: response.headers.get(CATALOG_VERSION) });
    } catch (caught) { setNotice({ kind: 'error', text: caught instanceof Error ? caught.message : t('현재 데이터를 확인하지 못했습니다.') }); }
  };
  const remove = async () => {
    if (!canWrite) return;
    if (!danger || danger.confirmation !== danger.name || !(await checkSession())) return;
    if (!danger.version) { setNotice({ kind: 'error', text: t('서버의 안전한 저장 지원과 현재 데이터 확인이 필요합니다.') }); return; }
    setSaving(true); setNotice(null);
    try {
      const response = await fetch(apiUrl(resource, scope, danger.name, danger.recurse ? { recurse: 'true' } : undefined), { method: 'DELETE', headers: { 'x-tastegeo-draft-owner': owner, 'x-tastegeo-catalog-draft': '1', [CATALOG_VERSION]: danger.version } });
      if (response.status === 401) { expired(); return; }
      const body = await response.text(); if (!response.ok) { let parsed: ApiErrorBody | null = null; try { parsed = JSON.parse(body); } catch {} throw new Error(parsed?.message ?? body ?? t('삭제하지 못했습니다.')); }
      setDanger(null); setSelected(null); setNotice({ kind: 'success', text: t('{0}을(를) 삭제했습니다.', definition.singular) }); await load();
    } catch (caught) { setNotice({ kind: 'error', text: caught instanceof Error ? caught.message : t('삭제하지 못했습니다.') }); }
    finally { setSaving(false); }
  };

  // 주소로 받은 일(상세 · 만들기 · 수정 · 삭제)을 범위가 갖춰지고 목록이 온 뒤에 한다.
  useEffect(() => {
    if (!pending || loading || !scopeReady) return;
    const { name, action } = pending;
    if (action === 'create') {
      if (!definition.canCreate) { queueMicrotask(() => setPending(null)); return; }
      queueMicrotask(() => { setPending(null); void openEditor('create'); });
      return;
    }
    if (!name || !items.some((item) => item.name === name)) return;
    queueMicrotask(() => {
      setPending(null);
      if (action === 'edit') void openEditor('edit', name);
      else if (action === 'delete') void prepareDelete(name);
      else setFocused(name);
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- openDetail · openEditor 는 매번 새로 만들어지지만 범위(scope)만 본다
  }, [pending, loading, scopeReady, items]);

  const storeLabel = resource === 'coverages' ? t('커버리지스토어') : resource === 'wms-layers' ? t('외부 WMS 저장소') : t('데이터스토어');

  return <div className="flex flex-col gap-8">
    <PageHeader eyebrow={t('카탈로그')} title={t(definition.label)} description={t('TASTEGEO 카탈로그의 {0} 목록과 설정을 관리합니다.', t(definition.label))}>
      <button type="button" onClick={() => void load()} className={buttonClass}><RefreshCw size={14} aria-hidden="true" />{t('새로고침')}</button>
      {canWrite && (resource === 'layers' || resource === 'workspaces') ? <Link href="/admin/catalog/publish" className={buttonClass}><Wand2 size={14} aria-hidden="true" />{t('레이어 발행 마법사')}</Link> : null}
      {canWrite && isStyleResource(resource) ? (
        <Link href={styleEditorHref({ workspace: resource === 'styles' ? scope.workspace : null, create: true })} className={buttonClass}><Code2 size={14} aria-hidden="true" />{t('새 스타일(편집기)')}</Link>
      ) : null}
      {canWrite && (resource === 'datastores' || resource === 'coverage-stores') ? (
        <Link href={`/admin/catalog/new-store?${new URLSearchParams({ ...(scope.workspace ? { workspace: scope.workspace } : {}), ...(resource === 'coverage-stores' ? { kind: 'raster' } : {}) })}`} className={buttonClass}>
          <Wand2 size={14} aria-hidden="true" />{t('마법사로 등록')}</Link>
      ) : null}
      {canWrite && definition.canCreate ? <button type="button" onClick={() => void openEditor('create')} disabled={!scopeReady} className={primaryButtonClass}><Plus size={14} aria-hidden="true" />{t(definition.singular)} {t('등록')}</button> : null}
    </PageHeader>

    {notice ? <Notice tone={notice.kind === 'success' ? 'ok' : 'danger'} onClose={() => setNotice(null)}>{t(notice.text)}</Notice> : null}

    <section aria-label={t('{0} 목록', t(definition.label))} className="min-w-0">
      <div className="flex flex-col gap-3 border-b border-line pb-3 sm:flex-row sm:flex-wrap sm:items-end">
        {definition.scope !== 'none' ? <label className={labelClass}><span className="text-xs font-normal text-muted">{t('워크스페이스')}</span><select value={scope.workspace ?? ''} onChange={(event) => { setPage(1); setChecked(new Set()); setScope({ workspace: event.target.value, store: undefined }); }} className={`${inputClass} min-w-44`}><option value="">{t('선택')}</option>{workspaces.map((item) => <option value={item.name} key={item.name}>{item.name}</option>)}</select></label> : null}
        {definition.scope === 'workspace-store' ? <label className={labelClass}><span className="text-xs font-normal text-muted">{storeLabel}</span><input value={scope.store ?? ''} onChange={(event) => { setPage(1); setChecked(new Set()); setScope((current) => ({ ...current, store: event.target.value })); }} placeholder={t('{0} 이름', storeLabel)} className={`${inputClass} min-w-52`} /></label> : null}
        <label className={`${labelClass} sm:ml-auto sm:w-72`}><span className="text-xs font-normal text-muted">{t('이름 찾기')}</span><span className="relative"><Search size={14} className="absolute left-3 top-1/2 -translate-y-1/2 text-muted" aria-hidden="true" /><input value={query} onChange={(event) => { setPage(1); setQuery(event.target.value); }} placeholder={t('이름')} className={`${inputClass} w-full pl-8`} /></span></label>
      </div>

      {canWrite && checked.size ? (
        <div className="flex flex-wrap items-center gap-2 rounded-md border border-accent bg-[var(--bg-row)] px-3 py-2 text-sm" role="toolbar" aria-label={t('묶음 작업')}>
          <span className="font-semibold">{checked.size}{t('개 고름')}</span>
          <button type="button" onClick={() => openBulk({ action: 'delete', serverId: servers.activeId ?? '', items: [...checked].map((name) => ({ resource, workspace: scope.workspace, store: scope.store, name })), onDone: () => { setChecked(new Set()); void load(); } })} className={`${dangerButtonClass} !h-8`}><Trash2 size={14} aria-hidden="true" />{t('지우기…')}</button>
          {resource === 'layers' ? <button type="button" onClick={() => openBulk({ action: 'style', serverId: servers.activeId ?? '', items: [...checked].map((name) => ({ resource, workspace: scope.workspace, name })), onDone: () => { setChecked(new Set()); void load(); } })} className={`${buttonClass} !h-8`}><Palette size={14} aria-hidden="true" />{t('기본 스타일 바꾸기…')}</button> : null}
          <button type="button" onClick={() => setChecked(new Set())} className={`${buttonClass} !h-8`}>{t('고르기 풀기')}</button>
        </div>
      ) : null}

      <div className="pt-2">
        {!scopeReady ? <EmptyState>{t('조회 범위를 고르세요 — 워크스페이스')}{definition.scope === 'workspace-store' ? t('와 {0}', storeLabel) : ''}{t('가 필요합니다.')}</EmptyState>
          : resource === 'wfs-stores' && servers.servers.find((one) => one.id === servers.activeId)?.kind === 'geoserver' ? <EmptyState>{t('GeoServer는 외부 WFS 저장소를 데이터스토어에서 관리합니다.')}</EmptyState>
          : error ? <Notice tone="danger" title={t('목록을 불러오지 못했습니다')}><p>{t(error.message)}</p><button type="button" onClick={() => void load()} className={`${buttonClass} mt-2`}>{t('다시 시도')}</button></Notice>
          : loading ? <Loading />
          : pageItems.length === 0 ? <EmptyState>{t('조건에 맞는')} {t(definition.label)}{t('이(가) 없습니다.')}</EmptyState>
          : <TableWrap label={t('{0} 표', t(definition.label))}>
            <thead><tr>
              <Th className="w-10"><input type="checkbox" aria-label={t('이 쪽 모두 고르기')} checked={pageItems.length > 0 && pageItems.every((item) => checked.has(item.name))} onChange={(event) => setChecked((current) => { const next = new Set(current); for (const item of pageItems) { if (event.target.checked) next.add(item.name); else next.delete(item.name); } return next; })} /></Th>
              <Th className="w-16">{t('번호')}</Th><Th>{t('이름')}</Th><Th>{t('REST 리소스')}</Th><Th className="w-28 text-right">{t('작업')}</Th>
            </tr></thead>
            <tbody>
              {pageItems.map((item, index) => (
                <tr key={item.name} data-row={item.name} aria-current={focused === item.name ? 'true' : undefined} className={focused === item.name ? 'bg-[var(--bg-chosen)]' : checked.has(item.name) ? 'bg-[var(--bg-row)]' : 'hover:bg-[var(--bg-row)]'}>
                  <Td><input type="checkbox" aria-label={t('{0} 고르기', item.name)} checked={checked.has(item.name)} onChange={(event) => setChecked((current) => { const next = new Set(current); if (event.target.checked) next.add(item.name); else next.delete(item.name); return next; })} /></Td>
                  <Td label={t('번호')} className="num font-mono text-muted">{(page - 1) * PAGE_SIZE + index + 1}</Td>
                  <Td label={t('이름')}><button type="button" onClick={() => void openDetail(item.name)} className="font-semibold text-accent hover:underline">{item.name}</button></Td>
                  <Td label={t('REST 리소스')} className="max-w-md truncate font-mono text-xs text-muted">{item.href ?? t('상세 조회 가능')}</Td>
                  <Td className="text-right"><span className="inline-flex justify-end gap-0.5"><button type="button" disabled={!canWrite} onClick={() => void openEditor('edit', item.name)} className={iconButtonClass} aria-label={t('{0} 수정', item.name)}><Pencil size={15} /></button><button type="button" disabled={!canWrite} onClick={() => void prepareDelete(item.name)} className={`${iconButtonClass} hover:text-danger`} aria-label={t('{0} 삭제', item.name)}><Trash2 size={15} /></button></span></Td>
                </tr>
              ))}
            </tbody>
          </TableWrap>}
      </div>

      <div className="flex items-center justify-between border-t border-line pt-3 text-xs text-muted">
        <span className="num">{t('총')} {filtered.length}{t('개')}</span>
        <span className="flex items-center gap-2"><button type="button" disabled={page <= 1} onClick={() => setPage((value) => value - 1)} className={iconButtonClass} aria-label={t('이전 쪽')}><ChevronLeft size={14} /></button><span className="num font-mono">{page} / {pages}</span><button type="button" disabled={page >= pages} onClick={() => setPage((value) => value + 1)} className={iconButtonClass} aria-label={t('다음 쪽')}><ChevronRight size={14} /></button></span>
      </div>
    </section>

    {selected ? <div className="fixed inset-0 z-50 flex justify-end bg-black/55" onMouseDown={() => setSelected(null)}>
      <aside aria-label={t('{0} 상세', selected.name)} className="flex h-full w-full max-w-xl flex-col border-l border-line bg-surface shadow-[var(--shadow-deep)]" onMouseDown={(event) => event.stopPropagation()}>
        <header className="flex items-start justify-between gap-3 border-b border-line px-5 py-4">
          <div className="min-w-0"><p className="text-xs text-muted">{t(definition.singular)} {t('상세')}</p><h2 className="mt-0.5 text-lg font-bold break-all">{selected.name}</h2></div>
          <button type="button" onClick={() => setSelected(null)} className={iconButtonClass} aria-label={t('닫기')}><X size={18} /></button>
        </header>
        <div className="flex gap-2 px-5 pt-4">{resource === 'layers' && scope.workspace ? <Link href={layerViewHref(scope.workspace, selected.name)} className={buttonClass}><MapIcon size={14} aria-hidden="true" />{t('상세 화면')}</Link> : null}{isStyleResource(resource) ? <Link href={styleEditorHref({ workspace: resource === 'styles' ? scope.workspace : null, name: selected.name })} className={buttonClass}><Code2 size={14} aria-hidden="true" />{t('편집기로 열기')}</Link> : null}<button type="button" disabled={!canWrite} onClick={() => void openEditor('edit', selected.name)} className={buttonClass}><Pencil size={14} aria-hidden="true" />{t('수정')}</button><button type="button" disabled={!canWrite} onClick={() => void prepareDelete(selected.name)} className={dangerButtonClass}><Trash2 size={14} aria-hidden="true" />{t('삭제')}</button></div>
        <div className="min-h-0 flex-1 p-5"><JsonViewer value={selected.value} className="h-full" /></div>
      </aside>
    </div> : null}

    {editor && editorVisible ? <div className="fixed inset-0 z-[55] grid place-items-center bg-black/55 p-4" onMouseDown={closeEditor}>
      <section role="dialog" aria-modal="true" aria-label={`${t(definition.singular)} ${editor.mode === 'create' ? t('등록') : t('수정')}`} className={`${dialogClass} w-[min(48rem,calc(100vw-2rem))] max-h-[calc(100vh-2rem)] overflow-y-auto border-line-strong`} onMouseDown={(event) => event.stopPropagation()}>
        {/* 긴 양식(SQL 뷰 칸 등)도 화면 안에서 끝까지 내려 저장할 수 있게 창 안에서 스크롤한다. */}
        <div className="flex flex-col gap-4 p-5">
          <h2 className="text-lg font-bold tracking-[-0.01em]">{t(definition.singular)} {editor.mode === 'create' ? t('등록') : t('수정')}{editor.mode === 'edit' ? <span className="ml-2 font-mono text-sm font-normal text-muted">{editor.name}</span> : null}</h2>
          {notice ? <Notice tone={notice.kind === 'error' ? 'danger' : 'ok'}>{t(notice.text)}</Notice> : null}
          {restored ? <Notice tone="accent">{t('본인 계정의 보관된 초안입니다. 현재 데이터와 비교한 뒤 저장하세요.')}</Notice> : null}
          {!editor.version ? <Notice tone="danger">{t('이 초안은 서버 버전 확인 전에는 저장할 수 없습니다.')}</Notice> : null}
          {hasPrivatePlaceholder({ text: editor.text, values: editor.values }) ? <Notice tone="danger">{t('비밀 값은 초안에 보관하지 않습니다. 필요한 값을 다시 입력하세요.')}</Notice> : null}
          <div className="flex flex-wrap gap-2">
            <button type="button" className={buttonClass} onClick={() => void compareCurrent()}>{t('현재 데이터 비교')}</button>
          </div>
          {comparison ? <section aria-label={t('현재 서버 데이터')} className="space-y-3">
            {comparison.missing ? <Notice tone="danger">{t('서버에서 삭제된 항목입니다. 이 초안으로 다시 만들거나 덮어쓰지 않습니다.')}</Notice> : <>
              <p className="text-sm text-muted">{t('현재 서버 데이터와 초안을 확인하세요. 다시 준비한 뒤에도 저장 시점의 동시 변경은 차단합니다.')}</p>
              <pre className="max-h-48 overflow-auto whitespace-pre-wrap text-xs">{comparison.body}</pre>
              <button type="button" className={buttonClass} disabled={!comparison.version} onClick={() => { setEditor({ ...editor, connectionVersion, version: comparison.version, baseline: comparison.body }); setComparison(null); setNotice(null); }}>{t('현재 기준으로 초안 다시 준비')}</button>
              {!comparison.version ? <Notice tone="danger">{t('이 서버는 복구 초안의 안전한 저장을 지원하지 않습니다.')}</Notice> : null}
            </>}
          </section> : null}
          {resource === 'datastores' && editor.mode === 'edit' && editor.values.writable === false && scope.workspace && editor.scope.workspace === scope.workspace && role === 'admin' ? <FileEditPreparation
            key={JSON.stringify([owner, editor.serverId, editor.connectionVersion, editor.scope.workspace, editor.name, editor.version])}
            fileType={'charset' in editor.values ? 'Shapefile' : 'GeoPackage'}
            workspace={scope.workspace} name={editor.name} version={editor.connectionVersion === connectionVersion && editor.serverId === servers.activeId ? editor.version : null} connection={editor.serverId} connectionVersion={editor.connectionVersion ?? ''}
            onPrepared={() => { setEditor((current) => current && current.serverId === editor.serverId && current.scope.workspace === editor.scope.workspace && current.name === editor.name && current.connectionVersion === editor.connectionVersion && current.version === editor.version ? { ...current, version: null } : current); setNotice({ kind: 'success', text: t('준비했습니다. 현재 데이터를 비교한 뒤 쓰기 허용을 저장하세요.') }); }}
          /> : null}
          {hasForm(resource) ? (
            <div role="tablist" aria-label={t('편집 방식')} className="flex gap-1 border-b border-line">
              {(['form', 'json'] as const).map((view) => (
                <button
                  key={view}
                  type="button"
                  role="tab"
                  aria-selected={editor.view === view}
                  onClick={() => {
                    if (view === editor.view) return;
                    if (view === 'json') { setEditor({ ...editor, view, text: JSON.stringify(applyForm(resource, (() => { try { return JSON.parse(editor.text); } catch { return {}; } })(), editor.values), null, 2) }); return; }
                    try { setEditor({ ...editor, view, values: formValues(resource, JSON.parse(editor.text)) }); setFormIssues([]); }
                    catch { setNotice({ kind: 'error', text: t('JSON 형식을 확인하세요.') }); }
                  }}
                  className={`-mb-px border-b-2 px-3 py-1.5 text-[13px] font-semibold ${editor.view === view ? 'border-accent text-ink' : 'border-transparent text-muted hover:text-ink'}`}
                >
                  {view === 'form' ? t('양식') : t('고급(JSON)')}
                </button>
              ))}
            </div>
          ) : null}
          {editor.mode === 'create' && editor.view === 'json' ? <label className={labelClass}>{t('이름')}<input value={editor.name} onChange={(event) => setEditor({ ...editor, name: event.target.value })} className={inputClass} /></label> : null}
          {editor.view === 'form' ? (
            <div onKeyDown={(event) => { if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') { event.preventDefault(); if (!saving) void save(); } else if (event.key === 'Escape') closeEditor(); }}>
              <ResourceForm resource={resource} values={editor.values} onChange={(values) => setEditor({ ...editor, values })} mode={editor.mode} workspace={scope.workspace} store={scope.store} problems={formIssues} />
            </div>
          ) : null}
          {isStyleResource(resource) ? <label className={`${buttonClass} w-fit cursor-pointer`}><FileUp size={14} aria-hidden="true" />{t('스타일 파일 열기(SLD · MBStyle)')}<input type="file" accept=".sld,.xml,.json,application/xml,text/xml,application/json" className="sr-only" onChange={(event) => { const file = event.target.files?.[0]; if (file) file.text().then((text) => setEditor((current) => current ? { ...current, text } : current)); }} /></label> : null}
          {editor.view === 'json' ? <label className={labelClass}>{isStyleResource(resource) ? t('SLD/XML 또는 MBStyle(JSON, SLD 로 바꿔 저장)') : 'JSON'}<textarea value={editor.text} onChange={(event) => setEditor({ ...editor, text: event.target.value })} onKeyDown={(event) => { if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') { event.preventDefault(); if (!saving) void save(); } else if (event.key === 'Escape') closeEditor(); }} title={t('Ctrl+S 저장 · Esc 닫기')} spellCheck={false} className={`${codeAreaClass} h-[min(48vh,440px)] resize-y font-normal`} /></label> : null}
          <p className="text-xs text-muted">{editor.view === 'form' ? t('양식에 없는 설정은 그대로 둡니다. 더 자세한 설정은 고급(JSON) 탭에서 고칩니다.') : t('서버가 지원하는 필드와 wrapper 만 보냅니다. 자격 증명 원문은 넣지 마세요.')}</p>
          <div className="flex flex-wrap justify-end gap-2"><button type="button" onClick={() => void discardEditor()} disabled={saving || !canWrite} className={buttonClass}>{t('초안 삭제')}</button><button type="button" onClick={closeEditor} disabled={saving || !canWrite} className={buttonClass}>{t('닫기 (초안 보존)')}</button><button type="button" onClick={() => void save()} disabled={saving || !canWrite} className={primaryButtonClass}>{saving ? t('저장 중…') : t('저장')}</button></div>
        </div>
      </section>
    </div> : null}

    {danger ? <div className="fixed inset-0 z-[60] grid place-items-center bg-black/55 p-4">
      <section role="alertdialog" aria-modal="true" aria-label={t('{0} 삭제', danger.name)} className={`${dialogClass} border-danger`}>
        <div className="flex flex-col gap-4 p-5">
          <h2 className="text-lg font-bold tracking-[-0.01em]">{danger.name} {t('삭제')}</h2>
          <p className="text-sm text-muted">{t('이 작업은 되돌리기 어렵습니다.')}</p>
          {notice ? <Notice tone="danger">{t(notice.text)}</Notice> : null}
          <label className={labelClass}><span>{t('확인을 위해')} <code className="break-all rounded-sm bg-head px-1 font-mono">{danger.name}</code> {t('를 입력하세요')}</span><input value={danger.confirmation} onChange={(event) => setDanger({ ...danger, confirmation: event.target.value })} autoComplete="off" className={`${inputClass} font-mono`} /></label>
          <label className="flex items-center gap-2 text-sm text-muted"><input type="checkbox" checked={danger.recurse} onChange={(event) => setDanger({ ...danger, recurse: event.target.checked })} />{t('참조 리소스까지 함께 지우기(recurse)')}</label>
          <div className="flex flex-wrap justify-end gap-2"><button type="button" onClick={() => setDanger(null)} className={buttonClass}>{t('취소')}</button><button type="button" onClick={() => void remove()} disabled={danger.confirmation !== danger.name || saving} className={dangerSolidButtonClass}>{t('삭제')}</button></div>
        </div>
      </section>
    </div> : null}
  </div>;
}
