'use client';

import { useRouter, useSearchParams } from 'next/navigation';
import { useCallback, useEffect, useRef, useState } from 'react';
import Link from 'next/link';
import { CircleCheck, ClipboardPaste, CopyPlus, ClipboardCheck, GitCompare, Pencil, PlugZap, Plus, RefreshCw, RotateCcw, Trash2, CircleAlert } from 'lucide-react';
import { AUTH_LABELS, AUTH_MODES, KIND_LABELS, SERVER_KINDS, URL_EXAMPLES, type AuthMode, type ServerConnectionView, type ServerKind } from '@/lib/servers/kinds';
import { PageHeader } from '@/components/ui/page-header';
import { EmptyState, Section } from '@/components/ui/section';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { Notice } from '@/components/ui/notice';
import { Badge } from '@/components/ui/badge';
import {
  buttonClass, dangerSolidButtonClass, dialogClass, iconButtonClass, inputClass, labelClass, primaryButtonClass,
} from '@/lib/ui';
import { KindIcon, StatusDot } from './server-badges';
import { copyServer, pasteServer, probeAllServers, probeServer, refreshServers, selectServer, useServers } from './server-store';
import { useT } from '@/lib/i18n/client';

type Draft = { id: string | null; revision?: string; name: string; kind: ServerKind; baseUrl: string; authMode: AuthMode; username: string; secret: string; timeoutMs: number; hasSecret: boolean };

// 종류별 기본 인증 — GeoServer REST 는 Basic(계정 · 비밀번호, 갓 설치하면 admin / geoserver), TASTEGEO 는 Bearer 토큰.
// 종류를 바꾸면 인증이 앞 종류의 기본값 그대로일 때만 따라 바꾼다(직접 고른 것은 두기).
const DEFAULT_AUTH: Record<ServerKind, AuthMode> = { tastegeo: 'bearer', geoserver: 'basic' };

const EMPTY: Draft = { id: null, name: '', kind: 'tastegeo', baseUrl: '', authMode: 'bearer', username: 'admin', secret: '', timeoutMs: 10_000, hasSecret: false };

function draftFrom(one: ServerConnectionView): Draft {
  return { id: one.id, revision: one.revision, name: one.name, kind: one.kind, baseUrl: one.baseUrl, authMode: one.authMode, username: one.username || 'admin', secret: '', timeoutMs: one.timeoutMs, hasSecret: one.hasSecret };
}

async function send(path: string, method: string, body?: unknown, revision?: string): Promise<{ ok: boolean; body: Record<string, unknown> }> {
  const response = await fetch(path, { method, headers: { 'content-type': 'application/json', ...(revision ? { 'if-match': revision } : {}) }, body: body === undefined ? undefined : JSON.stringify(body) });
  const parsed = response.status === 204 ? {} : await response.json().catch(() => ({}));
  return { ok: response.ok, body: parsed as Record<string, unknown> };
}

