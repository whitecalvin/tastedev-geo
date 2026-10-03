'use client';

import { useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { usePathname, useRouter, useSearchParams } from 'next/navigation';
import {
  BookOpen, Boxes, ChevronRight, CircleGauge, Database, FileCode2, Folder, Globe, Grid2x2, Image as ImageIcon, Layers3, LoaderCircle,
  Map as MapIcon, RefreshCw, ScrollText, Search, ServerCog, Settings, ShieldCheck, Table2, Wrench, X,
} from 'lucide-react';
import { KIND_LABELS } from '@/lib/servers/kinds';
import type { TreeNode, TreeNodeKind } from '@/lib/servers/tree';
import { KindIcon, StatusDot } from './server-badges';
import { probeAllServers, refreshServers, selectServer, useServers } from './server-store';

/**
 * 서버 탐색기 — 레일 "서버" 묶음의 왼쪽 판. DB 관리 도구의 객체 나무처럼 연결마다 카탈로그를 펼쳐 본다.
 *   서버 › 워크스페이스 › <ws> › 데이터스토어 › <ds> › 피처 타입 / 커버리지스토어 › 커버리지 / 레이어 · 스타일 · 레이어 그룹
 *   서버 › 서비스 › WMS · WFS · WMTS · WCS
 * 펼칠 때만 그 서버에 묻고(/api/servers/<id>/tree), 받은 것은 다시 묻기 전까지 기억한다. 펼친 마디는 이 탭에 남는다
 * (서버를 바꾸면 화면을 새로 열어도 그대로). 마디를 누르면 그 서버로 바꾸고 해당 화면을 연다. 위의 찾기 칸은 이미 받은 마디를 거른다.
 */

type Loaded = { state: 'loading' | 'ready' | 'failed'; nodes: TreeNode[]; error?: string };

const EXPANDED_KEY = 'tastegeo-admin.tree.expanded';
let expanded = new Set<string>();
const loaded = new Map<string, Loaded>();
const listeners = new Set<() => void>();
let version = 0;

function emit() { version += 1; for (const listen of listeners) listen(); }
function subscribe(listen: () => void) { listeners.add(listen); return () => listeners.delete(listen); }
function useTreeVersion() { return useSyncExternalStore(subscribe, () => version, () => 0); }

const keyOf = (serverId: string, path: string) => `${serverId}|${path}`;

function saveExpanded() {
  try { sessionStorage.setItem(EXPANDED_KEY, JSON.stringify([...expanded])); } catch { /* 남기지 못해도 이번 화면은 그대로 */ }
}

function restoreExpanded() {
  try {
    const kept = JSON.parse(sessionStorage.getItem(EXPANDED_KEY) ?? '[]');
    if (Array.isArray(kept)) expanded = new Set(kept.filter((one): one is string => typeof one === 'string').slice(0, 500));
  } catch { /* 처음처럼 */ }
}

async function loadChildren(serverId: string, path: string, force = false) {
  const key = keyOf(serverId, path);
  const before = loaded.get(key);
  if (!force && before && before.state !== 'failed') return;
  loaded.set(key, { state: 'loading', nodes: before?.nodes ?? [] });
  emit();
  try {
    const response = await fetch(`/api/servers/${encodeURIComponent(serverId)}/tree?path=${encodeURIComponent(path)}`, { cache: 'no-store' });
    const body = await response.json();
    if (!response.ok) throw new Error(body?.message ?? '받지 못했습니다.');
    loaded.set(key, { state: 'ready', nodes: body.nodes as TreeNode[] });
  } catch (error) {
    loaded.set(key, { state: 'failed', nodes: [], error: error instanceof Error ? error.message : '받지 못했습니다.' });
  }
  emit();
}

function toggle(serverId: string, path: string) {
  const key = keyOf(serverId, path);
  if (expanded.has(key)) expanded.delete(key);
  else { expanded.add(key); void loadChildren(serverId, path); }
  saveExpanded();
  emit();
}

/** 다시 묻기 — 이 서버의 받은 마디를 모두 버리고 펼친 것만 다시 받는다. */
function reloadServer(serverId: string) {
  for (const key of [...loaded.keys()]) if (key.startsWith(`${serverId}|`)) loaded.delete(key);
  for (const key of expanded) if (key.startsWith(`${serverId}|`)) void loadChildren(serverId, key.slice(serverId.length + 1));
  emit();
}

const ICONS: Record<TreeNodeKind, typeof Folder> = {
  folder: Folder, workspace: Boxes, datastore: Database, coveragestore: Database, featuretype: Table2,
  coverage: ImageIcon, layer: Layers3, style: FileCode2, layergroup: Grid2x2, service: Globe, namespace: BookOpen,
  dashboard: CircleGauge, map: MapIcon, status: ServerCog, settings: Settings, logging: ScrollText, security: ShieldCheck, operations: Wrench,
};

/** 지금 보는 화면 — 쓰는 중인 서버의 마디 중 주소가 같은 것을 칠한다(주소의 ?workspace= … 까지 같아야). */
let here = { path: '', search: '' };
function isHere(href: string | undefined): boolean {
  if (!href) return false;
  const [path, query = ''] = href.split('?');
  if (path !== here.path) return false;
  const want = new URLSearchParams(query);
  const now = new URLSearchParams(here.search);
  const nowKeys = [...now.keys()].filter((key) => ['workspace', 'store', 'name'].includes(key));
  return [...want.keys()].length === nowKeys.length && [...want].every(([key, value]) => now.get(key) === value);
}

/** 찾기 — 이름이 맞거나 받은 아이 중 맞는 것이 있는 마디만 남긴다. */
function matches(serverId: string, node: TreeNode, needle: string, depth = 0): boolean {
  if (node.label.toLowerCase().includes(needle)) return true;
  if (depth > 6) return false;
  const children = loaded.get(keyOf(serverId, node.path));
  return Boolean(children?.nodes.some((child) => matches(serverId, child, needle, depth + 1)));
}

function Branch({ serverId, path, depth, needle, active, offline }: { serverId: string; path: string; depth: number; needle: string; active: boolean; offline: boolean }) {
  useTreeVersion();
  const entry = loaded.get(keyOf(serverId, path));
  const pad = { paddingLeft: 8 + depth * 14 };
  if (offline && path !== '') return null;
  if (!entry || (entry.state === 'loading' && entry.nodes.length === 0)) {
    return <p className="flex items-center gap-1.5 py-1 text-xs text-muted" style={pad}><LoaderCircle size={12} className="animate-spin" aria-hidden="true" />받는 중…</p>;
  }
  if (entry.state === 'failed') {
    return (
      <p className="flex items-center gap-2 py-1 text-xs text-danger" style={pad}>
        <span className="min-w-0 truncate" title={entry.error}>{entry.error}</span>
        <button type="button" className="shrink-0 underline" onClick={() => void loadChildren(serverId, path, true)}>다시</button>
      </p>
    );
  }
  const visible = needle ? entry.nodes.filter((node) => matches(serverId, node, needle)) : entry.nodes;
  if (visible.length === 0) return <p className="py-1 text-xs text-muted" style={pad}>{needle ? '맞는 것 없음' : '없음'}</p>;
  return (
    <ul className="m-0 list-none p-0" role="group">
      {visible.map((node) => <TreeRow key={node.path} serverId={serverId} node={node} depth={depth} needle={needle} active={active} offline={offline} />)}
    </ul>
  );
}

/** 화면 주소가 든 첫 단 폴더(lib/servers/tree.ts 의 뿌리 마디). 연결에 딸리지 않은 화면이면 null. */
function sectionOf(pathname: string): string | null {
  if (pathname === '/admin/system/account') return null;
  if (pathname.startsWith('/admin/system/')) return 'system';
  if (pathname.startsWith('/admin/services/')) return 'services';
  if (pathname === '/admin/catalog/namespaces') return 'namespaces';
  if (pathname.startsWith('/admin/catalog/')) return 'workspaces';
  if (pathname === '/admin/servers') return null;
  return '';
}

function TreeRow({ serverId, node, depth, needle, active, offline }: { serverId: string; node: TreeNode; depth: number; needle: string; active: boolean; offline: boolean }) {
  useTreeVersion();
  const router = useRouter();
  const chosen = active && isHere(node.href);
  const open = !offline && (expanded.has(keyOf(serverId, node.path)) || (needle !== '' && node.expandable && loaded.has(keyOf(serverId, node.path))));
  const Icon = ICONS[node.kind];
  const count = loaded.get(keyOf(serverId, node.path));
  return (
    <li role="treeitem" aria-expanded={node.expandable ? open : undefined} aria-selected={false}>
      <div className={`group flex items-center rounded ${offline ? 'opacity-45' : chosen ? 'bg-[var(--bg-chosen)]' : 'hover:bg-[var(--bg-row)]'}`} style={{ paddingLeft: 4 + depth * 14 }}>
        {node.expandable ? (
          <button type="button" disabled={offline} onClick={() => toggle(serverId, node.path)} aria-label={open ? `${node.label} 접기` : `${node.label} 펼치기`} className="grid size-5 shrink-0 place-items-center text-muted enabled:hover:text-ink disabled:cursor-not-allowed">
            <ChevronRight size={13} aria-hidden="true" className={`transition-transform ${open ? 'rotate-90' : ''}`} />
          </button>
        ) : <span className="size-5 shrink-0" aria-hidden="true" />}
        <button
          type="button"
          onClick={() => { if (node.href) void selectServer(serverId, router, node.href); else if (node.expandable) toggle(serverId, node.path); }}
          onDoubleClick={() => node.expandable && toggle(serverId, node.path)}
          disabled={offline}
          title={offline ? `${node.label} — 서버에 연결되지 않아 열 수 없습니다` : node.href ? `${node.label} — 열기` : node.label}
          aria-current={chosen ? 'page' : undefined}
          className={`flex min-w-0 flex-1 items-center gap-1.5 py-[3px] pr-1 text-left text-[12.5px] ${offline ? 'cursor-not-allowed text-muted' : chosen ? 'font-semibold text-accent' : 'text-[var(--ink-soft)] group-hover:text-ink'}`}
        >
          <Icon size={13} aria-hidden="true" className={`shrink-0 ${chosen ? 'text-accent' : node.kind === 'folder' ? 'text-[var(--warn)]' : 'text-muted'}`} />
          <span className="truncate">{node.label}</span>
          {node.kind === 'folder' && count?.state === 'ready' ? <span className="ml-auto pl-1 text-[10.5px] text-muted">{count.nodes.length}</span> : null}
        </button>
      </div>
      {open && node.expandable ? <Branch serverId={serverId} path={node.path} depth={depth + 1} needle={needle} active={active} offline={offline} /> : null}
    </li>
  );
}

export function ServerExplorer() {
  const servers = useServers();
  const router = useRouter();
  useTreeVersion();
  const [filter, setFilter] = useState('');
  const needle = filter.trim().toLowerCase();
  const pathname = usePathname();
  const search = useSearchParams().toString();
  useEffect(() => { here = { path: pathname, search }; emit(); }, [pathname, search]);
  // 지금 화면이 든 마디가 보이게 — 쓰는 중인 서버와 그 화면의 첫 단 폴더를 펼친다(접어 둔 것은 다시 펼치지 않고 열기만).
  useEffect(() => {
    if (!servers.loaded || !servers.activeId) return;
    const section = sectionOf(pathname);
    for (const path of section === null ? [''] : ['', section]) {
      if (!expanded.has(keyOf(servers.activeId, path))) toggle(servers.activeId, path);
    }
  }, [servers.loaded, servers.activeId, pathname]);

  useEffect(() => {
    restoreExpanded();
    // 남아 있던 펼친 마디를 다시 받는다.
    for (const key of expanded) {
      const bar = key.indexOf('|');
      void loadChildren(key.slice(0, bar), key.slice(bar + 1));
    }
    emit();
    void refreshServers().then(probeAllServers);
    const timer = window.setInterval(probeAllServers, 60_000);
    return () => window.clearInterval(timer);
  }, []);

  const rows = useMemo(() => servers.servers, [servers.servers]);

  return (
    <div className="mb-2 border-b border-line pb-2">
      {/* 연결 수는 판 머리("서버 (연결 N개)")에 있다. 여기는 찾기 칸과 상태 다시 묻기. */}
      <div className="mx-1 mb-1 flex items-center gap-1">
      <label className="relative block min-w-0 flex-1">
        <Search size={12} aria-hidden="true" className="absolute left-2 top-1/2 -translate-y-1/2 text-muted" />
        <input value={filter} onChange={(event) => setFilter(event.target.value)} placeholder="펼친 나무에서 찾기" aria-label="객체 나무 찾기" className="h-7 w-full rounded border border-line bg-[var(--bg)] pl-6 pr-6 text-xs focus:border-accent focus:outline-none" />
        {filter ? <button type="button" onClick={() => setFilter('')} aria-label="찾기 지우기" className="absolute right-1 top-1/2 grid size-5 -translate-y-1/2 place-items-center text-muted"><X size={11} /></button> : null}
      </label>
      <button type="button" onClick={() => { void refreshServers().then(probeAllServers); }} title="상태 다시 묻기" aria-label="상태 다시 묻기" className="grid size-7 shrink-0 place-items-center rounded text-muted hover:bg-[var(--bg-row)] hover:text-ink">
        <RefreshCw size={12} aria-hidden="true" />
      </button>
      </div>
      {!servers.loaded ? <p className="px-2 py-1 text-xs text-muted">불러오는 중…</p> : null}
      {servers.error ? <p role="alert" className="px-2 py-1 text-xs text-danger">{servers.error}</p> : null}
      <ul aria-label="서버 객체 나무" role="tree" className="m-0 list-none p-0">
        {rows.map((one) => {
          const chosen = one.id === servers.activeId;
          const status = servers.statuses[one.id];
          const offline = status?.state === 'offline';
          const open = expanded.has(keyOf(one.id, ''));
          return (
            <li key={one.id} role="treeitem" aria-expanded={open} aria-selected={chosen}>
              <div className={`group flex items-center rounded ${chosen ? 'bg-[var(--bg-chosen)]' : 'hover:bg-[var(--bg-row)]'}`}>
                <button type="button" onClick={() => toggle(one.id, '')} aria-label={open ? `${one.name} 접기` : `${one.name} 펼치기`} className="grid size-6 shrink-0 place-items-center text-muted hover:text-ink">
                  <ChevronRight size={14} aria-hidden="true" className={`transition-transform ${open ? 'rotate-90' : ''}`} />
                </button>
                <button
                  type="button"
                  onClick={() => { void selectServer(one.id, router); }}
                  aria-current={chosen ? 'true' : undefined}
                  title={`${one.name} · ${KIND_LABELS[one.kind]} · ${one.baseUrl}${status ? `\n${status.message}` : ''}\n누르면 이 서버를 씁니다`}
                  className={`flex min-w-0 flex-1 items-center gap-2 py-1.5 pr-1 text-left ${chosen ? 'text-ink' : 'text-[var(--ink-soft)] group-hover:text-ink'}`}
                >
                  <KindIcon kind={one.kind} />
                  <span className="min-w-0 flex-1">
                    <span className={`block truncate ${chosen ? 'font-semibold text-accent' : ''}`}>{one.name}</span>
                    <span className="block truncate font-mono text-[10.5px] text-muted">{one.baseUrl.replace(/^https?:\/\//, '')}</span>
                  </span>
                  <StatusDot status={status} />
                </button>
                {open ? (
                  <button type="button" onClick={() => reloadServer(one.id)} title="이 서버의 나무 다시 받기" aria-label={`${one.name} 나무 다시 받기`} className="mr-1 hidden size-6 place-items-center rounded text-muted hover:text-ink group-hover:grid">
                    <RefreshCw size={11} aria-hidden="true" />
                  </button>
                ) : null}
              </div>
              {open ? <Branch serverId={one.id} path="" depth={1} needle={needle} active={chosen} offline={offline} /> : null}
            </li>
          );
        })}
      </ul>
    </div>
  );
}
