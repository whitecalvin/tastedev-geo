'use client';

import { connectionVersionOf, refreshServers } from './server-store';

import { createElement, useEffect, useLayoutEffect, useId, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import Link from 'next/link';
import { usePathname, useRouter, useSearchParams } from 'next/navigation';
import {
  BookOpen, Boxes, ChevronRight, ChevronsDownUp, ChevronsUpDown, Copy, Database, ExternalLink, Folder, FolderOpen, Gauge, Globe, Image as ImageIcon, Layers3, LoaderCircle, Map as MapIcon, Pencil, Plus, RefreshCw, ScrollText, Search, ServerCog, Settings, Settings2, ShieldCheck, Table2, Trash2, Wrench, X, Server, Activity, Cog, Grid3x3, Group, HardDrive, LayoutDashboard, Mountain, Network, Palette, Shapes, ClipboardPaste, CopyPlus, CircleCheck, Wand2, Grid2x2, Logs, ChartLine, GitCompare, DatabaseBackup, ClipboardCheck, FileDown, FileUp, ClipboardCopy, History,
} from 'lucide-react';
import { KIND_LABELS } from '@/lib/servers/kinds';
import type { TreeNode, TreeNodeKind } from '@/lib/servers/tree';
import { isResourceId, resourceDefinitions } from '@/lib/tastegeo/resources';
import { KindIcon, StatusDot } from './server-badges';
import { connectionKindOf, connectionNameOf, copyServer, currentActiveId, pasteServer, probeServer, selectServer, useServers } from './server-store';
import { groupPayload, parseLayerGroup, placeMember, removeMember, type GroupMember } from '@/lib/tastegeo/layer-group';
import { menuTriggers, TreeMenu, type MenuEntry } from './tree-menu';
import { catalogHref, resourceOfHref } from '@/lib/servers/catalog-links';
import { bulkKind, bulkLabel, type BulkItem } from '@/lib/tastegeo/bulk';
import { openBulk } from '@/components/bulk-actions';
import { styleEditorHref } from '@/lib/tastegeo/sld-editor';
import { useT, tr } from '@/lib/i18n/client';
import { bundleToPaste, copyBundle, exportBundleFile, openBundleImport, pickBundleFile, type CopiedBundle } from '@/components/catalog-bundle';
import { bundleRootOfPath } from '@/lib/catalog-bundle/tree-root';
import { openSnapshots } from '@/components/catalog-snapshots';
import type { BundleRoot } from '@/lib/catalog-bundle/model';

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
const dataKeyOf = (serverId: string, path: string) => `${keyOf(serverId, path)}|@${connectionVersionOf(serverId)}`;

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
  if (!connectionVersionOf(serverId)) await refreshServers();
  const targetVersion = connectionVersionOf(serverId);
  const key = dataKeyOf(serverId, path);
  for (const old of loaded.keys()) if (old.startsWith(keyOf(serverId, path) + '|@') && old !== key) loaded.delete(old);
  const before = loaded.get(key);
  if (!force && before && before.state !== 'failed') return;
  loaded.set(key, { state: 'loading', nodes: before?.nodes ?? [] });
  emit();
  try {
    const response = await fetch(`/api/servers/${encodeURIComponent(serverId)}/tree?path=${encodeURIComponent(path)}`, { cache: 'no-store', headers: { 'x-tastegeo-connection': serverId, 'x-tastegeo-connection-version': targetVersion } });
    const body = await response.json();
    if (!response.ok) throw new Error(body?.message ?? tr('받지 못했습니다.'));
    if (connectionVersionOf(serverId) !== targetVersion) return;
    loaded.set(key, { state: 'ready', nodes: body.nodes as TreeNode[] });
  } catch (error) {
    if (connectionVersionOf(serverId) !== targetVersion) return;
    loaded.set(key, { state: 'failed', nodes: [], error: error instanceof Error ? error.message : tr('받지 못했습니다.') });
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
  folder: Folder, workspace: Boxes, datastore: Database, coveragestore: HardDrive, wmsstore: Globe, wfsstore: Globe, featuretype: Table2,
  coverage: ImageIcon, layer: Layers3, style: Palette, layergroup: Group, service: Globe, namespace: BookOpen,
  dashboard: LayoutDashboard, map: MapIcon, tilecache: Grid2x2, status: Activity, settings: Settings, logging: ScrollText, logs: Logs, monitor: ChartLine, backup: DatabaseBackup, security: ShieldCheck, operations: Wrench, 'control-flow': Gauge,
};

const FOLDER_ICONS: Record<string, typeof Folder> = {
  workspaces: Boxes, namespaces: BookOpen, services: Network, system: Cog,
  datastores: Database, coveragestores: HardDrive, wmsstores: Globe, wfsstores: Globe, layers: Layers3, styles: Palette, layergroups: Group,
};

const SERVICE_ICONS: Record<string, typeof Folder> = { wms: MapIcon, wfs: Shapes, wmts: Grid3x3, wcs: Mountain, csw: BookOpen };

function iconOf(node: TreeNode): typeof Folder {
  const last = node.path.split('/').at(-1) ?? '';
  if (node.kind === 'folder') return FOLDER_ICONS[last] ?? Folder;
  if (node.kind === 'service') return SERVICE_ICONS[last] ?? Globe;
  return ICONS[node.kind];
}

/** 지금 보는 화면 — 사용 중인 서버의 마디 중 주소가 같은 것을 칠한다(주소의 ?workspace= … 까지 같아야). */
let here = { path: '', search: '' };
/** 고른 연결 노드 — 연결 줄을 누르면 그 줄이 선택되고, 하위 화면을 누르거나 주소가 바뀌면 지금 화면의 노드로 선택이 돌아간다. 칠하는 것은 늘 하나. */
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
  const entry = loaded.get(dataKeyOf(serverId, path));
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

// Shared lanes: 20px toggle, 14px icon, 6px label gap; one 20px step per level.
const TREE_STEP = 20;
const treeInset = (depth: number) => 4 + depth * TREE_STEP;
const treeLabelInset = (depth: number) => treeInset(depth) + 20 + 14 + 6;

function Branch({ serverId, path, depth, active, offline }: { serverId: string; path: string; depth: number; active: boolean; offline: boolean }) {
  const t = useT();
  useTreeVersion();
  const entry = loaded.get(dataKeyOf(serverId, path));
  const pad = { paddingLeft: treeLabelInset(depth) };
  if (offline && path !== '') return null;
  if (!entry || (entry.state === 'loading' && entry.nodes.length === 0)) {
    return <p className="flex items-center gap-1.5 py-1 text-xs text-muted" style={{ paddingLeft: treeInset(depth) + 20 }}><LoaderCircle size={14} className="shrink-0 animate-spin" aria-hidden="true" />{t('받는 중…')}</p>;
  }
  if (entry.state === 'failed') {
    return (
      <p className="flex items-center gap-2 py-1 text-xs text-danger" style={pad}>
        <span className="min-w-0 truncate" title={entry.error}>{entry.error}</span>
        <button type="button" className="shrink-0 underline" onClick={() => void loadChildren(serverId, path, true)}>{t('다시')}</button>
      </p>
    );
  }
  const visible = entry.nodes;
  if (visible.length === 0) return <p className="py-1 text-xs text-muted" style={pad}>{t('없음')}</p>;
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
  if (pathname.startsWith('/admin/services/') || pathname === '/admin/tile-cache') return 'services';
  if (pathname === '/admin/catalog/namespaces') return 'namespaces';
  if (pathname === '/admin/catalog/global-styles') return 'styles';
  if (pathname === '/admin/catalog/global-layer-groups') return 'layergroups';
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

// ── 끌어 놓기: 레이어를 레이어 그룹에 넣고 차례를 바꾼다 ─────────────────────────
// 레이어 노드(레이어 폴더 · 그룹 구성원)를 끌어 그룹 노드에 놓으면 끝에, 구성원 위에 놓으면 그 앞에 넣는다(이미 있으면 옮긴다).
// 쓰는 중인 연결에서만(관리 API 가 고른 연결로 가므로). 결과는 탐색기 위에 잠깐 알린다.
const DRAG_TYPE = 'application/x-tastegeo-layer';
let dropTarget: string | null = null;
let treeNotice: { tone: 'ok' | 'danger'; text: string } | null = null;
function setDropTarget(key: string | null) { if (dropTarget !== key) { dropTarget = key; emit(); } }
function setTreeNotice(next: typeof treeNotice) {
  treeNotice = next; emit();
  if (next) window.setTimeout(() => { if (treeNotice === next) { treeNotice = null; emit(); } }, 4000);
}

async function saveGroup(serverId: string, workspace: string, group: string, change: (members: GroupMember[]) => GroupMember[], done: string) {
  if (serverId !== currentActiveId()) { setTreeNotice({ tone: 'danger', text: tr('그 연결을 먼저 사용하세요(연결 줄을 누르면 됩니다).') }); return; }
  const url = `/api/tastegeo/catalog/layer-groups/${encodeURIComponent(group)}?${new URLSearchParams({ workspace })}`;
  try {
    const response = await fetch(url, { cache: 'no-store' });
    if (!response.ok) throw new Error(tr('그룹을 읽지 못했습니다(HTTP {0})', response.status));
    const current = parseLayerGroup(await response.json());
    if (!current) throw new Error(tr('그룹 문서를 읽지 못했습니다.'));
    const members = change(current.members);
    const saved = await fetch(url, { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ payload: groupPayload(connectionKindOf(serverId) ?? 'tastegeo', current, members) }) });
    if (!saved.ok) {
      const text = await saved.text().catch(() => '');
      let message = `HTTP ${saved.status}`; try { message = JSON.parse(text).message ?? message; } catch { message = text.replace(/\s+/g, ' ').trim().slice(0, 160) || message; }
      throw new Error(message);
    }
    const path = `workspaces/${encodeURIComponent(workspace)}/layergroups/${encodeURIComponent(group)}`;
    if (!expanded.has(keyOf(serverId, path))) { expanded.add(keyOf(serverId, path)); saveExpanded(); }
    await loadChildren(serverId, path, true);
    setTreeNotice({ tone: 'ok', text: done });
  } catch (error) {
    setTreeNotice({ tone: 'danger', text: tr('레이어 그룹 {0} 을(를) 바꾸지 못했습니다 — {1}', group, error instanceof Error ? error.message : tr('알 수 없는 오류')) });
  }
}

