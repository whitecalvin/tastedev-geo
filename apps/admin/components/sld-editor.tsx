'use client';

import { tabVersion } from '@/lib/servers/tab-binding';

import Link from 'next/link';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useRouter, useSearchParams } from 'next/navigation';
import { AlignLeft, Crosshair, Eye, FileUp, List, LoaderCircle, Palette, RotateCcw, Save, Wand } from 'lucide-react';
import type { ApiErrorBody, NamedResource } from '@/lib/tastegeo/types';
import { catalogHref } from '@/lib/servers/catalog-links';
import { extractResourceList } from '@/lib/tastegeo/resources';
import { findCapabilitiesLayer } from '@/lib/tastegeo/layer-detail';
import { PREVIEW_STYLE, SLD_TEMPLATES, formatXml, guessGeometry, needsFormatting, sldProblem, styleEditorHref, styleNameProblem } from '@/lib/tastegeo/sld-editor';
import { wmsImageLoader } from '@/lib/map/wms-image';
import { highlightXml } from '@/lib/xml-highlight';
import { PageHeader } from '@/components/ui/page-header';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { buttonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { currentActiveId, useServers } from '@/components/servers/server-store';
import { tabKey, useTabDirty } from '@/components/workspace-tabs';
import { useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';
import { LegendPreview } from '@/components/legend-preview';
import { useEditSession } from '@/components/edit-session';
import { CATALOG_VERSION, hasPrivatePlaceholder, sanitizeCatalogText } from '@/lib/catalog-draft';
import { encodeSldDraft, parseSldDraft, sldDraftKey, type SldDraft, type SldDraftScope } from '@/lib/sld-draft';
import { loginPath } from '@/lib/auth/navigation';
import { CLASS_METHODS, RAMPS, attributeNames, classifyQuery, parseClassifyResult, type ClassMethodId, type ClassifyResult, type RampId } from '@/lib/tastegeo/classify';

/**
 * SLD 스타일 편집기 — 왼쪽은 코드, 오른쪽은 고른 레이어로 그린 지도와 범례(관리 화면 고도화 1단계).
 * 주소: /admin/catalog/styles/edit?workspace=<ws>&name=<이름>(전역 스타일은 workspace 없이, 새 스타일은 new=1).
 * 미리보기는 임시 스타일(lib/tastegeo/sld-editor.ts 의 PREVIEW_STYLE)을 미리보기 레이어의 워크스페이스에 올려 그리고, 떠나거나 저장하면 지운다.
 * 단축키: Ctrl+S 저장 · Ctrl+Enter 미리보기 · Tab 들여쓰기(두 칸).
 */

async function readError(response: Response): Promise<string> {
  const body = await response.text().catch(() => '');
  try { return (JSON.parse(body) as ApiErrorBody).message || `HTTP ${response.status}`; } catch {
    const exception = body.match(/<(?:ows:)?(?:ServiceException|ExceptionText)[^>]*>([\s\S]*?)<\//i)?.[1];
    return (exception ?? body).replace(/\s+/g, ' ').trim().slice(0, 300) || `HTTP ${response.status}`;
  }
}

const styleApi = (workspace: string | null, name?: string) => {
  const base = workspace ? '/api/tastegeo/catalog/styles' : '/api/tastegeo/catalog/global-styles';
  const query = workspace ? `?${new URLSearchParams({ workspace })}` : '';
  return `${base}${name ? `/${encodeURIComponent(name)}` : ''}${query}`;
};

export function SldEditor() {
  const { owner } = useEditSession();
  const servers = useServers();
  const params = useSearchParams();
  return <BoundSldEditor key={JSON.stringify([owner, servers.activeId, params.toString()])} />;
}

function BoundSldEditor() {
  const t = useT();
  const params = useSearchParams();
  const router = useRouter();
  const create = params.get('new') === '1';
  const initialWorkspace = params.get('workspace')?.slice(0, 160) || null;
  const initialName = params.get('name')?.slice(0, 160) ?? '';

  const { owner, check: checkSession, expired } = useEditSession();
  const servers = useServers();
  const [workspace, setWorkspaceState] = useState<string | null>(initialWorkspace);
  const [name, setNameState] = useState(initialName);
  const [text, setTextState] = useState('');
  const [original, setOriginal] = useState<string | null>(null);
  const [version, setVersion] = useState<string | null>(null);
  const connectionVersion = tabVersion(params);
  const [draftConnectionVersion, setDraftConnectionVersion] = useState<string | undefined>(connectionVersion);
  const [restored, setRestored] = useState(false);
  const [comparison, setComparison] = useState<{ body: string; version: string | null; missing: boolean } | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [notice, setNotice] = useState<{ tone: 'ok' | 'danger'; text: string } | null>(null);
  const [saving, setSaving] = useState(false);
  const [workspaces, setWorkspaces] = useState<NamedResource[]>([]);
  const [thematic, setThematic] = useTabState('sldEditor.thematicOpen', false, owner);
  const scope: SldDraftScope = { owner, serverId: servers.activeId ?? '', route: tabKey('', '/admin/catalog/styles/edit', new URLSearchParams(params.toString())).key, create };
  const draftKey = sldDraftKey(scope);
  const headers = useMemo(() => ({ 'x-tastegeo-draft-owner': owner, 'x-tastegeo-connection-version': connectionVersion }), [owner, connectionVersion]);
  const readUrl = (place: string | null, style?: string) => {
    const url = styleApi(place, style);
    return style ? `${url}${url.includes('?') ? '&' : '?'}format=sld` : url;
  };
  const persist = (overrides: Partial<SldDraft> = {}) => {
    if (original === null) return;
    const draft: SldDraft = { ...scope, workspace, name, text, baseline: original, version, connectionVersion: draftConnectionVersion, ...overrides };
    try { sessionStorage.setItem(draftKey, encodeSldDraft(draft)); }
    catch { setNotice({ tone: 'danger', text: t('초안을 브라우저에 보관하지 못했습니다. 떠나기 전에 내용을 별도 파일로 보관하세요.') }); }
  };
  // Persist edits synchronously, including the original version. Reopening must
  // never silently relabel an old draft with the latest server version.
  const setText = (value: string) => { setTextState(value); persist({ text: value }); };
  const setName = (value: string) => { setNameState(value); persist({ name: value }); };
  const setWorkspace = (value: string | null) => { setWorkspaceState(value); setVersion(null); setComparison(null); persist({ workspace: value, version: null }); };
  const discard = () => {
    try { sessionStorage.removeItem(draftKey); } catch { /* current memory still resets */ }
    setTextState(original ?? ''); setRestored(false); setComparison(null);
  };

  useEffect(() => {
    if (!servers.activeId) return;
    let alive = true;
    const initialize = async () => {
      try {
        const draft = parseSldDraft(sessionStorage.getItem(draftKey), scope);
        if (draft) {
          if (!alive) return;
          setWorkspaceState(draft.workspace); setNameState(draft.name); setTextState(draft.text);
          setOriginal(draft.baseline); setVersion(draft.version); setDraftConnectionVersion(draft.connectionVersion); setRestored(true);
          return;
        }
      } catch { /* Storage disabled: loading still works, edits report persistence failures. */ }
      try {
        const response = await fetch(readUrl(initialWorkspace, create ? undefined : initialName), { cache: 'no-store', headers });
        if (response.status === 401) { expired(); return; }
        if (!response.ok) throw new Error(await readError(response));
        const value = create ? '' : await response.text();
        if (!alive) return;
        const shown = needsFormatting(value) ? formatXml(value) : value;
        setTextState(create ? SLD_TEMPLATES[1].sld(initialName || 'new_style') : shown);
        setOriginal(shown); setVersion(response.headers.get(CATALOG_VERSION));
      } catch (error) { if (alive) setLoadError(error instanceof Error ? error.message : t('스타일을 불러오지 못했습니다.')); }
    };
    void initialize();
    return () => { alive = false; };
  // This instance is keyed by owner/server/route; initialization runs once.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [draftKey, servers.activeId]);

  useEffect(() => {
    let alive = true;
    fetch('/api/tastegeo/workspaces', { cache: 'no-store', headers })
      .then((response) => { if (response.status === 401) expired(); return response.ok ? response.json() as Promise<NamedResource[]> : []; })
      .then((list) => { if (alive) setWorkspaces(list); }).catch(() => undefined);
    return () => { alive = false; };
  }, [headers, expired]);

  const dirty = original !== null && text !== original;
  useTabDirty(dirty);
  const compare = async () => {
    if (!(await checkSession())) return;
    try {
      const response = await fetch(readUrl(workspace, create ? undefined : name), { cache: 'no-store', headers });
      if (response.status === 401) { expired(); return; }
      if (response.status === 409) { await checkSession(); return; }
      if (response.status === 404) { setComparison({ missing: true, body: '', version: null }); return; }
      if (!response.ok) throw new Error(await readError(response));
      const value = await response.text();
      setComparison({ missing: false, body: sanitizeCatalogText(create ? value : needsFormatting(value) ? formatXml(value) : value), version: response.headers.get(CATALOG_VERSION) });
    } catch (error) { setNotice({ tone: 'danger', text: error instanceof Error ? error.message : t('현재 데이터를 확인하지 못했습니다.') }); }
  };
  const rebase = () => {
    if (!comparison?.version || comparison.missing) return;
    const baseline = create ? '' : comparison.body;
    setDraftConnectionVersion(connectionVersion); setOriginal(baseline); setVersion(comparison.version); setComparison(null);
    persist({ baseline, version: comparison.version, connectionVersion });
    setNotice({ tone: 'ok', text: t('현재 기준으로 초안을 다시 준비했습니다. 저장 시점에 다시 검사합니다.') });
  };
  const save = async () => {
    if (saving || !(await checkSession())) return;
    if (draftConnectionVersion !== connectionVersion) { setNotice({ tone: 'danger', text: t('초안의 실행 대상이 변경되었습니다. 현재 데이터 비교 후 저장 기준을 명시적으로 갱신하세요.') }); return; }
    if (!version) { setNotice({ tone: 'danger', text: t('현재 데이터를 비교하고 안전한 저장 기준을 확인하세요.') }); return; }
    if (hasPrivatePlaceholder(text)) { setNotice({ tone: 'danger', text: t('초안에 보관하지 않은 비밀 값을 다시 입력하세요.') }); return; }
    const problem = (create ? styleNameProblem(name) : null) ?? sldProblem(text, new DOMParser());
    if (problem) { setNotice({ tone: 'danger', text: problem }); return; }
    setSaving(true); setNotice(null);
    try {
      const response = await fetch(styleApi(workspace, create ? undefined : name), {
        method: create ? 'POST' : 'PUT',
        headers: { ...headers, 'content-type': 'application/json', 'x-tastegeo-catalog-draft': '1', [CATALOG_VERSION]: version },
        body: JSON.stringify({ ...(create ? { name: name.trim() } : {}), payload: text }),
      });
      if (response.status === 401) { expired(); return; }
      if (response.status === 409) { if (!(await checkSession())) return; }
      if ([404, 409, 412, 428].includes(response.status)) throw new Error(t('서버 데이터가 바뀌었거나 삭제됐습니다. 초안을 보존했습니다. 현재 스타일을 비교하세요.'));
      if (!response.ok) throw new Error(await readError(response));
      setOriginal(text); setVersion(null); setRestored(false); setComparison(null);
      try { sessionStorage.removeItem(draftKey); } catch { /* no raw secret is persisted */ }
      setNotice({ tone: 'ok', text: t('스타일 {0}{1} 을(를) 저장했습니다. 추가 편집 전 현재 데이터를 비교하세요.', workspace ? `${workspace}:` : '', name.trim()) });
      if (create) router.replace(styleEditorHref({ workspace, name: name.trim() }));
    } catch (error) {
      setNotice({ tone: 'danger', text: error instanceof Error ? t('저장하지 못했습니다 — {0}', error.message) : t('저장하지 못했습니다.') });
    } finally { setSaving(false); }
  };

  const loadFile = (file: File) => { void file.text().then((value) => setText(value)); };

  const title = create ? t('새 스타일') : `${workspace ? `${workspace}:` : ''}${initialName}`;
  const listHref = workspace ? catalogHref('styles', { workspace }) : catalogHref('global-styles', {});

  return (
    <div className="flex flex-col gap-6">
      <PageHeader eyebrow={workspace ? t('카탈로그 › 스타일 · {0}', workspace) : t('카탈로그 › 전역 스타일')} title={`${title}${dirty ? ' •' : ''}`} description={t('SLD 를 고치고 오른쪽 지도에서 바로 확인합니다. Ctrl+S 저장 · Ctrl+Enter 미리보기.')}>
        <Link href={listHref} className={buttonClass}><List size={14} aria-hidden="true" />{t('목록')}</Link>
        <button type="button" onClick={() => setThematic((open) => !open)} aria-pressed={thematic} className={buttonClass}><Palette size={14} aria-hidden="true" />{t('주제도 만들기')}</button>
        <button type="button" onClick={() => void save()} disabled={saving || (!dirty && !create) || original === null} className={primaryButtonClass}>
          {saving ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <Save size={14} aria-hidden="true" />}{t('저장')}</button>
      </PageHeader>

      {restored ? <Notice tone="warning">{t('본인 계정의 SLD 초안을 복원했습니다. 현재 스타일과 비교한 뒤 저장하세요.')}</Notice> : null}
      <div className="flex flex-wrap gap-2">
        <button type="button" onClick={() => void compare()} disabled={saving || original === null} className={buttonClass}>{t('현재 스타일 비교')}</button>
        <button type="button" onClick={() => router.push(loginPath(window.location.pathname + window.location.search))} className={buttonClass}>{t('재로그인')}</button>
      </div>
      {comparison ? <Section title={t('현재 서버 스타일')}>
        {comparison.missing ? <Notice tone="danger">{t('서버에서 스타일이 삭제됐습니다. 초안을 자동으로 재생성하지 않습니다.')}</Notice> : <>
          <pre className="max-h-64 overflow-auto whitespace-pre-wrap break-all text-xs">{comparison.body}</pre>
          <button type="button" onClick={rebase} disabled={!comparison.version || saving} className={buttonClass}>{t('현재 기준으로 초안 다시 준비')}</button>
          {!comparison.version ? <Notice tone="warning">{t('이 서버는 안전한 저장 기준을 제공하지 않습니다.')}</Notice> : null}
        </>}
      </Section> : null}
      {loadError ? <Notice tone="danger" title={t('스타일을 불러오지 못했습니다')}>{loadError}</Notice> : null}
      {notice ? <Notice tone={notice.tone} onClose={() => setNotice(null)}>{t(notice.text)}</Notice> : null}

      {create ? (
        <div className="grid gap-4 sm:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
          <label className={labelClass}>{t('이름')}<input value={name} onChange={(event) => setName(event.target.value)} className={`${inputClass} font-mono`} placeholder="road_line" autoFocus /></label>
          <label className={labelClass}>{t('둘 곳')}<select value={workspace ?? ''} onChange={(event) => setWorkspace(event.target.value || null)} className={inputClass}>
              <option value="">{t('전역 스타일(워크스페이스 밖)')}</option>
              {workspaces.map((one) => <option key={one.name} value={one.name}>{t('워크스페이스')} {one.name}</option>)}
            </select>
          </label>
        </div>
      ) : null}

      {thematic ? (
        <ThematicPanel
          disabled={original === null || saving}
          onApply={(sld) => {
            setText(sld);
            setNotice({ tone: 'ok', text: t('주제도 SLD 를 편집기에 넣었습니다. 저장하기 전에 미리보기로 확인하세요.') });
            window.setTimeout(() => window.dispatchEvent(new Event('sld-preview')), 0);
          }}
        />
      ) : null}

      <div className="grid gap-6 xl:grid-cols-[minmax(0,1.15fr)_minmax(0,1fr)]">
        <CodePane
          text={text}
          onChange={setText}
          disabled={original === null || saving}
          onSave={() => void save()}
          onTemplate={(id) => setText(SLD_TEMPLATES.find((one) => one.id === id)!.sld(name.trim() || initialName || 'style'))}
          onFile={loadFile}
          onRevert={original !== null && dirty ? discard : null}
        />
        <PreviewPane text={text} styleWorkspace={workspace} workspaces={workspaces} />
      </div>
    </div>
  );
}

/**
 * `ref` 의 위쪽부터 그것을 담은 스크롤 영역(없으면 창)의 아래까지 남은 높이 — 아래 안내 한 줄 몫(3rem)을 뺀다.
 * 창 · 영역 크기가 바뀌면 다시 잰다. 너무 좁으면 16rem 을 지킨다.
 */
function useFitHeight(ref: React.RefObject<HTMLElement | null>): number {
  const [height, setHeight] = useState(480);
  useEffect(() => {
    const element = ref.current;
    if (!element) return;
    let container: HTMLElement | null = element.parentElement;
    while (container && !/(auto|scroll)/.test(getComputedStyle(container).overflowY)) container = container.parentElement;
    const measure = () => {
      // 영역을 맨 위로 올렸을 때의 편집기 위쪽 — 스크롤한 만큼을 되돌려 잰다.
      const top = element.getBoundingClientRect().top + (container ? container.scrollTop : window.scrollY);
      const bottom = container ? container.getBoundingClientRect().bottom : window.innerHeight;
      setHeight(Math.max(256, Math.floor(bottom - top - 48)));
    };
    measure();
    const observer = new ResizeObserver(measure);
    if (container) observer.observe(container);
    window.addEventListener('resize', measure);
    return () => { observer.disconnect(); window.removeEventListener('resize', measure); };
  }, [ref]);
  return height;
}

/** 코드 칸 — 구문 강조 · 줄 번호 · Tab 들여쓰기 · 단축키 · 템플릿 · 파일 열기. */
function CodePane({ text, onChange, disabled, onSave, onTemplate, onFile, onRevert }: {
  text: string; onChange: (value: string) => void; disabled: boolean; onSave: () => void;
  onTemplate: (id: (typeof SLD_TEMPLATES)[number]['id']) => void; onFile: (file: File) => void; onRevert: (() => void) | null;
}) {
  const t = useT();
  const areaRef = useRef<HTMLTextAreaElement>(null);
  const gutterRef = useRef<HTMLDivElement>(null);
  const highlightRef = useRef<HTMLPreElement>(null);
  const frameRef = useRef<HTMLDivElement>(null);
  const height = useFitHeight(frameRef);
  const highlighted = useMemo(() => highlightXml(text), [text]);
  const [cursor, setCursor] = useState({ line: 1, column: 1 });
  const lines = text.split('\n').length;
  const [check, setCheck] = useState<string | null>(null);

  useEffect(() => {
    const timer = window.setTimeout(() => setCheck(text ? sldProblem(text, new DOMParser()) : null), 400);
    return () => window.clearTimeout(timer);
  }, [text]);

  const track = () => {
    const area = areaRef.current; if (!area) return;
    const before = area.value.slice(0, area.selectionStart);
    setCursor({ line: before.split('\n').length, column: before.length - before.lastIndexOf('\n') });
  };

  const onKeyDown = (event: React.KeyboardEvent<HTMLTextAreaElement>) => {
    const area = event.currentTarget;
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') { event.preventDefault(); onSave(); return; }
    if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') { event.preventDefault(); window.dispatchEvent(new Event('sld-preview')); return; }
    if (event.key === 'Tab' && !event.ctrlKey && !event.altKey) {
      event.preventDefault();
      const { selectionStart: start, selectionEnd: end, value } = area;
      const next = event.shiftKey
        ? value.slice(0, start).replace(/ {1,2}$/, '') + value.slice(end)
        : `${value.slice(0, start)}  ${value.slice(end)}`;
      const caret = event.shiftKey ? Math.max(0, start - (value.slice(0, start).match(/ {1,2}$/)?.[0].length ?? 0)) : start + 2;
      onChange(next);
      requestAnimationFrame(() => { area.selectionStart = area.selectionEnd = caret; track(); });
    }
  };

  return (
    <Section title="SLD" aside={t('{0}줄 {1}칸 · {2}줄', cursor.line, cursor.column, lines)}>
      <div className="mb-2 flex flex-wrap items-center gap-2">
        <span className="flex items-center gap-1 text-xs text-muted"><Wand size={13} aria-hidden="true" />{t('템플릿')}</span>
        {SLD_TEMPLATES.map((one) => (
          <button key={one.id} type="button" disabled={disabled} onClick={() => onTemplate(one.id)} className={`${buttonClass} !h-8 !px-2.5 text-xs`} title={t('{0} 스타일로 바꾸기(지금 코드는 사라집니다)', one.label)}>{t(one.label)}</button>
        ))}
        <label className={`${buttonClass} !h-8 cursor-pointer !px-2.5 text-xs`}>
          <FileUp size={13} aria-hidden="true" />{t('파일 열기')}<input type="file" accept=".sld,.xml,application/xml,text/xml" className="sr-only" onChange={(event) => { const file = event.target.files?.[0]; if (file) onFile(file); event.target.value = ''; }} />
        </label>
        <button type="button" disabled={disabled || !text} onClick={() => onChange(formatXml(text))} className={`${buttonClass} !h-8 !px-2.5 text-xs`} title={t('요소마다 한 줄 · 두 칸 들여쓰기')}><AlignLeft size={13} aria-hidden="true" />{t('줄 맞춤')}</button>
        {onRevert ? <button type="button" onClick={onRevert} className={`${buttonClass} !h-8 !px-2.5 text-xs`}><RotateCcw size={13} aria-hidden="true" />{t('저장한 내용으로')}</button> : null}
      </div>
      {/* 높이는 편집기를 담은 스크롤 영역의 남은 높이에 맞춘다(useFitHeight). */}
      <div ref={frameRef} style={{ height }} className="flex overflow-hidden rounded-md border border-line bg-[var(--bg-deep)] font-mono text-xs leading-5">
        <div ref={gutterRef} aria-hidden="true" className="select-none overflow-hidden border-r border-line px-2 py-2 text-right text-muted">
          {Array.from({ length: lines }, (_, index) => <div key={index}>{index + 1}</div>)}
        </div>
        {/* 서식 있는 편집: 구문 강조(lib/xml-highlight.ts)를 뒤에 깔고, 위의 편집 칸은 글자만 투명하게 둔다. */}
        <div className="relative min-w-0 flex-1">
          <pre ref={highlightRef} aria-hidden="true"
            className="pointer-events-none absolute inset-0 m-0 overflow-hidden whitespace-pre px-3 py-2 text-[var(--ink-soft)] [tab-size:2]"
            dangerouslySetInnerHTML={{ __html: `${highlighted}\n ` }} />
          <textarea
            ref={areaRef}
            value={text}
            disabled={disabled}
            onChange={(event) => { onChange(event.target.value); track(); }}
            onKeyDown={onKeyDown}
            onKeyUp={track}
            onClick={track}
            onScroll={(event) => {
              const { scrollTop, scrollLeft } = event.currentTarget;
              if (gutterRef.current) gutterRef.current.scrollTop = scrollTop;
              if (highlightRef.current) { highlightRef.current.scrollTop = scrollTop; highlightRef.current.scrollLeft = scrollLeft; }
            }}
            spellCheck={false}
            wrap="off"
            aria-label={t('SLD 코드')}
            className="absolute inset-0 h-full w-full resize-none overflow-auto whitespace-pre bg-transparent px-3 py-2 text-transparent caret-[var(--ink)] outline-none [tab-size:2] selection:bg-accent/30 selection:text-transparent"
          />
        </div>
      </div>
      <p className={`mt-2 text-xs ${check ? 'text-danger' : 'text-muted'}`}>{disabled ? t('불러오는 중…') : check ?? t('XML 꼴이 올바릅니다. 서버가 저장 · 미리보기할 때 SLD 를 다시 검사합니다.')}</p>
    </Section>
  );
}

/**
 * 주제도 만들기 — 미리보기에서 고른 레이어의 속성 하나를 계급으로 나눠(서버 sldService) 계급별 색을 칠한 SLD 를 만든다.
 * 고른 조건과 결과는 탭에 남고, 「편집기에 넣기」로 지금 코드를 바꾼다(저장 전이면 「저장한 내용으로」로 되돌린다).
 */
function ThematicPanel({ disabled, onApply }: { disabled: boolean; onApply: (sld: string) => void }) {
  const { owner } = useEditSession();
  const t = useT();
  const [previewWorkspace] = useTabState<string>('sldEditor.previewWorkspace', '', owner);
  const [previewLayer] = useTabState('sldEditor.previewLayer', '', owner);
  const layer = previewWorkspace && previewLayer ? `${previewWorkspace}:${previewLayer}` : '';
  const [attributes, setAttributes] = useState<string[] | null>(null);
  const [attribute, setAttribute] = useTabState('sldEditor.thematic.attribute', '', owner);
  const [method, setMethod] = useTabState<ClassMethodId>('sldEditor.thematic.method', 'equalInterval', owner);
  const [intervals, setIntervals] = useTabState('sldEditor.thematic.intervals', 5, owner);
  const [ramp, setRamp] = useTabState<RampId>('sldEditor.thematic.ramp', 'red', owner);
  const [startColor, setStartColor] = useTabState('sldEditor.thematic.start', '#ffffcc', owner);
  const [endColor, setEndColor] = useTabState('sldEditor.thematic.end', '#800026', owner);
  const [reverse, setReverse] = useTabState('sldEditor.thematic.reverse', false, owner);
  const [result, setResult] = useTabState<(ClassifyResult & { layer: string }) | null>('sldEditor.thematic.result', null, owner);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);

  // 고른 레이어의 속성 — 견본 피처에서 이름을 모은다(숫자 속성이 앞).
  useEffect(() => {
    if (!layer) return;
    let alive = true;
    fetch(`/api/tastegeo/features?${new URLSearchParams({ layer, count: '50' })}`, { cache: 'no-store' })
      .then((response) => (response.ok ? response.json() : null))
      .then((value: unknown) => {
        if (!alive) return;
        const names = attributeNames(value);
        setAttributes(names);
        setAttribute((current) => (current && names.includes(current) ? current : names[0] ?? ''));
      })
      .catch(() => { if (alive) setAttributes([]); });
    return () => { alive = false; };
  }, [layer, setAttribute]);

  const run = async () => {
    const query = classifyQuery({ layer, attribute, method, intervals, ramp, reverse, startColor, endColor });
    if (!query) { setProblem(t('분류 조건이 올바르지 않습니다.')); return; }
    setBusy(true); setProblem(null);
    try {
      query.set('layer', layer);
      const response = await fetch(`/api/tastegeo/sldservice?${query}`, { cache: 'no-store' });
      if (!response.ok) { setProblem(await readError(response)); return; }
      const parsed = parseClassifyResult(await response.json());
      if (!parsed) { setProblem(t('서버의 분류 결과를 읽지 못했습니다.')); return; }
      setResult({ ...parsed, layer });
    } catch (error) {
      setProblem(error instanceof Error ? error.message : String(error));
    } finally { setBusy(false); }
  };

  const unique = method === 'uniqueInterval';
  return (
    <Section title={t('주제도 만들기')} description={t('미리보기에서 고른 레이어의 속성 값을 계급으로 나눠 계급마다 색을 칠한 SLD 를 만듭니다. 서버가 그 레이어의 피처(최대 10만 개)를 읽어 나눕니다.')}>
      {!layer ? <Notice tone="warning">{t('오른쪽 미리보기에서 워크스페이스와 레이어를 먼저 고르세요.')}</Notice> : (
        <div className="flex flex-col gap-4">
          {problem ? <Notice tone="danger" onClose={() => setProblem(null)}>{t(problem)}</Notice> : null}
          <div className="grid items-end gap-3 sm:grid-cols-2 lg:grid-cols-[repeat(4,minmax(0,1fr))_auto]">
            <label className={labelClass}>{t('속성')} <span className="font-mono text-xs font-normal text-muted">{layer}</span>
              <select value={attribute} onChange={(event) => setAttribute(event.target.value)} className={`${inputClass} font-mono`} disabled={!attributes?.length}>
                {attributes === null ? <option value="">{t('불러오는 중…')}</option> : attributes.length === 0 ? <option value="">{t('속성이 없습니다')}</option> : attributes.map((name) => <option key={name} value={name}>{name}</option>)}
              </select>
            </label>
            <label className={labelClass}>{t('나누는 방법')}
              <select value={method} onChange={(event) => setMethod(event.target.value as ClassMethodId)} className={inputClass}>
                {CLASS_METHODS.map((one) => <option key={one.id} value={one.id}>{t(one.label)}</option>)}
              </select>
            </label>
            <label className={labelClass}>{t('계급 수')}
              <input type="number" min={1} max={20} value={intervals} disabled={unique} onChange={(event) => setIntervals(Math.min(20, Math.max(1, Number.parseInt(event.target.value, 10) || 1)))} className={inputClass} title={unique ? t('고유값은 값마다 한 계급입니다(최대 64개).') : undefined} />
            </label>
            <label className={labelClass}>{t('색 단계')}
              <select value={ramp} onChange={(event) => setRamp(event.target.value as RampId)} className={inputClass}>
                {RAMPS.map((one) => <option key={one.id} value={one.id}>{t(one.label)}</option>)}
              </select>
            </label>
            <button type="button" onClick={() => void run()} disabled={busy || disabled || !attribute} className={primaryButtonClass}>
              {busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <Palette size={14} aria-hidden="true" />}{t('분류하기')}
            </button>
          </div>
          <div className="flex flex-wrap items-center gap-4 text-sm">
            {ramp === 'custom' ? (
              <>
                <label className="flex items-center gap-2">{t('시작 색')}<input type="color" value={startColor} onChange={(event) => setStartColor(event.target.value)} aria-label={t('시작 색')} /></label>
                <label className="flex items-center gap-2">{t('끝 색')}<input type="color" value={endColor} onChange={(event) => setEndColor(event.target.value)} aria-label={t('끝 색')} /></label>
              </>
            ) : null}
            <label className="flex items-center gap-2"><input type="checkbox" checked={reverse} onChange={(event) => setReverse(event.target.checked)} />{t('색 순서 뒤집기')}</label>
          </div>
          {result && result.layer === layer ? (
            <div className="flex flex-col gap-2">
              <ul aria-label={t('계급')} className="flex flex-col divide-y divide-line rounded-md border border-line text-sm">
                {result.rules.map((rule) => (
                  <li key={rule.filter} className="flex items-center gap-3 px-3 py-1.5">
                    <span aria-hidden="true" className="size-4 shrink-0 rounded-sm border border-line" style={{ background: rule.color }} />
                    <span className="min-w-0 flex-1 truncate font-mono text-xs">{rule.title}</span>
                    <span className="num text-xs text-muted">{t('{0}개', rule.count)}</span>
                  </li>
                ))}
              </ul>
              <div>
                <button type="button" onClick={() => onApply(result.sld)} disabled={disabled} className={buttonClass}><Wand size={14} aria-hidden="true" />{t('편집기에 넣기')}</button>
              </div>
            </div>
          ) : null}
        </div>
      )}
    </Section>
  );
}

/** 미리보기 — 고른 레이어를 편집 중인 SLD(임시 스타일)로 그린 지도와 범례. */
function PreviewPane({ text, styleWorkspace, workspaces }: { text: string; styleWorkspace: string | null; workspaces: NamedResource[] }) {
  const { owner, check: checkSession, expired } = useEditSession();
  const connectionId = useServers().activeId;
  const headers = useMemo(() => ({ 'x-tastegeo-draft-owner': owner, 'x-tastegeo-connection': connectionId ?? '' }), [owner, connectionId]);
  const previewNameRef = useRef<string | null>(null);
  const [previewName, setPreviewName] = useState('');
  const t = useT();
  // 미리볼 워크스페이스 · 레이어는 탭에 남는다. 임시 스타일은 화면을 떠나면 지우므로 미리보기 판(version)은 남기지 않는다.
  const [workspace, setWorkspace] = useTabState<string>('sldEditor.previewWorkspace', styleWorkspace ?? '', owner);
  const [layers, setLayers] = useState<NamedResource[]>([]);
  const [layer, setLayer] = useTabState('sldEditor.previewLayer', '', owner);
  const [bbox, setBbox] = useState<[number, number, number, number] | null>(null);
  const [version, setVersion] = useState(0);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [mapError, setMapError] = useState('');
  const uploaded = useRef<string | null>(null);
  // 임시 스타일이 올라간 워크스페이스(그리기용 — ref 는 정리용).
  const [previewAt, setPreviewAt] = useState<string | null>(null);

  useEffect(() => { if (!workspace && workspaces[0]) queueMicrotask(() => setWorkspace(styleWorkspace ?? workspaces[0].name)); }, [workspace, workspaces, styleWorkspace, setWorkspace]);

  useEffect(() => {
    if (!workspace) return;
    let alive = true;
    fetch(`/api/tastegeo/catalog/layers?${new URLSearchParams({ workspace })}`, { cache: 'no-store', headers })
      .then((response) => (response.ok ? response.json() : null))
      .then((payload) => {
        if (!alive) return;
        const list = payload ? extractResourceList('layers', payload) : [];
        setLayers(list);
        setLayer((current) => (list.some((one) => one.name === current) ? current : list[0]?.name ?? ''));
      })
      .catch(() => { if (alive) setLayers([]); });
    return () => { alive = false; };
  }, [workspace, setLayer, headers]);

  // 범위는 WMS Capabilities 에서(레이어 상세와 같은 규칙).
  useEffect(() => {
    if (!workspace || !layer) return;
    let alive = true;
    fetch('/api/tastegeo/services/wms?view=capabilities', { cache: 'no-store', headers })
      .then((response) => (response.ok ? response.text() : ''))
      .then((xml) => { if (alive) setBbox(xml ? findCapabilitiesLayer(xml, workspace, layer, new DOMParser())?.bbox ?? null : null); })
      .catch(() => undefined);
    return () => { alive = false; };
  }, [workspace, layer, headers]);

  // 임시 스타일 지우기 — 다른 워크스페이스로 옮기거나 화면을 떠날 때.
  const removeUploaded = useCallback((keepalive = false) => {
    const where = uploaded.current;
    if (!where) return;
    uploaded.current = null;
    setPreviewAt(null);
    if (previewNameRef.current) void fetch(styleApi(where, previewNameRef.current), { method: 'DELETE', keepalive, headers }).catch(() => undefined);
  }, [headers]);
  useEffect(() => {
    const leave = () => removeUploaded(true);
    window.addEventListener('pagehide', leave);
    return () => { window.removeEventListener('pagehide', leave); removeUploaded(true); };
  }, [removeUploaded]);
  useEffect(() => { if (uploaded.current && uploaded.current !== workspace) removeUploaded(); }, [workspace, removeUploaded]);

  const preview = useCallback(async () => {
    if (!(await checkSession()) || !connectionId || currentActiveId() !== connectionId) return;
    const target = previewNameRef.current ?? `${PREVIEW_STYLE}-${crypto.randomUUID()}`;
    previewNameRef.current = target;
    const found = sldProblem(text, new DOMParser());
    if (found) { setProblem(found); return; }
    if (!workspace || !layer) { setProblem(t('미리볼 레이어를 고르세요.')); return; }
    setBusy(true); setProblem(null);
    try {
      const update = () => fetch(styleApi(workspace, target), { method: 'PUT', headers: { ...headers, 'content-type': 'application/json' }, body: JSON.stringify({ payload: text }) });
      // GeoServer can return 400 for PUT to a missing style. Resolve creation first;
      // GET also recovers a creation whose response was lost without overwriting another name.
      let response = await fetch(styleApi(workspace, target), { cache: 'no-store', headers });
      if (currentActiveId() !== connectionId) return;
      if (response.ok) response = await update();
      if (response.status === 404 && currentActiveId() === connectionId) {
        response = await fetch(styleApi(workspace), { method: 'POST', headers: { ...headers, 'content-type': 'application/json' }, body: JSON.stringify({ name: target, payload: text }) });
      }
      if (currentActiveId() !== connectionId) return;
      if (response.status === 401) { expired(); return; }
      if (response.status === 409 && !(await checkSession())) return;
      if (!response.ok) throw new Error(await readError(response));
      uploaded.current = workspace;
      setPreviewName(target);
      setPreviewAt(workspace);
      setVersion((current) => current + 1);
    } catch (error) {
      setProblem(error instanceof Error ? t('서버가 이 SLD 를 받지 않았습니다 — {0}', error.message) : t('미리보기를 만들지 못했습니다.'));
    } finally {
      setBusy(false);
    }
  }, [text, workspace, layer, t, headers, connectionId, checkSession, expired]);

  useEffect(() => {
    const run = () => { void preview(); };
    window.addEventListener('sld-preview', run);
    return () => window.removeEventListener('sld-preview', run);
  }, [preview]);

  const qualified = workspace && layer ? `${workspace}:${layer}` : '';
  const style = version > 0 && previewAt ? `${previewAt}:${previewName}` : '';
  const hint = guessGeometry(text);

  return (
    <Section title={t('미리보기')} aside={version > 0 ? t('편집한 스타일') : t('레이어의 기본 스타일')}>
      <div className="mb-3 grid gap-2 sm:grid-cols-[minmax(0,1fr)_minmax(0,1fr)_auto]">
        <label className={labelClass}><span className="text-xs font-normal text-muted">{t('워크스페이스')}</span>
          <select value={workspace} onChange={(event) => { setWorkspace(event.target.value); setVersion(0); }} disabled={Boolean(styleWorkspace)} className={inputClass}>
            {workspaces.map((one) => <option key={one.name} value={one.name}>{one.name}</option>)}
          </select>
        </label>
        <label className={labelClass}><span className="text-xs font-normal text-muted">{t('레이어')}{hint ? t(' ({0} 스타일)', hint === 'point' ? t('점') : hint === 'line' ? t('선') : hint === 'polygon' ? t('면') : t('래스터')) : ''}</span>
          <select value={layer} onChange={(event) => setLayer(event.target.value)} className={inputClass}>
            {layers.length ? layers.map((one) => <option key={one.name} value={one.name}>{one.name}</option>) : <option value="">{t('레이어 없음')}</option>}
          </select>
        </label>
        <button type="button" onClick={() => void preview()} disabled={busy || !layer} className={`${primaryButtonClass} self-end`} title="Ctrl+Enter">
          {busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <Eye size={14} aria-hidden="true" />}{t('미리보기')}</button>
      </div>
      {problem ? <Notice tone="danger">{t(problem)}</Notice> : null}
      {qualified ? <PreviewMap connectionId={connectionId} layer={qualified} style={style} version={version} bbox={bbox} onError={setMapError} /> : <p className="text-sm text-muted">{t('미리볼 레이어가 없습니다. 이 워크스페이스에 레이어를 먼저 게시하세요.')}</p>}
      {mapError ? <Notice tone="danger">{t(mapError)}</Notice> : null}
      {qualified ? (
        <div className="mt-3">
          <p className="mb-1 text-xs text-muted">{t('범례')}</p>
          <LegendPreview
            url={`/api/tastegeo/map?${new URLSearchParams({ SERVICE: 'WMS', VERSION: '1.3.0', REQUEST: 'GetLegendGraphic', FORMAT: 'image/png', LAYER: qualified, ...(style ? { STYLE: style } : {}), _: String(version) })}`}
            name={layer}
          />
        </div>
      ) : null}
      <p className="mt-3 text-xs text-muted">{t('미리보기는 워크스페이스에 임시 스타일')} <code className="font-mono break-all">{previewName || PREVIEW_STYLE}</code> {t('을 잠깐 올려 그리고, 화면을 떠나면 지웁니다.')}</p>
    </Section>
  );
}

function PreviewMap({ connectionId, layer, style, version, bbox, onError }: { connectionId: string | null; layer: string; style: string; version: number; bbox: [number, number, number, number] | null; onError: (message: string) => void }) {
  const t = useT();
  const element = useRef<HTMLDivElement>(null);
  const sourceRef = useRef<import('ol/source/ImageWMS').default | null>(null);
  const fitRef = useRef<((box: [number, number, number, number]) => void) | null>(null);
  const [ready, setReady] = useState(false);

  useEffect(() => {
    let disposed = false;
    let map: import('ol/Map').default | null = null;
    let loader: ReturnType<typeof wmsImageLoader> | null = null;
    const current = () => !disposed && Boolean(connectionId) && currentActiveId() === connectionId;
    Promise.all([import('ol/Map'), import('ol/View'), import('ol/layer/Image'), import('ol/source/ImageWMS'), import('ol/control'), import('ol/proj')]).then(([MapModule, ViewModule, ImageLayerModule, ImageWMSModule, controlModule, projModule]) => {
      if (!current() || !element.current) return;
      const source = new ImageWMSModule.default({ url: '/api/tastegeo/map', params: { LAYERS: layer, STYLES: '', FORMAT: 'image/png', TRANSPARENT: true }, ratio: 1, serverType: 'geoserver' });
      loader = wmsImageLoader((message) => { if (current()) onError(message); }, {
        headers: { 'x-tastegeo-connection': connectionId ?? '' }, isCurrent: current,
      });
      source.setImageLoadFunction(loader);
      source.on('imageloadstart', () => { if (current()) onError(''); });
      const view = new ViewModule.default({ center: [14135126, 4518366], zoom: 7, projection: 'EPSG:3857' });
      map = new MapModule.default({ target: element.current, layers: [new ImageLayerModule.default({ source })], view, controls: controlModule.defaults({ attribution: false, rotate: false }) });
      fitRef.current = (box) => {
        const extent = projModule.transformExtent(box, 'EPSG:4326', 'EPSG:3857');
        if (extent.every(Number.isFinite) && extent[2] > extent[0] && extent[3] > extent[1]) view.fit(extent, { padding: [16, 16, 16, 16], maxZoom: 18 });
      };
      sourceRef.current = source;
      setReady(true);
    });
    return () => { disposed = true; loader?.cancel(); map?.setTarget(undefined); sourceRef.current = null; };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- 레이어가 바뀔 때만 지도를 새로 만든다(onError 는 부모의 setState)
  }, [layer, connectionId]);

  useEffect(() => { sourceRef.current?.updateParams({ LAYERS: layer, STYLES: style, V: version }); }, [ready, layer, style, version]);
  useEffect(() => { if (ready && bbox) fitRef.current?.(bbox); }, [ready, bbox]);

  return (
    <div className="relative">
      <div ref={element} className="h-[22rem] w-full overflow-hidden rounded border border-line bg-[var(--bg-deep)]" aria-label={t('{0} 미리보기 지도', layer)} />
      {bbox ? (
        <button type="button" onClick={() => fitRef.current?.(bbox)} className="absolute right-2 top-2 grid size-8 place-items-center rounded bg-surface text-muted shadow hover:text-ink" title={t('레이어 범위로')} aria-label={t('레이어 범위로')}>
          <Crosshair size={15} aria-hidden="true" />
        </button>
      ) : null}
    </div>
  );
}
