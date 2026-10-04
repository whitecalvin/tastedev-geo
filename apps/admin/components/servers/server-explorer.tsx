'use client';

import { createElement, useEffect, useId, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import Link from 'next/link';
import { usePathname, useRouter, useSearchParams } from 'next/navigation';
import {
  BookOpen, Boxes, ChevronRight, ChevronsDownUp, ChevronsUpDown, Copy, Database, ExternalLink, Folder, FolderOpen, Globe, Image as ImageIcon, Layers3, LoaderCircle, Map as MapIcon, Pencil, Plus, RefreshCw, ScrollText, Search, ServerCog, Settings, Settings2, ShieldCheck, Table2, Trash2, Wrench, X, Server, Activity, Cog, Grid3x3, Group, HardDrive, LayoutDashboard, Mountain, Network, Palette, Shapes, ClipboardPaste, CopyPlus, CircleCheck, Wand2,
} from 'lucide-react';
import { KIND_LABELS } from '@/lib/servers/kinds';
import type { TreeNode, TreeNodeKind } from '@/lib/servers/tree';
import { isResourceId, resourceDefinitions } from '@/lib/tastegeo/resources';
import { KindIcon, StatusDot } from './server-badges';
import { copyServer, currentActiveId, pasteServer, probeServer, selectServer, useServers } from './server-store';
import { menuTriggers, TreeMenu, type MenuEntry } from './tree-menu';
import { catalogHref, resourceOfHref } from '@/lib/servers/catalog-links';
import { bulkKind, bulkLabel, type BulkItem } from '@/lib/tastegeo/bulk';
import { openBulk } from '@/components/bulk-actions';
import { styleEditorHref } from '@/lib/tastegeo/sld-editor';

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

/** 다른 화면이 카탈로그를 바꾼 뒤 트리를 새로 받게 한다(저장소 마법사 등). */
export function refreshServerTree(serverId: string) { reloadServer(serverId); }

/** 다시 묻기 — 이 서버의 받은 마디를 모두 버리고 펼친 것만 다시 받는다. */
function reloadServer(serverId: string) {
  for (const key of [...loaded.keys()]) if (key.startsWith(`${serverId}|`)) loaded.delete(key);
  for (const key of expanded) if (key.startsWith(`${serverId}|`)) void loadChildren(serverId, key.slice(serverId.length + 1));
  emit();
}

// 마디 아이콘은 하는 일에 맞춘다 — 폴더도 담긴 것의 아이콘(데이터스토어 폴더 = DB 등), 서비스는 서비스마다.
const ICONS: Record<TreeNodeKind, typeof Folder> = {
  folder: Folder, workspace: Boxes, datastore: Database, coveragestore: HardDrive, featuretype: Table2,
  coverage: ImageIcon, layer: Layers3, style: Palette, layergroup: Group, service: Globe, namespace: BookOpen,
  dashboard: LayoutDashboard, map: MapIcon, status: Activity, settings: Settings, logging: ScrollText, security: ShieldCheck, operations: Wrench,
};

const FOLDER_ICONS: Record<string, typeof Folder> = {
  workspaces: Boxes, namespaces: BookOpen, services: Network, system: Cog,
  datastores: Database, coveragestores: HardDrive, layers: Layers3, styles: Palette, layergroups: Group,
};

const SERVICE_ICONS: Record<string, typeof Folder> = { wms: MapIcon, wfs: Shapes, wmts: Grid3x3, wcs: Mountain };

function iconOf(node: TreeNode): typeof Folder {
  const last = node.path.split('/').at(-1) ?? '';
  if (node.kind === 'folder') return FOLDER_ICONS[last] ?? Folder;
  if (node.kind === 'service') return SERVICE_ICONS[last] ?? Globe;
  return ICONS[node.kind];
}

/** 지금 보는 화면 — 사용 중인 서버의 마디 중 주소가 같은 것을 칠한다(주소의 ?workspace= … 까지 같아야). */
let here = { path: '', search: '' };
/** 고른 연결 노드 — 연결 줄을 누르면 그 줄이 선택되고, 화면을 옮기면(주소가 바뀌면) 지금 화면의 노드로 선택이 돌아간다. 칠하는 것은 늘 하나. */
let pickedConnection: string | null = null;
function pickConnection(id: string | null) { pickedConnection = id; emit(); }

// 여러 개 고르기 — Ctrl(⌘)+클릭으로 넣고 빼고, Shift+클릭으로 같은 폴더 안의 범위. Esc · 그냥 클릭으로 푼다.
// 한 연결 안에서만 고른다. 고른 것 위에서 오른쪽 단추를 누르면 묶음 작업(components/bulk-actions.tsx).
const multi = new Map<string, { serverId: string; node: TreeNode }>();
let anchor: { serverId: string; parent: string; index: number } | null = null;
function clearMulti() { if (multi.size) { multi.clear(); emit(); } }
function multiItems(): BulkItem[] {
  return [...multi.values()].map((one) => resourceOfHref(one.node.href)).filter((one): one is BulkItem => one !== null);
}

/** 속성 판(components/property-panel.tsx)이 보는 고른 노드 — 트리에서 마지막으로 누른 것(연결이면 node 가 null). */
export type TreeSelection = { serverId: string; node: TreeNode | null } | null;
let selection: TreeSelection = null;
const selectionListeners = new Set<() => void>();
function selectNode(next: TreeSelection) { selection = next; for (const listen of selectionListeners) listen(); }
export function useTreeSelection(): TreeSelection {
  return useSyncExternalStore((listen) => { selectionListeners.add(listen); return () => selectionListeners.delete(listen); }, () => selection, () => null);
}
/** 노드 아이들(받은 것) — 속성 판이 폴더의 개수를 보인다. */
export function loadedChildren(serverId: string, path: string): TreeNode[] | null {
  const entry = loaded.get(keyOf(serverId, path));
  return entry?.state === 'ready' ? entry.nodes : null;
}
function isHere(href: string | undefined): boolean {
  if (!href) return false;
  const [path, query = ''] = href.split('?');
  if (path !== here.path) return false;
  const want = new URLSearchParams(query);
  const now = new URLSearchParams(here.search);
  const nowKeys = [...now.keys()].filter((key) => ['workspace', 'store', 'name'].includes(key));
  return [...want.keys()].length === nowKeys.length && [...want].every(([key, value]) => now.get(key) === value);
}

function Branch({ serverId, path, depth, active, offline }: { serverId: string; path: string; depth: number; active: boolean; offline: boolean }) {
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
  const visible = entry.nodes;
  if (visible.length === 0) return <p className="py-1 text-xs text-muted" style={pad}>없음</p>;
  return (
    <ul className="m-0 list-none p-0" role="group">
      {visible.map((node, index) => <TreeRow key={node.path} serverId={serverId} node={node} depth={depth} active={active} offline={offline} siblings={visible} index={index} parent={path} />)}
    </ul>
  );
}

/** 화면 주소가 든 첫 단 폴더(lib/servers/tree.ts 의 뿌리 마디). 연결에 딸리지 않은 화면이면 null. */
function sectionOf(pathname: string): string | null {
  if (pathname === '/admin/system/account') return null;
  if (pathname.startsWith('/admin/system/')) return 'system';
  if (pathname.startsWith('/admin/services/')) return 'services';
  if (pathname === '/admin/catalog/namespaces') return 'namespaces';
  if (pathname === '/admin/catalog/global-styles') return 'styles';
  if (pathname.startsWith('/admin/catalog/')) return 'workspaces';
  if (pathname === '/admin/servers') return null;
  return '';
}

/** 주소에 ?action= 을 붙인다 — 카탈로그 화면이 받아 만들기 · 수정 · 삭제 창을 연다(components/resource-manager.tsx). */
function withAction(href: string, action: 'create' | 'edit' | 'delete', extra: Record<string, string> = {}): string {
  const [path, query = ''] = href.split('?');
  const params = new URLSearchParams(query);
  for (const [key, value] of Object.entries(extra)) params.set(key, value);
  params.set('action', action);
  return `${path}?${params}`;
}

function copyText(text: string) { void navigator.clipboard?.writeText(text).catch(() => undefined); }

type Router = ReturnType<typeof useRouter>;

/** 마디 하나의 맥락 메뉴 — 열기 · 새 탭 · (카탈로그면) 만들기 · 수정 · 삭제 · 펼치기 · 다시 받기 · 이름 복사. */
function nodeMenu(serverId: string, node: TreeNode, router: Router, active: boolean, offline: boolean): MenuEntry[] {
  if (multi.size > 1 && multi.has(keyOf(serverId, node.path))) return bulkMenu(serverId, offline);
  const go = (href: string) => { void selectServer(serverId, router, href); };
  const entries: MenuEntry[] = [];
  if (node.href) {
    entries.push({ label: '열기', icon: FolderOpen, disabled: offline, onSelect: () => go(node.href!) });
    // 새 탭은 이 브라우저의 「쓰는 서버」로 열리므로 쓰는 중인 서버의 마디에서만.
    entries.push({ label: '새 탭에서 열기', icon: ExternalLink, disabled: offline || !active, onSelect: () => { window.open(node.href, '_blank', 'noopener'); } });
  }
  const [path, query = ''] = (node.href ?? '').split('?');
  const slug = path.startsWith('/admin/catalog/') ? path.slice('/admin/catalog/'.length) : '';
  // 스타일 — 편집기(components/sld-editor.tsx)에서 만들고 고친다. 삭제는 카탈로그 화면의 확인 창으로.
  if (node.kind === 'style') {
    const scope = new URLSearchParams(query);
    const styleWorkspace = scope.get('workspace');
    const name = scope.get('name') ?? node.label;
    const list = styleWorkspace ? catalogHref('styles', { workspace: styleWorkspace, name }) : catalogHref('global-styles', { name });
    entries.push('separator',
      { label: '편집기로 수정…', icon: Pencil, disabled: offline, onSelect: () => go(styleEditorHref({ workspace: styleWorkspace, name })) },
      { label: '삭제…', icon: Trash2, danger: true, disabled: offline, onSelect: () => go(withAction(list, 'delete')) });
  }
  const styleFolder = slug === 'styles' || slug === 'global-styles';
  if (styleFolder && !new URLSearchParams(query).has('name')) {
    const styleWorkspace = new URLSearchParams(query).get('workspace');
    entries.push('separator', { label: '새 스타일(편집기)…', icon: Plus, disabled: offline, onSelect: () => go(styleEditorHref({ workspace: styleWorkspace, create: true })) });
  }
  if (isResourceId(slug) && !styleFolder) {
    const definition = resourceDefinitions[slug];
    const named = new URLSearchParams(query).has('name');
    const catalog: MenuEntry[] = [];
    if (named) {
      catalog.push({ label: '수정…', icon: Pencil, disabled: offline, onSelect: () => go(withAction(node.href!, 'edit')) });
      // 저장소면 그 아래 것(피처 타입 · 커버리지)을 바로 만든다.
      if (node.kind === 'datastore' || node.kind === 'coveragestore') {
        const child = node.kind === 'datastore' ? 'feature-types' : 'coverages';
        const scope = new URLSearchParams(query);
        const href = `/admin/catalog/${child}?workspace=${encodeURIComponent(scope.get('workspace') ?? '')}&store=${encodeURIComponent(scope.get('name') ?? '')}`;
        catalog.push({ label: `${resourceDefinitions[child].singular} 새로 만들기…`, icon: Plus, disabled: offline, onSelect: () => go(withAction(href, 'create')) });
      }
      catalog.push({ label: '삭제…', icon: Trash2, danger: true, disabled: offline, onSelect: () => go(withAction(node.href!, 'delete')) });
    } else if (definition.canCreate) {
      catalog.push({ label: `${definition.singular} 새로 만들기…`, icon: Plus, disabled: offline, onSelect: () => go(withAction(node.href!, 'create')) });
    }
    // 저장소 마법사 — 워크스페이스 · 데이터스토어 · 커버리지스토어 폴더에서(JSON 없이 저장소 만들고 레이어 게시).
    const scope = new URLSearchParams(query);
    const workspace = slug === 'workspaces' ? scope.get('name') : scope.get('workspace');
    const workspaceItem = slug === 'workspaces' && scope.has('name');
    const storeFolder = (slug === 'datastores' || slug === 'coverage-stores') && !scope.has('name');
    if (workspace && (workspaceItem || storeFolder)) {
      const wizard = `/admin/catalog/new-store?workspace=${encodeURIComponent(workspace)}${slug === 'coverage-stores' ? '&kind=raster' : ''}`;
      catalog.unshift({ label: '저장소 마법사…', icon: Wand2, disabled: offline, onSelect: () => go(wizard) });
    }
    if (catalog.length) entries.push('separator', ...catalog);
  }
  if (node.expandable) {
    const open = expanded.has(keyOf(serverId, node.path));
    entries.push('separator',
      { label: open ? '접기' : '펼치기', icon: open ? ChevronsDownUp : ChevronsUpDown, disabled: offline, onSelect: () => toggle(serverId, node.path) },
      { label: '다시 받기', icon: RefreshCw, disabled: offline, onSelect: () => { if (!expanded.has(keyOf(serverId, node.path))) toggle(serverId, node.path); else void loadChildren(serverId, node.path, true); } });
  }
  entries.push('separator', { label: '이름 복사', icon: Copy, onSelect: () => copyText(node.label) });
  return entries;
}

/** 여러 개 고른 위에서의 메뉴 — 묶음 지우기 · (레이어) 기본 스타일 바꾸기 · 이름 복사 · 풀기. */
function bulkMenu(serverId: string, offline: boolean): MenuEntry[] {
  const items = multiItems();
  const kind = bulkKind(items);
  const names = [...multi.values()].map((one) => one.node.label);
  const done = () => { refreshServerTree(serverId); clearMulti(); };
  const label = kind ? bulkLabel(kind) : '항목';
  const entries: MenuEntry[] = [
    { label: `${label} ${items.length}개 지우기…`, icon: Trash2, danger: true, disabled: offline || !kind || items.length < 2, onSelect: () => openBulk({ action: 'delete', items, serverId, onDone: done }) },
  ];
  if (kind === 'layers') entries.push({ label: `기본 스타일 바꾸기(${items.length}개)…`, icon: Palette, disabled: offline, onSelect: () => openBulk({ action: 'style', items, serverId, onDone: done }) });
  entries.push('separator',
    { label: `이름 복사(${names.length}개)`, icon: Copy, onSelect: () => copyText(names.join('\n')) },
    { label: '선택 풀기', icon: X, shortcut: 'Esc', onSelect: clearMulti });
  return entries;
}

function TreeRow({ serverId, node, depth, active, offline, siblings, index, parent }: { serverId: string; node: TreeNode; depth: number; active: boolean; offline: boolean; siblings: TreeNode[]; index: number; parent: string }) {
  useTreeVersion();
  const router = useRouter();
  const chosen = active && pickedConnection === null && isHere(node.href);
  const marked = multi.has(keyOf(serverId, node.path));
  // Ctrl(⌘)+클릭은 넣고 빼기, Shift+클릭은 같은 폴더의 범위 — 이때는 화면을 열지 않는다. 그냥 클릭이면 풀고 평소대로.
  const pick = (event: React.MouseEvent) => {
    const key = keyOf(serverId, node.path);
    if (event.ctrlKey || event.metaKey) {
      if ([...multi.values()].some((one) => one.serverId !== serverId)) multi.clear();
      if (multi.has(key)) multi.delete(key); else multi.set(key, { serverId, node });
      anchor = { serverId, parent, index };
      emit();
      return true;
    }
    if (event.shiftKey && anchor && anchor.serverId === serverId && anchor.parent === parent) {
      multi.clear();
      const [from, to] = anchor.index < index ? [anchor.index, index] : [index, anchor.index];
      for (const one of siblings.slice(from, to + 1)) multi.set(keyOf(serverId, one.path), { serverId, node: one });
      emit();
      return true;
    }
    clearMulti();
    anchor = { serverId, parent, index };
    return false;
  };
  const open = !offline && expanded.has(keyOf(serverId, node.path));
  const count = loaded.get(keyOf(serverId, node.path));
  return (
    <li role="treeitem" aria-expanded={node.expandable ? open : undefined} aria-selected={false}>
      <div className={`group flex items-center rounded ${offline ? 'opacity-45' : marked ? 'bg-[var(--bg-row)] ring-1 ring-inset ring-[var(--accent)]' : chosen ? 'bg-[var(--bg-chosen)]' : ''}`} style={{ paddingLeft: 4 + depth * 14 }} onContextMenu={menuTriggers(node.label, () => nodeMenu(serverId, node, router, active, offline)).onContextMenu}>
        {node.expandable ? (
          <button type="button" disabled={offline} onClick={() => toggle(serverId, node.path)} aria-label={open ? `${node.label} 접기` : `${node.label} 펼치기`} className="grid size-5 shrink-0 place-items-center text-muted enabled:hover:text-ink disabled:cursor-not-allowed">
            <ChevronRight size={13} aria-hidden="true" className={`transition-transform ${open ? 'rotate-90' : ''}`} />
          </button>
        ) : <span className="size-5 shrink-0" aria-hidden="true" />}
        <button
          type="button"
          data-node={keyOf(serverId, node.path)}
          onClick={(event) => { if (pick(event)) return; selectNode({ serverId, node }); if (node.href) void selectServer(serverId, router, node.href); else if (node.expandable) toggle(serverId, node.path); }}
          onDoubleClick={() => node.expandable && toggle(serverId, node.path)}
          disabled={offline}
          {...menuTriggers(node.label, () => nodeMenu(serverId, node, router, active, offline))}
          title={offline ? `${node.label} — 서버에 연결되지 않아 열 수 없습니다` : node.href ? `${node.label} — 열기 · 오른쪽 단추로 메뉴` : node.label}
          aria-current={chosen ? 'page' : undefined}
          className={`flex min-w-0 flex-1 items-center gap-1.5 py-[2px] pr-1 text-left text-[12.5px] ${offline ? 'cursor-not-allowed text-muted' : chosen ? 'font-semibold text-accent' : 'text-[var(--ink-soft)] group-hover:text-ink'}`}
        >
          {createElement(iconOf(node), { size: 13, 'aria-hidden': true, className: `shrink-0 ${chosen ? 'text-accent' : 'text-muted'}` })}
          <span className="truncate">{node.label}</span>
          {node.kind === 'folder' && count?.state === 'ready' ? <span className="ml-auto pl-1 text-[10.5px] text-muted">{count.nodes.length}</span> : null}
        </button>
      </div>
      {open && node.expandable ? <Branch serverId={serverId} path={node.path} depth={depth + 1} active={active} offline={offline} /> : null}
    </li>
  );
}

// ── 나무 찾기 ─────────────────────────────────────────────────────────────
// 뿌리 마디(서버 (연결 N개))의 돋보기 단추가 연다. 이미 받은(펼친 적 있는) 마디에서 이름으로 찾고,
// 고르면 조상 폴더를 펼치고 그 화면을 연 뒤 그 마디로 옮겨 보여 준다. Esc · 바깥 누르기로 닫는다.

const ROOT_KEY = 'tastegeo-admin.tree.root-open';
let rootOpen = true;
function toggleRoot() {
  rootOpen = !rootOpen;
  try { sessionStorage.setItem(ROOT_KEY, rootOpen ? '1' : '0'); } catch { /* 남기지 못해도 이번 화면은 그대로 */ }
  emit();
}

let searchOpen = false;
const SEARCH_BUTTON = 'tastegeo-tree-search-button';

function openTreeSearch() { searchOpen = true; emit(); }
function closeTreeSearch(returnFocus: boolean) {
  searchOpen = false;
  emit();
  if (returnFocus) document.getElementById(SEARCH_BUTTON)?.focus();
}

type Hit = { serverId: string; parentPath: string; node: TreeNode; trail: string[]; rank: number };

function searchNodes(query: string, names: Map<string, string>, offline: Set<string>): Hit[] {
  const needle = query.trim().toLowerCase();
  if (!needle) return [];
  const labels = new Map<string, string>();
  for (const [key, entry] of loaded) {
    const serverId = key.slice(0, key.indexOf('|'));
    for (const node of entry.nodes) labels.set(keyOf(serverId, node.path), node.label);
  }
  const hits: Hit[] = [];
  for (const [key, entry] of loaded) {
    const bar = key.indexOf('|');
    const serverId = key.slice(0, bar);
    if (offline.has(serverId)) continue;
    const parentPath = key.slice(bar + 1);
    for (const node of entry.nodes) {
      const at = node.label.toLowerCase().indexOf(needle);
      if (at < 0) continue;
      const trail = [names.get(serverId) ?? serverId];
      const parts = parentPath ? parentPath.split('/') : [];
      for (let index = 1; index <= parts.length; index += 1) {
        const label = labels.get(keyOf(serverId, parts.slice(0, index).join('/')));
        if (label) trail.push(label);
      }
      hits.push({ serverId, parentPath, node, trail, rank: at === 0 ? 0 : 1 });
    }
  }
  return hits
    .sort((a, b) => a.rank - b.rank || a.node.label.length - b.node.label.length || a.node.label.localeCompare(b.node.label, 'ko'))
    .slice(0, 50);
}

function Marked({ text, needle }: { text: string; needle: string }) {
  const at = text.toLowerCase().indexOf(needle.trim().toLowerCase());
  if (!needle.trim() || at < 0) return <>{text}</>;
  const end = at + needle.trim().length;
  return <>{text.slice(0, at)}<mark className="bg-transparent font-semibold text-accent">{text.slice(at, end)}</mark>{text.slice(end)}</>;
}

function TreeSearch({ names, offline }: { names: Map<string, string>; offline: Set<string> }) {
  useTreeVersion();
  const router = useRouter();
  const listId = useId();
  const boxRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const [text, setText] = useState('');
  const [at, setAt] = useState(0);
  const open = searchOpen;

  useEffect(() => { if (open) inputRef.current?.focus(); }, [open]);
  useEffect(() => {
    if (!open) return;
    const away = (event: PointerEvent) => {
      const target = event.target as Node;
      if (boxRef.current?.contains(target) || document.getElementById(SEARCH_BUTTON)?.contains(target)) return;
      closeTreeSearch(false);
    };
    window.addEventListener('pointerdown', away, true);
    return () => window.removeEventListener('pointerdown', away, true);
  }, [open]);

  if (!open) return null;
  const hits = searchNodes(text, names, offline);
  const current = Math.min(at, Math.max(0, hits.length - 1));

  const choose = (hit: Hit) => {
    // 조상 폴더를 모두 펼친다(이미 펼친 것은 그대로) — 서버 뿌리부터 부모까지.
    const parts = hit.parentPath ? hit.parentPath.split('/') : [];
    const ancestors = [''];
    for (let index = 1; index <= parts.length; index += 1) ancestors.push(parts.slice(0, index).join('/'));
    if (hit.node.expandable && !hit.node.href) ancestors.push(hit.node.path);
    for (const path of ancestors) {
      if (!expanded.has(keyOf(hit.serverId, path))) { expanded.add(keyOf(hit.serverId, path)); void loadChildren(hit.serverId, path); }
    }
    saveExpanded();
    emit();
    if (hit.node.href) void selectServer(hit.serverId, router, hit.node.href);
    setText('');
    closeTreeSearch(false);
    window.setTimeout(() => {
      const row = document.querySelector<HTMLButtonElement>(`[data-node="${CSS.escape(keyOf(hit.serverId, hit.node.path))}"]`);
      row?.scrollIntoView({ block: 'nearest' });
      row?.focus({ preventScroll: true });
    }, 80);
  };

  const onKeyDown = (event: React.KeyboardEvent<HTMLInputElement>) => {
    if (event.key === 'Escape') { event.preventDefault(); setText(''); closeTreeSearch(true); }
    else if (event.key === 'ArrowDown') { event.preventDefault(); setAt(hits.length ? (current + 1) % hits.length : 0); }
    else if (event.key === 'ArrowUp') { event.preventDefault(); setAt(hits.length ? (current - 1 + hits.length) % hits.length : 0); }
    else if (event.key === 'Enter' && hits[current]) { event.preventDefault(); choose(hits[current]); }
  };

  return (
    <div ref={boxRef} className="absolute inset-x-1 top-0 z-30">
      <div className="relative">
        <Search size={12} aria-hidden="true" className="absolute left-2 top-1/2 -translate-y-1/2 text-muted" />
        <input
          ref={inputRef}
          value={text}
          onChange={(event) => { setText(event.target.value); setAt(0); }}
          onKeyDown={onKeyDown}
          role="combobox"
          aria-expanded={text.trim() !== ''}
          aria-controls={listId}
          aria-autocomplete="list"
          aria-activedescendant={hits[current] ? `${listId}-${current}` : undefined}
          placeholder="노드 이름으로 찾기"
          aria-label="트리에서 찾기"
          className="h-7 w-full rounded border border-accent bg-[var(--bg)] pl-6 pr-6 text-xs shadow-lg focus:outline-none"
        />
        <button type="button" onClick={() => { setText(''); closeTreeSearch(true); }} aria-label="찾기 닫기" className="absolute right-1 top-1/2 grid size-5 -translate-y-1/2 place-items-center text-muted hover:text-ink"><X size={11} /></button>
      </div>
      {text.trim() ? (
        <ul id={listId} role="listbox" aria-label="찾은 노드" className="mt-0.5 max-h-[60vh] list-none overflow-y-auto rounded border border-line bg-surface p-0 py-1 shadow-lg">
          {hits.length ? hits.map((hit, index) => {
            return (
              <li
                key={keyOf(hit.serverId, hit.node.path)}
                id={`${listId}-${index}`}
                role="option"
                aria-selected={index === current}
                onMouseDown={(event) => event.preventDefault()}
                onMouseMove={() => { if (index !== current) setAt(index); }}
                onClick={() => choose(hit)}
                className={`flex cursor-pointer items-center gap-1.5 px-2 py-1 text-xs ${index === current ? 'bg-[var(--bg-chosen)] text-ink' : 'text-[var(--ink-soft)]'}`}
              >
                {createElement(iconOf(hit.node), { size: 12, 'aria-hidden': true, className: 'shrink-0 text-muted' })}
                <span className="max-w-[60%] shrink-0 truncate"><Marked text={hit.node.label} needle={text} /></span>
                <span className="min-w-0 truncate text-[10.5px] text-muted">{hit.trail.join(' › ')}</span>
              </li>
            );
          }) : <li className="px-2 py-1 text-xs text-muted">맞는 것 없음 — 한 번이라도 펼친 노드에서만 찾습니다</li>}
        </ul>
      ) : null}
    </div>
  );
}

export function ServerExplorer() {
  const servers = useServers();
  const router = useRouter();
  useTreeVersion();
  const pathname = usePathname();
  const search = useSearchParams().toString();
  useEffect(() => { here = { path: pathname, search }; pickedConnection = null; emit(); }, [pathname, search]);
  // 지금 화면이 든 마디가 보이게 — 쓰는 중인 서버와 그 화면의 첫 단 폴더를 펼친다(접어 둔 것은 다시 펼치지 않고 열기만).
  useEffect(() => {
    if (!servers.loaded || !servers.activeId) return;
    const section = sectionOf(pathname);
    if (section !== null && !rootOpen) toggleRoot();
    for (const path of section === null ? [''] : ['', section]) {
      if (!expanded.has(keyOf(servers.activeId, path))) toggle(servers.activeId, path);
    }
  }, [servers.loaded, servers.activeId, pathname]);

  useEffect(() => {
    try { rootOpen = sessionStorage.getItem(ROOT_KEY) !== '0'; } catch { /* 처음처럼 펼침 */ }
    restoreExpanded();
    // 남아 있던 펼친 노드는 고른 연결의 것만 다시 받는다 — 고르지 않은 연결에는 접속하지 않는다(사용자 지적 2026-10-04).
    const active = servers.activeId;
    for (const key of [...expanded]) {
      const bar = key.indexOf('|');
      const serverId = key.slice(0, bar);
      if (serverId === active) void loadChildren(serverId, key.slice(bar + 1));
      else expanded.delete(key);
    }
    saveExpanded();
    emit();
    // 상태 점은 고른 연결만 1분마다 묻는다. 다른 연결은 「상태 다시 묻기」를 누를 때만.
    if (active) void probeServer(active);
    const timer = window.setInterval(() => { const id = currentActiveId(); if (id) void probeServer(id); }, 60_000);
    return () => window.clearInterval(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- 첫 화면에서 한 번만(그때의 고른 연결)
  }, []);

  const rows = useMemo(() => servers.servers, [servers.servers]);
  const managing = pathname === '/admin/servers';
  useEffect(() => {
    const escape = (event: KeyboardEvent) => { if (event.key === 'Escape' && multi.size) clearMulti(); };
    window.addEventListener('keydown', escape);
    return () => window.removeEventListener('keydown', escape);
  }, []);

  // 연결 복사 · 붙여넣기(메뉴 · Ctrl+C / Ctrl+V). 붙여넣은 연결로 초점을 옮기고 결과를 잠깐 알린다.
  const [notice, setNotice] = useState<{ tone: 'ok' | 'danger'; text: string } | null>(null);
  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(null), 4000);
    return () => window.clearTimeout(timer);
  }, [notice]);
  const canPaste = Boolean(servers.copied) && servers.editable;
  const copy = (one: { id: string; name: string }) => { copyServer(one); setNotice({ tone: 'ok', text: `「${one.name}」 연결을 복사했습니다. 붙여넣으면 사본을 만듭니다.` }); };
  const paste = async () => {
    if (!servers.copied) return;
    if (!servers.editable) { setNotice({ tone: 'danger', text: '연결을 더할 수 없는 설치입니다(TASTEGEO_ADMIN_SERVERS_FILE).' }); return; }
    const { error, created } = await pasteServer();
    if (error || !created) { setNotice({ tone: 'danger', text: error ?? '붙여넣지 못했습니다.' }); return; }
    if (!rootOpen) toggleRoot();
    setNotice({ tone: 'ok', text: `「${created.name}」 연결을 만들었습니다.` });
    window.setTimeout(() => document.querySelector<HTMLButtonElement>(`[data-server="${CSS.escape(created.id)}"]`)?.focus(), 80);
  };
  const clipboardKeys = (one: { id: string; name: string } | null) => (event: React.KeyboardEvent<HTMLElement>) => {
    if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
    const key = event.key.toLowerCase();
    if (key === 'c' && one) { event.preventDefault(); copy(one); }
    else if (key === 'v' && servers.copied) { event.preventDefault(); void paste(); }
  };
  const rootMenu = (): MenuEntry[] => [
    { label: '붙여넣기', icon: ClipboardPaste, shortcut: 'Ctrl+V', disabled: !canPaste, onSelect: () => { void paste(); } },
    { label: '연결 더하기…', icon: Plus, disabled: !servers.editable, onSelect: () => router.push('/admin/servers?action=add') },
    'separator',
    { label: '연결 관리', icon: Settings2, onSelect: () => router.push('/admin/servers') },
  ];

  return (
    <div className="relative mb-2 border-b border-line pb-2 pt-1.5">
      <TreeSearch names={new Map(rows.map((one) => [one.id, one.name]))} offline={new Set(rows.filter((one) => servers.statuses[one.id]?.state === 'offline').map((one) => one.id))} />
      {!servers.loaded ? <p className="px-2 py-1 text-xs text-muted">불러오는 중…</p> : null}
      {servers.error ? <p role="alert" className="px-2 py-1 text-xs text-danger">{servers.error}</p> : null}
      <ul aria-label="연결 트리" role="tree" className="m-0 list-none p-0">
        {/* 뿌리 마디: {아이콘} 서버 (연결 N개) ……… {찾기} + — 고르면 연결 관리 화면, 그 화면에서는 다른 마디처럼 칠한다. */}
        <li role="treeitem" aria-expanded={rootOpen} aria-selected={managing}>
          <div className={`group flex items-center rounded ${managing && pickedConnection === null ? 'bg-[var(--bg-chosen)]' : ''}`}>
            <button type="button" onClick={toggleRoot} aria-label={rootOpen ? '서버 접기' : '서버 펼치기'} className="grid size-6 shrink-0 place-items-center text-muted hover:text-ink">
              <ChevronRight size={14} aria-hidden="true" className={`transition-transform ${rootOpen ? 'rotate-90' : ''}`} />
            </button>
            <Link
              href="/admin/servers"
              aria-current={managing ? 'page' : undefined}
              onContextMenu={menuTriggers('서버', rootMenu).onContextMenu}
              onKeyDown={(event) => { clipboardKeys(null)(event); menuTriggers('서버', rootMenu).onKeyDown(event); }}
              title="연결 관리"
              className={`flex min-w-0 flex-1 items-center gap-2 py-0.5 pr-1 text-left no-underline ${managing ? 'font-semibold text-accent' : 'text-[var(--ink-soft)] group-hover:text-ink'}`}
            >
              <Server size={14} aria-hidden="true" className={`shrink-0 ${managing ? 'text-accent' : 'text-muted'}`} />
              <span className="truncate">{`서버 (연결 ${rows.length}개)`}</span>
            </Link>
            <button type="button" id={SEARCH_BUTTON} onClick={openTreeSearch} title="트리에서 찾기" aria-label="트리에서 찾기" className="grid size-6 shrink-0 place-items-center rounded text-muted hover:text-ink">
              <Search size={13} aria-hidden="true" />
            </button>
            <button
              type="button"
              disabled={!servers.editable}
              onClick={() => router.push('/admin/servers?action=add')}
              title={servers.editable ? '연결 더하기' : '연결을 더할 수 없는 설치입니다(TASTEGEO_ADMIN_SERVERS_FILE)'}
              aria-label="연결 더하기"
              className="grid size-6 shrink-0 place-items-center rounded text-muted enabled:hover:text-ink disabled:cursor-not-allowed disabled:opacity-45"
            >
              <Plus size={14} aria-hidden="true" />
            </button>
          </div>
          {multi.size > 1 ? <p className="mx-1 my-0.5 rounded bg-[var(--bg-row)] px-2 py-1 text-[11.5px] text-[var(--ink-soft)]">{multi.size}개 고름 — 오른쪽 단추로 묶음 작업 · Esc 로 풀기</p> : null}
          {notice ? <p role="status" className={`mx-1 my-0.5 rounded px-2 py-1 text-[11.5px] ${notice.tone === 'ok' ? 'text-[var(--ink-soft)]' : 'text-danger'}`}>{notice.text}</p> : null}
          {rootOpen ? (
        <ul className="m-0 list-none p-0" role="group">
        {rows.map((one) => {
          const chosen = one.id === servers.activeId;
          const status = servers.statuses[one.id];
          const offline = status?.state === 'offline';
          const open = expanded.has(keyOf(one.id, ''));
          const connectionMenu = (): MenuEntry[] => [
                    { label: '이 연결 사용', icon: CircleCheck, disabled: chosen, onSelect: () => { void selectServer(one.id, router); } },
                    { label: open ? '접기' : '펼치기', icon: open ? ChevronsDownUp : ChevronsUpDown, onSelect: () => toggle(one.id, '') },
                    { label: '트리 다시 받기', icon: RefreshCw, disabled: offline, onSelect: () => { if (!open) toggle(one.id, ''); reloadServer(one.id); } },
                    { label: '상태 다시 묻기', icon: ServerCog, onSelect: () => { void probeServer(one.id); } },
                    'separator',
                    { label: '복사', icon: CopyPlus, shortcut: 'Ctrl+C', onSelect: () => copy(one) },
                    { label: '붙여넣기', icon: ClipboardPaste, shortcut: 'Ctrl+V', disabled: !canPaste, onSelect: () => { void paste(); } },
                    { label: '주소 복사', icon: Copy, onSelect: () => copyText(one.baseUrl) },
                    { label: '연결 수정…', icon: Settings2, disabled: !servers.editable, onSelect: () => router.push(`/admin/servers?action=edit&id=${encodeURIComponent(one.id)}`) },
          ];
          return (
            <li key={one.id} role="treeitem" aria-expanded={open} aria-selected={pickedConnection === one.id}>
              {/* 칠하기는 늘 하나 — 누른 연결 줄, 아니면 지금 화면의 노드. 쓰는 연결은 파란 굵은 이름으로도 알린다. */}
              <div className={`group flex items-center rounded ${pickedConnection === one.id ? 'bg-[var(--bg-chosen)]' : ''}`} style={{ paddingLeft: 14 }}>
                <button type="button" onClick={() => toggle(one.id, '')} aria-label={open ? `${one.name} 접기` : `${one.name} 펼치기`} className="grid size-6 shrink-0 place-items-center text-muted hover:text-ink">
                  <ChevronRight size={14} aria-hidden="true" className={`transition-transform ${open ? 'rotate-90' : ''}`} />
                </button>
                <button
                  type="button"
                  data-server={one.id}
                  onClick={() => { pickConnection(one.id); selectNode({ serverId: one.id, node: null }); void selectServer(one.id, router); }}
                  {...menuTriggers(one.name, connectionMenu)}
                  onKeyDown={(event) => { clipboardKeys(one)(event); menuTriggers(one.name, connectionMenu).onKeyDown(event); }}
                  aria-current={chosen ? 'true' : undefined}
                  title={`${one.name} · ${KIND_LABELS[one.kind]} · ${one.baseUrl}${status ? `\n${status.message}` : ''}\n누르면 이 연결을 사용합니다`}
                  className={`flex min-w-0 flex-1 items-center gap-2 py-0.5 pr-1 text-left ${chosen ? 'text-ink' : 'text-[var(--ink-soft)] group-hover:text-ink'}`}
                >
                  <KindIcon kind={one.kind} />
                  {/* 한 줄 — 이름 뒤에 흐린 주소(넘치면 주소부터 줄어든다, 전체는 title). */}
                  <span className="flex min-w-0 flex-1 items-baseline gap-1.5">
                    <span className={`max-w-full shrink-0 truncate ${chosen ? 'font-semibold text-accent' : ''}`}>{one.name}</span>
                    <span className="min-w-0 truncate font-mono text-[10.5px] text-muted">{one.baseUrl.replace(/^https?:\/\//, '')}</span>
                  </span>
                  <StatusDot status={status} />
                </button>
                {open ? (
                  <button type="button" onClick={() => reloadServer(one.id)} title="이 연결의 트리 다시 받기" aria-label={`${one.name} 트리 다시 받기`} className="mr-1 hidden size-6 place-items-center rounded text-muted hover:text-ink group-hover:grid">
                    <RefreshCw size={11} aria-hidden="true" />
                  </button>
                ) : null}
              </div>
              {open ? <Branch serverId={one.id} path="" depth={2} active={chosen} offline={offline} /> : null}
            </li>
          );
        })}
        </ul>
          ) : null}
        </li>
      </ul>
      <TreeMenu />
    </div>
  );
}