// GeoServer 연결 줄이나 설정 묶음으로 옮길 수 있는 마디(워크스페이스 · 저장소 · 레이어 · 스타일 …)를 끌어
// TASTEGEO 연결 줄에 놓으면 그 범위로 채운 전환 마법사를 연다. 경로 ''(연결 줄)는 서버 전체.
const MIGRATE_DRAG_TYPE = 'application/x-tastegeo-migrate';
function canMigrate(serverId: string, path: string) { return connectionKindOf(serverId) === 'geoserver' && (path === '' || bundleRootOfPath(path) !== null); }
function startMigrationDrag(event: React.DragEvent, serverId: string, path: string, label: string) {
  event.dataTransfer.setData(MIGRATE_DRAG_TYPE, JSON.stringify({ serverId, path }));
  event.dataTransfer.setData('text/plain', label);
}

/** 연결 줄의 끌어 놓기 — GeoServer 연결은 끌고(서버 전체), TASTEGEO 연결은 GeoServer 마디를 받는다. */
function migrationDropProps(target: { id: string; kind: string; name: string }, router: Router, offline: boolean) {
  if (target.kind === 'geoserver') {
    return {
      draggable: !offline,
      onDragStart: (event: React.DragEvent) => { startMigrationDrag(event, target.id, '', target.name); event.dataTransfer.effectAllowed = 'copy'; },
    };
  }
  if (target.kind !== 'tastegeo') return {};
  const key = keyOf(target.id, '');
  return {
    onDragOver: (event: React.DragEvent) => {
      if (!event.dataTransfer.types.includes(MIGRATE_DRAG_TYPE)) return;
      event.preventDefault();
      event.dataTransfer.dropEffect = 'copy';
      setDropTarget(key);
    },
    onDragLeave: () => { if (dropTarget === key) setDropTarget(null); },
    onDrop: (event: React.DragEvent) => {
      setDropTarget(null);
      let dragged: { serverId: string; path: string } | null = null;
      try { dragged = JSON.parse(event.dataTransfer.getData(MIGRATE_DRAG_TYPE)); } catch { dragged = null; }
      if (!dragged || typeof dragged.path !== 'string') return;
      event.preventDefault();
      const root = dragged.path ? bundleRootOfPath(dragged.path) : null;
      const scope: Record<string, string> = !root ? { workspace: '' } : root.kind === 'workspace' ? { workspace: root.workspace } : { path: dragged.path };
      router.push(`/admin/servers/migration?${new URLSearchParams({ source: dragged.serverId, target: target.id, ...scope })}`);
    },
  };
}

