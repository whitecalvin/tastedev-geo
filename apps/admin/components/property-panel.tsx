'use client';

import { useEffect, useState } from 'react';
import { X } from 'lucide-react';
import { AUTH_LABELS, KIND_LABELS } from '@/lib/servers/kinds';
import type { TreeNode } from '@/lib/servers/tree';
import { loadedChildren, useTreeSelection } from '@/components/servers/server-explorer';
import { resourceOfHref } from '@/lib/servers/catalog-links';
import { useServers } from '@/components/servers/server-store';
import { StatusDot } from '@/components/servers/server-badges';
import { currentTag, useT } from '@/lib/i18n/client';
import { createTranslator, k, type Translate } from '@/lib/i18n/format';

const KOREAN = createTranslator('ko', null);

/**
 * 오른쪽 속성 판 — 트리에서 고른 노드의 속성(관리 화면 고도화 2단계).
 *   연결: 이름 · 종류 · 주소 · 인증 · 상태 · 판   카탈로그 객체: REST 문서를 펼친 표   폴더: 받은 아이 수
 * 카탈로그 객체는 쓰는 중인 연결의 것만 서버에 묻는다(관리 API 가 고른 연결로 가므로). 열고 닫기는 셸(Alt+Enter).
 */

const KIND_NAMES: Record<string, string> = {
  folder: k('폴더'), workspace: k('워크스페이스'), namespace: k('네임스페이스'), datastore: k('데이터스토어'), coveragestore: k('커버리지스토어'), wmsstore: k('외부 WMS 저장소'), wfsstore: k('외부 WFS 저장소'),
  featuretype: k('피처 타입'), coverage: k('커버리지'), layer: k('레이어'), style: k('스타일'), layergroup: k('레이어 그룹'), service: k('서비스'),
  dashboard: k('화면'), map: k('화면'), tilecache: k('화면'), status: k('화면'), settings: k('화면'), logging: k('화면'), logs: k('화면'), monitor: k('화면'), backup: k('화면'), security: k('화면'), operations: k('화면'),
};

export { resourceOfHref } from '@/lib/servers/catalog-links';

/** JSON 을 「점 경로 → 값」 줄로 편다(긴 배열은 개수만, 줄은 120개까지). 시험용으로 내보낸다. */
export function flattenProperties(value: unknown, limit = 120, t: Translate = KOREAN): Array<[string, string]> {
  const rows: Array<[string, string]> = [];
  const walk = (inner: unknown, path: string) => {
    if (rows.length >= limit) return;
    if (inner === null || inner === undefined) { rows.push([path, '']); return; }
    if (Array.isArray(inner)) {
      if (inner.length > 20 || inner.every((one) => typeof one !== 'object')) { rows.push([path, inner.length > 20 ? t('[{0}개]', inner.length) : inner.join(', ')]); return; }
      inner.forEach((one, index) => walk(one, `${path}[${index}]`));
      return;
    }
    if (typeof inner === 'object') {
      const entries = Object.entries(inner as Record<string, unknown>);
      if (entries.length === 0) { rows.push([path, '{}']); return; }
      for (const [key, child] of entries) walk(child, path ? `${path}.${key}` : key);
      return;
    }
    rows.push([path, String(inner)]);
  };
  walk(value, '');
  return rows;
}

type Detail = { state: 'idle' } | { state: 'loading' } | { state: 'ready'; rows: Array<[string, string]> } | { state: 'failed'; message: string };