/** 연결 관리 — 사용자 연결은 편집 가능, 기본 연결과 기존 override는 읽기 전용. */
export function ServerManager() {
  const t = useT();
  const router = useRouter();
  const servers = useServers();
  const [draft, setDraft] = useState<Draft | null>(null);
  const [testing, setTesting] = useState(false);
  const [testResult, setTestResult] = useState<{ ok: boolean; message: string } | null>(null);
  const [saving, setSaving] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const [comparison, setComparison] = useState<ServerConnectionView | null>(null);
  const [removing, setRemoving] = useState<ServerConnectionView | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [deleteError, setDeleteError] = useState<string | null>(null);
  const deleteInFlight = useRef(false);
  const deleteDialog = useRef<HTMLDialogElement>(null);
  const deleteCancel = useRef<HTMLButtonElement>(null);
  const [notice, setNotice] = useState<{ tone: 'ok' | 'danger'; text: string } | null>(null);
  const removalRead = useRef(0);
  const openRemoval = useCallback(async (id: string, alive: () => boolean = () => true) => {
    const read = ++removalRead.current;
    try {
      const response = await fetch('/api/servers', { cache: 'no-store' });
      const body = await response.json();
      if (!alive() || read !== removalRead.current) return;
      if (!response.ok) throw new Error(t('연결 목록을 받지 못했습니다.'));
      const one = (body.servers as ServerConnectionView[]).find(server => server.id === id);
      if (!body.editable || !one || one.builtin) return;
      setDeleteError(null); setRemoving(one);
    } catch {
      if (alive() && read === removalRead.current) setNotice({ tone: 'danger', text: t('연결 목록을 받지 못했습니다.') });
    }
  }, [t]);
  useEffect(() => {
    if (removing && !deleteDialog.current?.open) {
      deleteDialog.current?.showModal(); deleteCancel.current?.focus();
    }
  }, [removing]);

  // 목록만 다시 받는다 — 상태는 「상태 다시 묻기」 · 연결 시험을 누를 때만 묻는다(고르지 않은 서버에 저절로 접속하지 않게).
  useEffect(() => { void refreshServers(); }, []);

  const open = (next: Draft) => { setDraft(next); setTestResult(null); setFormError(null); setComparison(null); };

  // 탐색기의 「연결 더하기」(?action=add) · 서버 메뉴의 「연결 수정」(?action=edit&id=) — 목록이 온 뒤 해당 명령을 한 번만 처리한다.
  const searchParams = useSearchParams();
  const queryAction = searchParams.get('action');
  const queryId = searchParams.get('id');
  const handledAction = useRef('');
  useEffect(() => {
    if (!queryAction) { handledAction.current = ''; return; }
    if (!servers.loaded || queryAction === 'delete') return;
    const key = `${queryAction}|${queryId ?? ''}`;
    if (handledAction.current === key) return;
    const target = queryAction === 'edit' ? servers.servers.find((one) => one.id === queryId) : undefined;
    if (queryAction === 'edit' && !target) return;
    handledAction.current = key;
    queueMicrotask(() => {
      if (queryAction === 'add' && servers.editable) open(EMPTY);
      else if (target && !target.builtin && servers.editable) open(draftFrom(target));
    });
    // Keep the action URL while editing: clearing it remounts the keyed main
    // in AdminShell and discards the just-opened dialog. Handle each link once.
  }, [queryAction, queryId, servers.loaded, servers.servers, servers.editable]);
  useEffect(() => {
    if (queryAction !== 'delete' || !queryId || !servers.loaded) return;
    let alive = true;
    queueMicrotask(() => { if (alive) void openRemoval(queryId, () => alive); });
    return () => { alive = false; };
  }, [queryAction, queryId, servers.loaded, openRemoval]);

  const input = (current: Draft) => ({ name: current.name, kind: current.kind, baseUrl: current.baseUrl, authMode: current.authMode, username: current.username, secret: current.secret, timeoutMs: current.timeoutMs });

  const test = async () => {
    if (!draft) return;
    setTesting(true); setTestResult(null);
    const { ok, body } = await send('/api/servers/test', 'POST', { id: draft.id ?? undefined, connection: input(draft) });
    setTestResult(ok ? { ok: Boolean(body.ok), message: String(body.message ?? '') } : { ok: false, message: String(body.message ?? t('시험하지 못했습니다.')) });
    setTesting(false);
  };

  const compareConfiguration = async () => {
    if (!draft?.id) return;
    const response = await fetch('/api/servers', { cache: 'no-store' });
    if (!response.ok) return;
    const current = (await response.json()).servers.find((one: ServerConnectionView) => one.id === draft.id);
    setComparison(current ?? null);
  };

  const save = async () => {
    if (!draft) return;
    setSaving(true); setFormError(null);
    const { ok, body } = draft.id ? await send(`/api/servers/${encodeURIComponent(draft.id)}`, 'PUT', input(draft), draft.revision) : await send('/api/servers', 'POST', input(draft));
    setSaving(false);
    if (!ok) { setFormError(String(body.message ?? t('저장하지 못했습니다.'))); return; }
    const saved = body.server as ServerConnectionView;
    setDraft(null);
    setNotice({ tone: 'ok', text: draft.id ? t('{0} 연결을 고쳤습니다.', saved.name) : t('{0} 연결을 더했습니다.', saved.name) });
    await refreshServers();
    void probeServer(saved.id);
  };

  // 복사 · 붙여넣기 — 탐색기와 같은 클립보드(server-store). 비밀 값은 서버에서만 옮긴다(/api/servers/<id>/copy).
  const [pastedId, setPastedId] = useState<string | null>(null);
  const copy = (one: ServerConnectionView) => {
    copyServer(one);
    setNotice({ tone: 'ok', text: t('「{0}」 연결을 복사했습니다. 붙여넣으면 사본을 만듭니다.', one.name) });
  };
  const paste = async () => {
    if (!servers.copied || !servers.editable) return;
    const { error, created } = await pasteServer();
    if (error || !created) { setNotice({ tone: 'danger', text: error ?? t('붙여넣지 못했습니다.') }); return; }
    setNotice({ tone: 'ok', text: t('「{0}」 연결을 만들었습니다. 이름 · 계정을 바꾸려면 수정하세요.', created.name) });
    setPastedId(created.id);
    window.setTimeout(() => document.querySelector<HTMLElement>(`[data-connection-row="${CSS.escape(created.id)}"]`)?.focus(), 80);
  };
  const rowKeys = (one: ServerConnectionView) => (event: React.KeyboardEvent<HTMLTableRowElement>) => {
    if (event.target !== event.currentTarget) return;
    if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
    const key = event.key.toLowerCase();
    if (key === 'c') { event.preventDefault(); copy(one); }
    else if (key === 'v') { event.preventDefault(); void paste(); }
  };

  const closeRemoval = () => {
    if (deleteInFlight.current) return;
    setRemoving(null);
    if (queryAction === 'delete') router.replace('/admin/servers');
  };

  const remove = async () => {
    if (!removing || removing.builtin || !servers.editable || deleteInFlight.current) return;
    deleteInFlight.current = true; setDeleting(true); setDeleteError(null);
    try {
      const { ok, body } = await send(`/api/servers/${encodeURIComponent(removing.id)}`, 'DELETE', undefined, removing.revision);
      if (!ok) { setDeleteError(String(body.message ?? t('지우지 못했습니다.'))); await refreshServers(); return; }
      setNotice({ tone: 'ok', text: t('{0} 연결을 지웠습니다.', removing.name) });
      setRemoving(null);
      if (queryAction === 'delete') router.replace('/admin/servers');
      await refreshServers();
    } catch {
      setDeleteError(t('지우지 못했습니다.'));
    } finally {
      deleteInFlight.current = false; setDeleting(false);
    }
  };

  return (
    <div className="flex flex-col gap-8">
      <PageHeader
        eyebrow={t('연결')}
        title={t('연결 관리')}
        description={t('여러 TASTEGEO · GeoServer 서버를 등록해 두고 골라 사용합니다(DB 관리 도구의 접속처럼). 고른 연결은 이 브라우저에만 적용되고, 카탈로그 · 서비스 · 지도 · 시스템 화면이 모두 그 연결의 서버를 봅니다.')}
      >
        <button type="button" onClick={() => { void refreshServers().then(probeAllServers); }} className={buttonClass}><RefreshCw size={14} aria-hidden="true" />{t('상태 다시 묻기')}</button>
        <Link href="/admin/servers/compare" className={`${buttonClass} no-underline`} aria-disabled={servers.servers.length < 2}><GitCompare size={14} aria-hidden="true" />{t('서버 비교')}</Link>
        <Link href="/admin/servers/migration" className={`${buttonClass} no-underline`}><ClipboardCheck size={14} aria-hidden="true" />{t('GeoServer 전환')}</Link>
        <button
          type="button"
          disabled={!servers.copied || !servers.editable}
          onClick={() => { void paste(); }}
          title={servers.copied ? t('「{0}」의 사본 만들기 (Ctrl+V)', servers.copied.name) : t('먼저 연결을 복사하세요')}
          className={buttonClass}
        >
          <ClipboardPaste size={14} aria-hidden="true" />{t('붙여넣기')}</button>
        <button type="button" disabled={!servers.editable} onClick={() => open(EMPTY)} className={primaryButtonClass}><Plus size={14} aria-hidden="true" />{t('연결 더하기')}</button>
      </PageHeader>

      {notice ? <Notice tone={notice.tone} onClose={() => setNotice(null)}>{t(notice.text)}</Notice> : null}
      {servers.loaded && !servers.editable ? (
        <Notice tone="warning" title={t('연결 설정을 변경할 수 없습니다.')}>{t('관리자 권한과 연결 설정 파일의 쓰기 가능 여부를 확인하세요.')}</Notice>
      ) : null}

      <Section title={t('연결')} aside={t('{0}개', servers.servers.length)}>
        {servers.servers.length === 0 ? <EmptyState>{servers.error ?? t('불러오는 중…')}</EmptyState> : (
          <TableWrap label={t('연결 표')}>
            <thead><tr><Th>{t('이름')}</Th><Th>{t('종류')}</Th><Th>{t('주소')}</Th><Th>{t('인증')}</Th><Th>{t('상태')}</Th><Th className="w-48 text-right">{t('작업')}</Th></tr></thead>
            <tbody>
              {servers.servers.map((one) => {
                const status = servers.statuses[one.id];
                const chosen = one.id === servers.activeId;
                return (
                  <tr
                    key={one.id}
                    data-connection-row={one.id}
                    tabIndex={0}
                    onKeyDown={rowKeys(one)}
                    aria-label={t('{0} — Ctrl+C 복사 · Ctrl+V 붙여넣기', one.name)}
                    className={`outline-none focus-visible:ring-1 focus-visible:ring-[var(--accent)] ${chosen ? 'bg-[var(--bg-chosen)]' : one.id === pastedId ? 'bg-[var(--bg-row)]' : 'hover:bg-[var(--bg-row)]'}`}
                  >
                    <Td label={t('이름')}>
                      <span className="flex items-center gap-2 font-semibold">
                        <KindIcon kind={one.kind} />{one.name}
                        {chosen ? <Badge tone="accent">{t('사용 중')}</Badge> : null}
                        {one.builtin ? <Badge>{one.overridden ? t('기본 · 화면에서 수정') : t('기본(admin.env)')}</Badge> : null}
                      </span>
                    </Td>
                    <Td label={t('종류')}>{KIND_LABELS[one.kind]}</Td>
                    <Td label={t('주소')} className="font-mono text-xs">{one.baseUrl}</Td>
                    <Td label={t('인증')} className="text-xs text-muted">{t(AUTH_LABELS[one.authMode])}{one.authMode !== 'none' && !one.hasSecret ? t(' · 비밀 값 없음') : ''}</Td>
                    <Td label={t('상태')}><span className="flex items-center gap-2 text-xs"><StatusDot status={status} /><span className="text-muted">{status?.message ? t(status.message) : t('확인 전')}</span></span></Td>
                    <Td className="text-right">
                      <span className="inline-flex justify-end gap-0.5">
                        <button type="button" disabled={chosen} onClick={() => { void selectServer(one.id, router); }} className={`${iconButtonClass} ${chosen ? '!text-accent' : ''}`} aria-label={t('{0} 사용', one.name)} title={chosen ? t('사용 중') : t('이 연결 사용')}><CircleCheck size={15} /></button>
                        <button type="button" onClick={() => { void probeServer(one.id); }} className={iconButtonClass} aria-label={t('{0} 연결 시험', one.name)} title={t('연결 시험')}><PlugZap size={15} /></button>
                        <button type="button" onClick={() => copy(one)} className={iconButtonClass} aria-label={t('{0} 복사', one.name)} title={t('복사 (Ctrl+C) — 붙여넣으면 같은 설정의 사본')}><CopyPlus size={15} /></button>
                        <button type="button" disabled={one.builtin || !servers.editable} onClick={() => open(draftFrom(one))} className={iconButtonClass} aria-label={t('{0} 수정', one.name)} title={one.builtin ? t('기본 연결은 운영자 설정에서 관리합니다') : t('수정')}><Pencil size={15} /></button>
                        {one.builtin ? (
                          <button type="button" disabled={true} onClick={() => void openRemoval(one.id)} className={iconButtonClass} aria-label={t('{0} 되돌리기', one.name)} title={t('기본 연결은 운영자 설정에서 관리합니다')}><RotateCcw size={15} /></button>
                        ) : (
                          <button type="button" disabled={!servers.editable} onClick={() => void openRemoval(one.id)} className={`${iconButtonClass} hover:text-danger`} aria-label={t('{0} 지우기', one.name)} title={t('지우기')}><Trash2 size={15} /></button>
                        )}
                      </span>
                    </Td>
                  </tr>
                );
              })}
            </tbody>
          </TableWrap>
        )}
      </Section>

      {draft ? (
        <div className="fixed inset-0 z-[55] grid place-items-center bg-black/55 p-4" onMouseDown={() => setDraft(null)}>
          <section role="dialog" aria-modal="true" aria-label={draft.id ? t('연결 수정') : t('연결 더하기')} className={`${dialogClass} w-[min(36rem,calc(100vw-2rem))] border-line-strong`} onMouseDown={(event) => event.stopPropagation()}>
            <form className="flex flex-col gap-4 p-5" onSubmit={(event) => { event.preventDefault(); void save(); }}>
              <h2 className="text-lg font-bold tracking-[-0.01em]">{draft.id === 'default' ? t('기본 연결 수정') : draft.id ? t('연결 수정') : t('연결 더하기')}</h2>
              {draft.id === 'default' ? <p className="text-xs text-muted">{t('저장하면 admin.env 값 대신 이 설정을 사용합니다(admin.env 는 그대로). 연결 관리의 되돌리기로 admin.env 값으로 돌아갈 수 있습니다.')}</p> : null}
              <div className="grid gap-4 sm:grid-cols-2">
                <label className={labelClass}>{t('이름')}<input required maxLength={80} value={draft.name} onChange={(event) => setDraft({ ...draft, name: event.target.value })} placeholder={t('예: 운영 GeoServer')} className={inputClass} /></label>
                <label className={labelClass}>{t('종류')}<select value={draft.kind} onChange={(event) => { const kind = event.target.value as ServerKind; setDraft({ ...draft, kind, authMode: draft.authMode === DEFAULT_AUTH[draft.kind] ? DEFAULT_AUTH[kind] : draft.authMode }); }} className={inputClass}>
                    {SERVER_KINDS.map((kind) => <option key={kind} value={kind}>{KIND_LABELS[kind]}</option>)}
                  </select>
                </label>
              </div>
              <label className={labelClass}>{t('주소')}<input required value={draft.baseUrl} onChange={(event) => setDraft({ ...draft, baseUrl: event.target.value })} placeholder={URL_EXAMPLES[draft.kind]} className={`${inputClass} font-mono`} />
                <span className="text-xs font-normal text-muted">{draft.kind === 'geoserver' ? t('GeoServer 는 보통 경로 앞부분 /geoserver 를 붙입니다. REST 는 그 아래 /rest 로 묻습니다.') : t('TASTEGEO 서버의 주소(설치본 기본 127.0.0.1:8081).')}</span>
              </label>
              <div className="grid gap-4 sm:grid-cols-2">
                <label className={labelClass}>{t('인증')}<select value={draft.authMode} onChange={(event) => setDraft({ ...draft, authMode: event.target.value as AuthMode })} className={inputClass}>
                    {AUTH_MODES.map((mode) => <option key={mode} value={mode}>{t(AUTH_LABELS[mode])}</option>)}
                  </select>
                </label>
                <label className={labelClass}>{t('제한 시간(ms)')}<input type="number" min={500} max={120000} step={500} value={draft.timeoutMs} onChange={(event) => setDraft({ ...draft, timeoutMs: Number(event.target.value) })} className={inputClass} /></label>
              </div>
              {draft.authMode === 'basic' ? (
                <div className="grid gap-4 sm:grid-cols-2">
                  <label className={labelClass}>{t('계정')}<input value={draft.username} onChange={(event) => setDraft({ ...draft, username: event.target.value })} autoComplete="off" className={inputClass} /></label>
                  <label className={labelClass}>{t('비밀번호')}<input type="password" value={draft.secret} onChange={(event) => setDraft({ ...draft, secret: event.target.value })} autoComplete="new-password" placeholder={draft.id && draft.hasSecret ? t('비워 두면 그대로') : ''} className={inputClass} /></label>
                  {draft.kind === 'geoserver' ? <p className="text-xs text-muted sm:col-span-2">{t('GeoServer 웹 관리 화면에 로그인하는 계정입니다(REST 권한 필요). 갓 설치한 GeoServer 는 admin / geoserver — 운영에서는 바꿔 두세요.')}</p> : null}
                </div>
              ) : null}
              {draft.authMode === 'bearer' ? (
                <label className={labelClass}>{t('토큰')}<input type="password" value={draft.secret} onChange={(event) => setDraft({ ...draft, secret: event.target.value })} autoComplete="off" placeholder={draft.id && draft.hasSecret ? t('비워 두면 그대로') : t('TASTEGEO: server.env 의 GEOSERVER_RS_ADMIN_BEARER_TOKEN')} className={`${inputClass} font-mono`} /></label>
              ) : null}
              <p className="text-xs text-muted">{t('비밀번호 · 토큰은 이 관리자 앱 서버에만 암호화해 저장하고 브라우저로 돌려보내지 않습니다.')}</p>
              {formError ? <Notice tone="danger">{formError}</Notice> : null}
              {draft.id && formError ? <button type="button" className={buttonClass} onClick={() => void compareConfiguration()}>{t('현재 연결 설정 비교')}</button> : null}
              {comparison ? <div className="border border-line p-3">
                <p>{t('현재 저장된 설정')}</p>
                <p className="break-all">{comparison.name} · {comparison.kind} · {comparison.baseUrl} · {comparison.authMode} · {comparison.username}</p>
                <p>{t('비밀 값은 표시하지 않습니다. 입력한 내용은 보존됩니다.')}</p>
                <button type="button" className={buttonClass} onClick={() => { setDraft({ ...draft, revision: comparison.revision }); setComparison(null); setFormError(null); }}>{t('비교한 설정을 기준으로 저장 준비')}</button>
              </div> : null}
              <div className="flex flex-wrap justify-between gap-2">
                {/* 연결 시험 결과는 단추 바로 오른쪽 같은 줄에 — 길면 줄이고 전체는 title. */}
                <span className="flex min-w-0 flex-1 items-center gap-2">
                  <button type="button" onClick={() => void test()} disabled={testing || !draft.baseUrl} className={`${buttonClass} shrink-0`}><PlugZap size={14} aria-hidden="true" />{testing ? t('시험 중…') : t('연결 시험')}</button>
                  {testResult ? (
                    <span role="status" title={t(testResult.message)} className={`flex min-w-0 items-center gap-1.5 text-[13px] ${testResult.ok ? 'text-ok' : 'text-danger'}`}>
                      {testResult.ok ? <CircleCheck size={15} aria-hidden="true" className="shrink-0" /> : <CircleAlert size={15} aria-hidden="true" className="shrink-0" />}
                      <span className="truncate">{t(testResult.message)}</span>
                    </span>
                  ) : null}
                </span>
                <span className="flex shrink-0 gap-2">
                  <button type="button" onClick={() => setDraft(null)} className={buttonClass}>{t('취소')}</button>
                  <button type="submit" disabled={saving} className={primaryButtonClass}>{saving ? t('저장 중…') : t('저장')}</button>
                </span>
              </div>
            </form>
          </section>
        </div>
      ) : null}

      {removing ? (
        <dialog ref={deleteDialog} aria-label={t('{0} 연결 지우기', removing.name)} className={`${dialogClass} border-danger text-ink backdrop:bg-black/55`}
          onCancel={(event) => { if (deleteInFlight.current) event.preventDefault(); else closeRemoval(); }}>
          <div className="flex flex-col gap-4 p-5">
            <h2 className="text-lg font-bold">{t('{0} 연결 지우기', removing.name)}</h2>
            <p className="break-all text-sm">{removing.baseUrl}</p>
            <p className="text-sm text-muted">{t('연결 정보만 지웁니다. 서버와 그 데이터는 그대로입니다. 이 연결을 사용하던 브라우저는 연결을 다시 고르게 됩니다.')}</p>
            {deleteError ? <Notice tone="danger">{t(deleteError)}</Notice> : null}
            <div className="flex justify-end gap-2">
              <button type="button" disabled={deleting} onClick={() => void remove()} className={dangerSolidButtonClass}>{t('지우기')}</button>
              <button ref={deleteCancel} type="button" disabled={deleting} onClick={closeRemoval} className={buttonClass}>{t('취소')}</button>
            </div>
          </div>
        </dialog>
      ) : null}
    </div>
  );
}