/** 끌어 놓기 속성 — 레이어 노드는 끌고, 그룹 · 구성원 노드는 받는다. GeoServer 의 옮길 수 있는 마디도 끈다(전환 마법사). */
function dragProps(serverId: string, node: TreeNode, offline: boolean) {
  const target = node.group ? { workspace: node.group.workspace, group: node.group.name, before: null as number | null }
    : node.member ? { workspace: node.member.workspace, group: node.member.group, before: node.member.index } : null;
  const key = keyOf(serverId, node.path);
  return {
    draggable: (Boolean(node.layer) || canMigrate(serverId, node.path)) && !offline,
    onDragStart: (event: React.DragEvent) => {
      const migrate = canMigrate(serverId, node.path);
      if (migrate) { startMigrationDrag(event, serverId, node.path, node.label); event.dataTransfer.effectAllowed = 'copy'; }
      if (!node.layer) return;
      event.dataTransfer.setData(DRAG_TYPE, JSON.stringify({ serverId, layer: node.layer }));
      event.dataTransfer.setData('text/plain', node.layer);
      event.dataTransfer.effectAllowed = 'copyMove';
    },
    onDragEnd: () => setDropTarget(null),
    onDragOver: (event: React.DragEvent) => {
      if (!target || offline || !event.dataTransfer.types.includes(DRAG_TYPE)) return;
      event.preventDefault();
      event.dataTransfer.dropEffect = node.member ? 'move' : 'copy';
      setDropTarget(key);
    },
    onDragLeave: () => { if (dropTarget === key) setDropTarget(null); },
    onDrop: (event: React.DragEvent) => {
      setDropTarget(null);
      if (!target) return;
      event.preventDefault();
      let dragged: { serverId: string; layer: string } | null = null;
      try { dragged = JSON.parse(event.dataTransfer.getData(DRAG_TYPE)); } catch { dragged = null; }
      if (!dragged) return;
      if (dragged.serverId !== serverId) { setTreeNotice({ tone: 'danger', text: tr('다른 연결의 레이어는 넣을 수 없습니다.') }); return; }
      const layer = dragged.layer;
      void saveGroup(serverId, target.workspace, target.group, (members) => placeMember(members, layer, target.before),
        target.before === null ? tr('{0} 을(를) {1} 끝에 넣었습니다.', layer, target.group) : tr('{0} 을(를) {1} 의 {2}번째 자리로 옮겼습니다.', layer, target.group, target.before + 1));
    },
  };
}

function copyText(text: string) { void navigator.clipboard?.writeText(text).catch(() => undefined); }

type Router = ReturnType<typeof useRouter>;

// 설정 내보내기 · 가져오기 · 복사 · 붙여넣기(components/catalog-bundle.tsx) — 누른 연결에 바로 묻는다(고른 연결이 아니어도).
// 가져오기 · 붙여넣기는 연결 줄(서버 전체)과 워크스페이스 마디에서만 — 워크스페이스에 붙여넣으면 그 워크스페이스로 바꿔 넣는다.
function bundleEntries(serverId: string, root: BundleRoot, workspace: string | null, offline: boolean): MenuEntry[] {
  const name = connectionNameOf(serverId) ?? serverId;
  const importFrom = (source: CopiedBundle | null) => {
    if (source) openBundleImport({ serverId, source, workspace, onDone: () => reloadServer(serverId) });
  };
  const entries: MenuEntry[] = [
    { label: tr('설정 내보내기(파일)…'), icon: FileDown, disabled: offline, onSelect: () => { void exportBundleFile(serverId, name, root).then(setTreeNotice); } },
    { label: tr('설정 복사'), icon: ClipboardCopy, disabled: offline, onSelect: () => { void copyBundle(serverId, name, root).then(setTreeNotice); } },
  ];
  if (root.kind === 'server' || root.kind === 'workspace') {
    entries.push(
      { label: tr('설정 가져오기(파일)…'), icon: FileUp, disabled: offline, onSelect: () => { pickBundleFile().then(importFrom, (error: unknown) => setTreeNotice({ tone: 'danger', text: error instanceof Error ? error.message : String(error) })); } },
      { label: tr('설정 붙여넣기…'), icon: ClipboardPaste, disabled: offline, onSelect: () => { void bundleToPaste().then((source) => (source ? importFrom(source) : setTreeNotice({ tone: 'danger', text: tr('붙여넣을 설정이 없습니다. 먼저 설정을 복사하세요.') }))); } },
    );
  }
  return entries;
}