export function PropertyPanel({ onClose }: { onClose: () => void }) {
  const t = useT();
  const selection = useTreeSelection();
  const servers = useServers();
  const server = selection ? servers.servers.find((one) => one.id === selection.serverId) : undefined;
  const target = selection?.node ? resourceOfHref(selection.node.href) : null;
  const sameServer = Boolean(selection && selection.serverId === servers.activeId);
  const [detail, setDetail] = useState<Detail>({ state: 'idle' });

  const detailKey = target && sameServer ? `${selection?.serverId}|${target.resource}|${target.workspace ?? ''}|${target.store ?? ''}|${target.name}` : '';
  useEffect(() => {
    if (!detailKey || !target) { queueMicrotask(() => setDetail({ state: 'idle' })); return; }
    let alive = true;
    queueMicrotask(() => { if (alive) setDetail({ state: 'loading' }); });
    const query = new URLSearchParams();
    if (target.workspace) query.set('workspace', target.workspace);
    if (target.store) query.set('store', target.store);
    fetch(`/api/tastegeo/catalog/${target.resource}/${encodeURIComponent(target.name)}?${query}`, { cache: 'no-store' })
      .then(async (response) => {
        const text = await response.text();
        if (!response.ok) { let message = `HTTP ${response.status}`; try { message = JSON.parse(text).message ?? message; } catch { /* 글 */ } throw new Error(message); }
        if (alive) setDetail({ state: 'ready', rows: flattenProperties(JSON.parse(text), 120, t) });
      })
      .catch((error: unknown) => { if (alive) setDetail({ state: 'failed', message: error instanceof Error ? error.message : t('속성을 받지 못했습니다.') }); });
    return () => { alive = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- detailKey 가 target 을 모두 담는다
  }, [detailKey]);

  return (
    <aside className="panel-props" aria-label={t('속성')}>
      <div className="head">
        <span>{t('속성')}</span>
        <button type="button" onClick={onClose} aria-label={t('속성 판 닫기')} title={t('닫기(Alt+Enter)')} className="grid size-6 place-items-center rounded text-muted hover:text-ink"><X size={13} aria-hidden="true" /></button>
      </div>
      <div className="body">
        {!selection ? <p className="text-muted">{t('트리에서 노드를 고르면 속성이 나옵니다.')}</p> : null}
        {selection && !selection.node && server ? <ConnectionProperties serverId={server.id} /> : null}
        {selection?.node ? (
          <>
            <Rows rows={nodeRows(selection.node, server?.name ?? selection.serverId, selection.serverId, t)} />
            {target ? (
              <div className="mt-3">
                <p className="mb-1 font-semibold">{t('REST 속성')}</p>
                {!sameServer ? <p className="text-muted">{t('다른 연결의 노드입니다 — 그 연결을 쓰면 서버에서 속성을 받습니다.')}</p> : null}
                {detail.state === 'loading' ? <p className="text-muted">{t('받는 중…')}</p> : null}
                {detail.state === 'failed' ? <p className="text-danger">{t(detail.message)}</p> : null}
                {detail.state === 'ready' ? <Rows rows={detail.rows} mono /> : null}
              </div>
            ) : null}
          </>
        ) : null}
      </div>
    </aside>
  );
}

function nodeRows(node: TreeNode, serverName: string, serverId: string, t: Translate): Array<[string, string]> {
  const rows: Array<[string, string]> = [[t('이름'), node.label], [t('종류'), KIND_NAMES[node.kind] ? t(KIND_NAMES[node.kind]) : node.kind], [t('연결'), serverName], [t('트리 경로'), decodeURIComponent(node.path)]];
  if (node.expandable) {
    const children = loadedChildren(serverId, node.path);
    rows.push([t('아이'), children ? t('{0}개', children.length) : t('펼치면 받음')]);
  }
  if (node.href) rows.push([t('화면'), node.href]);
  return rows;
}

function ConnectionProperties({ serverId }: { serverId: string }) {
  const t = useT();
  const servers = useServers();
  const one = servers.servers.find((item) => item.id === serverId);
  if (!one) return null;
  const status = servers.statuses[one.id];
  return (
    <>
      <Rows rows={[
        [t('이름'), one.name], [t('종류'), KIND_LABELS[one.kind]], [t('주소'), one.baseUrl], [t('인증'), `${t(AUTH_LABELS[one.authMode])}${one.username ? ` · ${one.username}` : ''}${one.authMode !== 'none' ? (one.hasSecret ? t(' · 비밀 값 있음') : t(' · 비밀 값 없음')) : ''}`],
        [t('제한 시간'), `${one.timeoutMs.toLocaleString(currentTag())} ms`], [t('구분'), one.builtin ? (one.overridden ? t('기본 연결 · 화면에서 수정') : t('기본 연결(admin.env)')) : t('등록한 연결')],
        [t('사용'), one.id === servers.activeId ? t('사용 중') : '—'],
      ]} />
      <p className="mt-3 flex items-center gap-2"><StatusDot status={status} /><span className="text-muted">{status?.message ? t(status.message) : t('확인 전 — 트리의 오른쪽 단추 메뉴 「상태 다시 묻기」')}</span></p>
    </>
  );
}

function Rows({ rows, mono = false }: { rows: Array<[string, string]>; mono?: boolean }) {
  return (
    <dl className="grid grid-cols-[minmax(0,40%)_minmax(0,1fr)] gap-x-2 gap-y-1">
      {rows.map(([key, value], index) => (
        <div key={`${key}-${index}`} className="contents">
          <dt className={`truncate text-muted ${mono ? 'font-mono text-[11px]' : ''}`} title={key}>{key}</dt>
          <dd className={`break-all ${mono ? 'font-mono text-[11px]' : ''}`}>{value || <span className="text-muted">—</span>}</dd>
        </div>
      ))}
    </dl>
  );
}