/** 마디 하나의 맥락 메뉴 — 열기 · 새 탭 · (카탈로그면) 만들기 · 수정 · 삭제 · 펼치기 · 다시 받기 · 이름 복사. */
function nodeMenu(serverId: string, node: TreeNode, router: Router, active: boolean, offline: boolean): MenuEntry[] {
  if (multi.size > 1 && multi.has(keyOf(serverId, node.path))) return bulkMenu(serverId, offline);
  const go = (href: string) => { void selectServer(serverId, router, href); };
  const entries: MenuEntry[] = [];
  if (node.href) {
    entries.push({ label: tr('열기'), icon: FolderOpen, disabled: offline, onSelect: () => go(node.href!) });
    // 새 탭은 이 브라우저의 「쓰는 서버」로 열리므로 쓰는 중인 서버의 마디에서만.
    entries.push({ label: tr('새 탭에서 열기'), icon: ExternalLink, disabled: offline || !active, onSelect: () => { window.open(node.href, '_blank', 'noopener'); } });
  }
  const [path, query = ''] = (node.href ?? '').split('?');
  const slug = path.startsWith('/admin/catalog/') ? path.slice('/admin/catalog/'.length) : '';
  // 스타일 — 편집기(components/sld-editor.tsx)에서 만들고 고친다. 삭제는 카탈로그 화면의 확인 창으로.
  // 그룹 구성원 — 그룹에서 빼기(레이어 자체는 그대로).
  if (node.member && node.layer) {
    const { workspace, group } = node.member;
    const layer = node.layer;
    entries.push('separator', { label: tr('그룹 {0} 에서 빼기', group), icon: X, disabled: offline, onSelect: () => { void saveGroup(serverId, workspace, group, (members) => removeMember(members, layer), tr('{0} 을(를) {1} 에서 뺐습니다.', layer, group)); } });
  }
  if (node.kind === 'style') {
    const scope = new URLSearchParams(query);
    const styleWorkspace = scope.get('workspace');
    const name = scope.get('name') ?? node.label;
    const list = styleWorkspace ? catalogHref('styles', { workspace: styleWorkspace, name }) : catalogHref('global-styles', { name });
    entries.push('separator',
      { label: tr('편집기로 수정…'), icon: Pencil, disabled: offline, onSelect: () => go(styleEditorHref({ workspace: styleWorkspace, name })) },
      { label: tr('삭제…'), icon: Trash2, danger: true, disabled: offline, onSelect: () => go(withAction(list, 'delete')) });
  }
  const styleFolder = slug === 'styles' || slug === 'global-styles';
  if (styleFolder && !new URLSearchParams(query).has('name')) {
    const styleWorkspace = new URLSearchParams(query).get('workspace');
    entries.push('separator', { label: tr('새 스타일(편집기)…'), icon: Plus, disabled: offline, onSelect: () => go(styleEditorHref({ workspace: styleWorkspace, create: true })) });
  }
  if (isResourceId(slug) && !styleFolder) {
    const definition = resourceDefinitions[slug];
    const named = new URLSearchParams(query).has('name');
    const catalog: MenuEntry[] = [];
    if (named) {
      catalog.push({ label: tr('수정…'), icon: Pencil, disabled: offline, onSelect: () => go(withAction(node.href!, 'edit')) });
      // 저장소면 그 아래 것(피처 타입 · 커버리지 · 외부 WMS 레이어)을 바로 만든다.
      const child = node.kind === 'datastore' ? 'feature-types' : node.kind === 'coveragestore' ? 'coverages' : node.kind === 'wmsstore' ? 'wms-layers' : null;
      if (child) {
        const scope = new URLSearchParams(query);
        const href = `/admin/catalog/${child}?workspace=${encodeURIComponent(scope.get('workspace') ?? '')}&store=${encodeURIComponent(scope.get('name') ?? '')}`;
        catalog.push({ label: tr('{0} 새로 만들기…', tr(resourceDefinitions[child].singular)), icon: Plus, disabled: offline, onSelect: () => go(withAction(href, 'create')) });
      }
      catalog.push({ label: tr('삭제…'), icon: Trash2, danger: true, disabled: offline, onSelect: () => go(withAction(node.href!, 'delete')) });
    } else if (definition.canCreate) {
      catalog.push({ label: tr('{0} 새로 만들기…', tr(definition.singular)), icon: Plus, disabled: offline, onSelect: () => go(withAction(node.href!, 'create')) });
    }
    // 저장소 마법사 — 워크스페이스 · 데이터스토어 · 커버리지스토어 폴더에서(JSON 없이 저장소 만들고 레이어 게시).
    const scope = new URLSearchParams(query);
    const workspace = slug === 'workspaces' ? scope.get('name') : scope.get('workspace');
    const workspaceItem = slug === 'workspaces' && scope.has('name');
    const storeFolder = (slug === 'datastores' || slug === 'coverage-stores') && !scope.has('name');
    if (workspace && (workspaceItem || storeFolder)) {
      const wizard = `/admin/catalog/new-store?workspace=${encodeURIComponent(workspace)}${slug === 'coverage-stores' ? '&kind=raster' : ''}`;
      catalog.unshift({ label: tr('저장소 마법사…'), icon: Wand2, disabled: offline, onSelect: () => go(wizard) });
    }
    if (catalog.length) entries.push('separator', ...catalog);
  }
  const bundleRoot = bundleRootOfPath(node.path);
  if (bundleRoot) entries.push('separator', ...bundleEntries(serverId, bundleRoot, bundleRoot.kind === 'workspace' ? bundleRoot.workspace : null, offline));
  if (node.expandable) {
    const open = expanded.has(keyOf(serverId, node.path));
    entries.push('separator',
      { label: open ? tr('접기') : tr('펼치기'), icon: open ? ChevronsDownUp : ChevronsUpDown, disabled: offline, onSelect: () => toggle(serverId, node.path) },
      { label: tr('다시 받기'), icon: RefreshCw, disabled: offline, onSelect: () => { if (!expanded.has(keyOf(serverId, node.path))) toggle(serverId, node.path); else void loadChildren(serverId, node.path, true); } });
  }
  entries.push('separator', { label: tr('이름 복사'), icon: Copy, onSelect: () => copyText(node.label) });
  return entries;
}

/** 여러 개 고른 위에서의 메뉴 — 묶음 지우기 · (레이어) 기본 스타일 바꾸기 · 이름 복사 · 풀기. */
function bulkMenu(serverId: string, offline: boolean): MenuEntry[] {
  const items = multiItems();
  const kind = bulkKind(items);
  const names = [...multi.values()].map((one) => one.node.label);
  const done = () => { refreshServerTree(serverId); clearMulti(); };
  const label = kind ? bulkLabel(kind) : tr('항목');
  const entries: MenuEntry[] = [
    { label: tr('{0} {1}개 지우기…', label, items.length), icon: Trash2, danger: true, disabled: offline || !kind || items.length < 2, onSelect: () => openBulk({ action: 'delete', items, serverId, onDone: done }) },
  ];
  if (kind === 'layers') entries.push({ label: tr('기본 스타일 바꾸기({0}개)…', items.length), icon: Palette, disabled: offline, onSelect: () => openBulk({ action: 'style', items, serverId, onDone: done }) });
  entries.push('separator',
    { label: tr('이름 복사({0}개)', names.length), icon: Copy, onSelect: () => copyText(names.join('\n')) },
    { label: tr('선택 풀기'), icon: X, shortcut: 'Esc', onSelect: clearMulti });
  return entries;
}

function TreeRow({ serverId, node, depth, active, offline, siblings, index, parent }: { serverId: string; node: TreeNode; depth: number; active: boolean; offline: boolean; siblings: TreeNode[]; index: number; parent: string }) {
  const t = useT();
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
  const count = loaded.get(dataKeyOf(serverId, node.path));
  return (
    <li role="treeitem" aria-expanded={node.expandable ? open : undefined} aria-selected={chosen || marked}>
      <div
        className={`group flex items-center rounded ${offline ? 'opacity-45' : marked ? 'bg-[var(--bg-row)] ring-1 ring-inset ring-[var(--accent)]' : chosen ? 'bg-[var(--bg-chosen)]' : ''} ${dropTarget === keyOf(serverId, node.path) ? (node.member ? 'shadow-[inset_0_2px_0_var(--accent)]' : 'ring-2 ring-inset ring-[var(--accent)]') : ''}`}
        style={{ paddingLeft: treeInset(depth) }}
        onContextMenu={menuTriggers(node.label, () => nodeMenu(serverId, node, router, active, offline)).onContextMenu}
        {...dragProps(serverId, node, offline)}
        title={node.layer ? t('끌어서 레이어 그룹에 넣거나, 구성원 위에 놓아 차례를 바꿉니다') : canMigrate(serverId, node.path) ? t('끌어서 TASTEGEO 연결에 놓으면 GeoServer 전환 마법사를 엽니다') : undefined}
      >
        {node.expandable ? (
          <button type="button" data-tree-toggle tabIndex={-1} disabled={offline} onClick={() => toggle(serverId, node.path)} aria-label={open ? t('{0} 접기', node.label) : t('{0} 펼치기', node.label)} className="grid size-5 shrink-0 place-items-center text-muted enabled:hover:text-ink disabled:cursor-not-allowed">
            <ChevronRight size={13} aria-hidden="true" className={`transition-transform ${open ? 'rotate-90' : ''}`} />
          </button>
        ) : <span className="size-5 shrink-0" aria-hidden="true" />}
        <button
          type="button"
          data-node={keyOf(serverId, node.path)}
          data-tree-row
          data-tree-label={t(node.label)}
          onClick={(event) => { if (pick(event)) return; if (node.href) void selectServer(serverId, router, node.href, () => { pickConnection(null); selectNode({ serverId, node }); }); else { selectNode({ serverId, node }); if (node.expandable) toggle(serverId, node.path); } }}
          onDoubleClick={() => node.expandable && toggle(serverId, node.path)}
          disabled={offline}
          {...menuTriggers(node.label, () => nodeMenu(serverId, node, router, active, offline))}
          onKeyDown={(event) => {
            // F2 — 메뉴의 수정 항목(카탈로그 수정 · 스타일 편집기), Delete — 메뉴의 지우기 항목(확인 창)을 그대로 연다.
            const icon = event.key === 'F2' ? Pencil : event.key === 'Delete' ? Trash2 : null;
            if (icon && !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey) {
              const entry = nodeMenu(serverId, node, router, active, offline).find((one) => one !== 'separator' && one.icon === icon && !one.disabled);
              if (entry && entry !== 'separator') { event.preventDefault(); entry.onSelect(); }
              return;
            }
            menuTriggers(node.label, () => nodeMenu(serverId, node, router, active, offline)).onKeyDown(event);
          }}
          title={offline ? t('{0} — 서버에 연결되지 않아 열 수 없습니다', node.label) : node.href ? t('{0} — 열기 · 오른쪽 단추로 메뉴', node.label) : node.label}
          aria-current={chosen ? 'page' : undefined}
          className={`flex min-w-0 flex-1 items-center gap-1.5 py-[2px] pr-1 text-left text-[12.5px] ${offline ? 'cursor-not-allowed text-muted' : chosen ? 'font-semibold text-accent' : 'text-[var(--ink-soft)] group-hover:text-ink'}`}
        >
          {createElement(iconOf(node), { size: 14, 'aria-hidden': true, className: `shrink-0 ${chosen ? 'text-accent' : 'text-muted'}` })}
          <span className="truncate">{t(node.label)}</span>
          {node.kind === 'folder' && count?.state === 'ready' ? <span className="ml-auto pl-1 text-[10.5px] text-muted">{count.nodes.length}</span> : null}
        </button>
      </div>
      {open && node.expandable ? <Branch serverId={serverId} path={node.path} depth={depth + 1} active={active} offline={offline} /> : null}
    </li>
  );
}

// ── 키보드로 나무 다니기 ─────────────────────────────────────────────────────
// 줄 단추(data-tree-row)에서: ↑ ↓ 보이는 앞 · 다음 줄, Home · End 처음 · 끝 줄, → 펼치기(펼쳐 있으면 첫 아이),
// ← 접기(접혀 있으면 부모 줄), 글자 — 그 글자로 시작하는 다음 줄(빨리 이어 치면 이어진 글자로).
// Enter · Space 는 줄 단추가 그대로 연다. F2 는 수정, Delete 는 지우기 확인 창(여러 개 골랐으면 묶음 지우기),
// 메뉴 키 · Shift+F10 은 메뉴. 트리는 Tab 한 번으로 들어가고 나간다 — 줄 가운데 마지막에 머문 하나만 Tab 자리(useRovingTree).

const TREE_ROW = '[data-tree-row]';
let typed = { text: '', at: 0 };

function visibleRows(tree: HTMLElement): HTMLElement[] {
  return [...tree.querySelectorAll<HTMLElement>(TREE_ROW)].filter((one) => !(one as HTMLButtonElement).disabled && one.getClientRects().length > 0);
}
function itemOf(row: HTMLElement): HTMLElement | null { return row.closest<HTMLElement>('li[role="treeitem"]'); }
function ownRow(item: HTMLElement): HTMLElement | null { return item.querySelector<HTMLElement>(`:scope > div ${TREE_ROW}`); }
function ownToggle(item: HTMLElement): HTMLButtonElement | null { return item.querySelector<HTMLButtonElement>(':scope > div > [data-tree-toggle]'); }

/** 줄 단추 가운데 하나만 tabindex 0 — 들어오면 마지막에 머문 줄(처음엔 지금 화면의 줄)로, Tab 은 트리 밖으로. */
function useRovingTree(ref: React.RefObject<HTMLElement | null>) {
  useEffect(() => {
    const tree = ref.current;
    if (!tree) return;
    let current: HTMLElement | null = null;
    const usable = (row: HTMLElement) => !(row as HTMLButtonElement).disabled && row.getClientRects().length > 0;
    const sync = () => {
      const rows = [...tree.querySelectorAll<HTMLElement>(TREE_ROW)];
      if (!current || !tree.contains(current) || !usable(current)) {
        current = rows.find((row) => row.hasAttribute('aria-current') && usable(row)) ?? rows.find(usable) ?? null;
      }
      for (const row of rows) {
        const want = row === current ? '0' : '-1';
        if (row.getAttribute('tabindex') !== want) row.setAttribute('tabindex', want);
      }
    };
    const enter = (event: FocusEvent) => {
      const row = (event.target as HTMLElement | null)?.closest<HTMLElement>(TREE_ROW);
      if (row && tree.contains(row) && row !== current) { current = row; sync(); }
    };
    tree.addEventListener('focusin', enter);
    // 펼치기 · 다시 받기로 줄이 늘고 줄면 다시 맞춘다(tabindex 는 보지 않으므로 스스로 다시 부르지 않는다).
    const observer = new MutationObserver(sync);
    observer.observe(tree, { childList: true, subtree: true, attributes: true, attributeFilter: ['disabled', 'aria-current'] });
    sync();
    return () => { tree.removeEventListener('focusin', enter); observer.disconnect(); };
  }, [ref]);
}

function treeKeys(event: React.KeyboardEvent<HTMLElement>) {
  const row = event.target as HTMLElement;
  if (!row.matches(TREE_ROW) || event.altKey || event.ctrlKey || event.metaKey) return;
  const rows = visibleRows(event.currentTarget);
  const at = rows.indexOf(row);
  const item = itemOf(row);
  const state = item?.getAttribute('aria-expanded') ?? null;
  const focus = (next: HTMLElement | null | undefined) => {
    event.preventDefault();
    if (!next) return;
    next.focus();
    next.scrollIntoView({ block: 'nearest' });
  };
  switch (event.key) {
    case 'ArrowDown': focus(rows[at + 1]); return;
    case 'ArrowUp': focus(at > 0 ? rows[at - 1] : null); return;
    case 'Home': focus(rows[0]); return;
    case 'End': focus(rows.at(-1)); return;
    case 'ArrowRight':
      if (state === 'false') { event.preventDefault(); ownToggle(item!)?.click(); }
      else if (state === 'true') focus(rows[at + 1] && item!.contains(rows[at + 1]) ? rows[at + 1] : null);
      return;
    case 'ArrowLeft': {
      if (state === 'true') { event.preventDefault(); ownToggle(item!)?.click(); return; }
      const parent = item?.parentElement?.closest<HTMLElement>('li[role="treeitem"]');
      focus(parent ? ownRow(parent) : null);
      return;
    }
  }
  if (event.key.length !== 1 || !event.key.trim()) return;
  const now = Date.now();
  typed = { text: now - typed.at < 700 ? typed.text + event.key.toLowerCase() : event.key.toLowerCase(), at: now };
  // 한 글자면 다음 줄부터, 이어 치는 중이면 지금 줄부터 찾는다.
  const from = typed.text.length > 1 ? at : at + 1;
  const order = [...rows.slice(from), ...rows.slice(0, from)];
  const hit = order.find((one) => (one.dataset.treeLabel ?? one.textContent ?? '').trim().toLowerCase().startsWith(typed.text));
  if (hit) focus(hit);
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
  const t = useT();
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
    if (hit.node.href) { void selectServer(hit.serverId, router, hit.node.href, () => { pickConnection(null); selectNode({ serverId: hit.serverId, node: hit.node }); }); }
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
          placeholder={t('노드 이름으로 찾기')}
          aria-label={t('트리에서 찾기')}
          className="h-7 w-full rounded border border-accent bg-[var(--bg)] pl-6 pr-6 text-xs shadow-lg focus:outline-none"
        />
        <button type="button" onClick={() => { setText(''); closeTreeSearch(true); }} aria-label={t('찾기 닫기')} className="absolute right-1 top-1/2 grid size-5 -translate-y-1/2 place-items-center text-muted hover:text-ink"><X size={11} /></button>
      </div>
      {text.trim() ? (
        <ul id={listId} role="listbox" aria-label={t('찾은 노드')} className="mt-0.5 max-h-[60vh] list-none overflow-y-auto rounded border border-line bg-surface p-0 py-1 shadow-lg">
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
                <span className="max-w-[60%] shrink-0 truncate"><Marked text={t(hit.node.label)} needle={text} /></span>
                <span className="min-w-0 truncate text-[10.5px] text-muted">{hit.trail.join(' › ')}</span>
              </li>
            );
          }) : <li className="px-2 py-1 text-xs text-muted">{t('맞는 것 없음 — 한 번이라도 펼친 노드에서만 찾습니다')}</li>}
        </ul>
      ) : null}
    </div>
  );
}

export function ServerExplorer() {
  const t = useT();
  const servers = useServers();
  const targetVersions = servers.servers.map(one => `${one.id}:${one.targetVersion ?? ''}`).join('|');
  const router = useRouter();
  useTreeVersion();
  const pathname = usePathname();
  const search = useSearchParams().toString();
  const summaryId = pathname === '/admin/servers/view' ? new URLSearchParams(search).get('id') : null;
  useLayoutEffect(() => { here = { path: pathname, search }; pickedConnection = null; emit(); }, [pathname, search]);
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

  useEffect(() => {
    const active = servers.activeId;
    if (!active) return;
    for (const key of expanded) if (key.startsWith(active + '|')) void loadChildren(active, key.slice(active.length + 1));
  }, [targetVersions, servers.activeId]);

  const rows = useMemo(() => servers.servers, [servers.servers]);
  const treeRef = useRef<HTMLUListElement>(null);
  useRovingTree(treeRef);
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
  const copy = (one: { id: string; name: string }) => { copyServer(one); setNotice({ tone: 'ok', text: t('「{0}」 연결을 복사했습니다. 붙여넣으면 사본을 만듭니다.', one.name) }); };
  const paste = async () => {
    if (!servers.copied) return;
    if (!servers.editable) { setNotice({ tone: 'danger', text: t('연결을 더할 수 없는 설치입니다(TASTEGEO_ADMIN_SERVERS_FILE).') }); return; }
    const { error, created } = await pasteServer();
    if (error || !created) { setNotice({ tone: 'danger', text: error ?? t('붙여넣지 못했습니다.') }); return; }
    if (!rootOpen) toggleRoot();
    setNotice({ tone: 'ok', text: t('「{0}」 연결을 만들었습니다.', created.name) });
    window.setTimeout(() => document.querySelector<HTMLButtonElement>(`[data-server="${CSS.escape(created.id)}"]`)?.focus(), 80);
  };
  const clipboardKeys = (one: { id: string; name: string } | null) => (event: React.KeyboardEvent<HTMLElement>) => {
    if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
    const key = event.key.toLowerCase();
    if (key === 'c' && one) { event.preventDefault(); copy(one); }
    else if (key === 'v' && servers.copied) { event.preventDefault(); void paste(); }
  };
  const rootMenu = (): MenuEntry[] => [
    { label: t('붙여넣기'), icon: ClipboardPaste, shortcut: 'Ctrl+V', disabled: !canPaste, onSelect: () => { void paste(); } },
    { label: t('연결 더하기…'), icon: Plus, disabled: !servers.editable, onSelect: () => router.push('/admin/servers?action=add') },
    'separator',
    { label: t('연결 관리'), icon: Settings2, onSelect: () => router.push('/admin/servers') },
    { label: t('서버 비교'), icon: GitCompare, disabled: servers.servers.length < 2, onSelect: () => router.push('/admin/servers/compare') },
    { label: t('GeoServer 전환'), icon: ClipboardCheck, onSelect: () => router.push('/admin/servers/migration') },
  ];

  return (
    <div className="relative mb-2 pt-1.5">
      <TreeSearch names={new Map(rows.map((one) => [one.id, one.name]))} offline={new Set(rows.filter((one) => servers.statuses[one.id]?.state === 'offline').map((one) => one.id))} />
      {!servers.loaded ? <p className="px-2 py-1 text-xs text-muted">{t('불러오는 중…')}</p> : null}
      {servers.switchingId && !servers.keepView ? <p role="status" className="sr-only">{t('연결을 바꾸는 중…')}</p> : null}
      {servers.selectionError ? <p role="alert" className="px-2 py-1 text-xs text-danger">{t(servers.selectionError)}</p> : null}
      {servers.error ? <p role="alert" className="px-2 py-1 text-xs text-danger">{servers.error}</p> : null}
      <ul ref={treeRef} aria-label={t('연결 트리')} role="tree" onKeyDown={treeKeys} className="m-0 list-none p-0">
        {/* 뿌리 마디: {아이콘} 서버 (연결 N개) ……… {찾기} + — 고르면 연결 관리 화면, 그 화면에서는 다른 마디처럼 칠한다. */}
        <li role="treeitem" aria-expanded={rootOpen} aria-selected={managing}>
          <div className={`group flex items-center rounded ${managing && pickedConnection === null ? 'bg-[var(--bg-chosen)]' : ''}`} style={{ paddingLeft: treeInset(0) }}>
            <button type="button" data-tree-toggle tabIndex={-1} onClick={toggleRoot} aria-label={rootOpen ? t('서버 접기') : t('서버 펼치기')} className="grid h-6 w-5 shrink-0 place-items-center text-muted hover:text-ink">
              <ChevronRight size={14} aria-hidden="true" className={`transition-transform ${rootOpen ? 'rotate-90' : ''}`} />
            </button>
            <Link
              href="/admin/servers"
              data-tree-row
              data-tree-label={t('서버')}
              aria-current={managing ? 'page' : undefined}
              onContextMenu={menuTriggers(t('서버'), rootMenu).onContextMenu}
              onKeyDown={(event) => { clipboardKeys(null)(event); menuTriggers(t('서버'), rootMenu).onKeyDown(event); }}
              title={t('연결 관리')}
              className={`flex min-w-0 flex-1 items-center gap-1.5 py-0.5 pr-1 text-left no-underline ${managing ? 'font-semibold text-accent' : 'text-[var(--ink-soft)] group-hover:text-ink'}`}
            >
              <Server size={14} aria-hidden="true" className={`shrink-0 ${managing ? 'text-accent' : 'text-muted'}`} />
              <span className="truncate">{t('서버 (연결 {0}개)', rows.length)}</span>
            </Link>
            <button type="button" id={SEARCH_BUTTON} onClick={openTreeSearch} title={t('트리에서 찾기')} aria-label={t('트리에서 찾기')} className="grid size-6 shrink-0 place-items-center rounded text-muted hover:text-ink">
              <Search size={13} aria-hidden="true" />
            </button>
            <button
              type="button"
              disabled={!servers.editable}
              onClick={() => router.push('/admin/servers?action=add')}
              title={servers.editable ? t('연결 더하기') : t('연결을 더할 수 없는 설치입니다(TASTEGEO_ADMIN_SERVERS_FILE)')}
              aria-label={t('연결 더하기')}
              className="grid size-6 shrink-0 place-items-center rounded text-muted enabled:hover:text-ink disabled:cursor-not-allowed disabled:opacity-45"
            >
              <Plus size={14} aria-hidden="true" />
            </button>
          </div>
          {treeNotice ? <p role="status" className={`mx-1 my-0.5 rounded px-2 py-1 text-[11.5px] ${treeNotice.tone === 'ok' ? 'bg-[var(--bg-row)] text-[var(--ink-soft)]' : 'text-danger'}`}>{t(treeNotice.text)}</p> : null}
          {multi.size > 1 ? <p className="mx-1 my-0.5 rounded bg-[var(--bg-row)] px-2 py-1 text-[11.5px] text-[var(--ink-soft)]">{multi.size}{t('개 고름 — 오른쪽 단추로 묶음 작업 · Esc 로 풀기')}</p> : null}
          {notice ? <p role="status" className={`mx-1 my-0.5 rounded px-2 py-1 text-[11.5px] ${notice.tone === 'ok' ? 'text-[var(--ink-soft)]' : 'text-danger'}`}>{t(notice.text)}</p> : null}
          {rootOpen ? (
        <ul className="m-0 list-none p-0" role="group">
        {rows.map((one) => {
          const chosen = one.id === servers.activeId;
          const status = servers.statuses[one.id];
          const offline = status?.state === 'offline';
          const open = expanded.has(keyOf(one.id, ''));
          const connectionMenu = (): MenuEntry[] => [
                    { label: t('이 연결 사용'), icon: CircleCheck, disabled: chosen, onSelect: () => { void selectServer(one.id, router); } },
                    { label: open ? t('접기') : t('펼치기'), icon: open ? ChevronsDownUp : ChevronsUpDown, onSelect: () => toggle(one.id, '') },
                    { label: t('트리 다시 받기'), icon: RefreshCw, disabled: offline, onSelect: () => { if (!open) toggle(one.id, ''); reloadServer(one.id); } },
                    { label: t('상태 다시 묻기'), icon: ServerCog, onSelect: () => { void probeServer(one.id); } },
                    'separator',
                    { label: t('복사'), icon: CopyPlus, shortcut: 'Ctrl+C', onSelect: () => copy(one) },
                    { label: t('붙여넣기'), icon: ClipboardPaste, shortcut: 'Ctrl+V', disabled: !canPaste, onSelect: () => { void paste(); } },
                    { label: t('주소 복사'), icon: Copy, onSelect: () => copyText(one.baseUrl) },
                    'separator',
                    ...bundleEntries(one.id, { kind: 'server' }, null, offline),
                    { label: t('가져오기 기록…'), icon: History, onSelect: () => openSnapshots({ serverId: one.id }) },
                    'separator',
                    { label: t('연결 수정…'), icon: Settings2, disabled: one.builtin || !servers.editable, onSelect: () => router.push(`/admin/servers?action=edit&id=${encodeURIComponent(one.id)}`) },
                    { label: t('삭제…'), icon: Trash2, shortcut: 'Delete', danger: true, disabled: one.builtin || !servers.editable, onSelect: () => router.push(`/admin/servers?action=delete&id=${encodeURIComponent(one.id)}`) },
          ];
          return (
            <li key={one.id} role="treeitem" aria-expanded={open} aria-selected={(pickedConnection ?? summaryId) === one.id}>
              {/* 칠하기는 늘 하나 — 누른 연결 줄, 아니면 지금 화면의 노드. 쓰는 연결은 파란 굵은 이름으로도 알린다. */}
              <div className={`group flex items-center rounded ${(pickedConnection ?? summaryId) === one.id ? 'bg-[var(--bg-chosen)]' : ''} ${dropTarget === keyOf(one.id, '') ? 'ring-2 ring-inset ring-[var(--accent)]' : ''}`} style={{ paddingLeft: treeInset(1) }} title={one.kind === 'geoserver' ? t('끌어서 TASTEGEO 연결에 놓으면 GeoServer 전환 마법사를 엽니다') : undefined} {...migrationDropProps(one, router, offline)}>
                <button type="button" data-tree-toggle tabIndex={-1} onClick={() => toggle(one.id, '')} aria-label={open ? t('{0} 접기', one.name) : t('{0} 펼치기', one.name)} className="grid h-6 w-5 shrink-0 place-items-center text-muted hover:text-ink">
                  <ChevronRight size={14} aria-hidden="true" className={`transition-transform ${open ? 'rotate-90' : ''}`} />
                </button>
                <button
                  type="button"
                  data-server={one.id}
                  data-tree-row
                  data-tree-label={one.name}
                  onClick={() => { void selectServer(one.id, router, `/admin/servers/view?id=${encodeURIComponent(one.id)}`, () => { pickConnection(one.id); selectNode({ serverId: one.id, node: null }); }); }}
                  {...menuTriggers(one.name, connectionMenu)}
                  onKeyDown={(event) => {
                    if (['F2', 'Delete'].includes(event.key) && !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey) {
                      event.preventDefault();
                      if (servers.editable && !one.builtin) router.push(`/admin/servers?action=${event.key === 'Delete' ? 'delete' : 'edit'}&id=${encodeURIComponent(one.id)}`);
                      return;
                    }
                    clipboardKeys(one)(event);
                    menuTriggers(one.name, connectionMenu).onKeyDown(event);
                  }}
                  aria-current={chosen ? 'true' : undefined}
                  title={t('{0} · {1} · {2}{3}\n누르면 이 연결을 사용합니다', one.name, KIND_LABELS[one.kind], one.baseUrl, status ? `\n${t(status.message)}` : '')}
                  className={`flex min-w-0 flex-1 items-center gap-1.5 py-0.5 pr-1 text-left ${chosen ? 'text-ink' : 'text-[var(--ink-soft)] group-hover:text-ink'}`}
                >
                  <KindIcon kind={one.kind} size={14} />
                  {/* 한 줄 — 이름 뒤에 흐린 주소(넘치면 주소부터 줄어든다, 전체는 title). */}
                  <span className="flex min-w-0 flex-1 items-baseline gap-1.5">
                    <span className={`max-w-full shrink-0 truncate ${chosen ? 'font-semibold text-accent' : ''}`}>{one.name}</span>
                    <span className="min-w-0 truncate font-mono text-[10.5px] text-muted">{one.baseUrl.replace(/^https?:\/\//, '')}</span>
                  </span>
                </button>
                {/* 다시 받기 단추는 상태 점(연결됨 등)의 왼쪽 — 점은 줄 끝에 늘 같은 자리. */}
                {open ? (
                  <button type="button" onClick={() => reloadServer(one.id)} title={t('이 연결의 트리 다시 받기')} aria-label={t('{0} 트리 다시 받기', one.name)} className="hidden size-6 shrink-0 place-items-center rounded text-muted hover:text-ink group-hover:grid">
                    <RefreshCw size={11} aria-hidden="true" />
                  </button>
                ) : null}
                <span className="mr-2 ml-1 grid shrink-0 place-items-center"><StatusDot status={status} /></span>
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
