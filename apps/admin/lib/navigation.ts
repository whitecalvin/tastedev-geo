import type { LucideIcon } from 'lucide-react';
import { Activity, BookOpen, Boxes, CircleGauge, Database, FileCode2, FolderTree, Grid2x2, Layers3, Map, Image as ImageIcon, ServerCog, Settings, ShieldCheck, ScrollText, Logs, ChartLine, DatabaseBackup, Wrench, Globe, KeyRound, Users, History, GitCompare, ClipboardCheck, Cable, Server, Wand2 } from 'lucide-react';

// 관리 메뉴 — 레일의 묶음과 왼쪽 판의 화면 나무(tastedev-admin lib/navigation.ts 와 같은 꼴).
export type NavItem = { href: string; label: string; icon: LucideIcon };
/** scope — app: 앱 전체(서버 연결 목록), connection: 지금 고른 서버 연결에 딸린 화면. 레일이 둘을 구분선으로 나눈다. */
export type NavGroup = { key: string; label: string; icon: LucideIcon; scope: 'app' | 'connection'; items: NavItem[] };

export const navGroups: NavGroup[] = [
  // 서버 — DB 관리 도구의 접속 나무처럼 왼쪽 판에 등록된 연결을 늘어놓는다(components/servers/server-explorer.tsx).
  { key: 'servers', label: '서버', icon: Server, scope: 'app', items: [
    { href: '/admin/servers', label: '연결 관리', icon: Cable },
  ] },
  { key: 'overview', label: '운영', icon: CircleGauge, scope: 'connection', items: [
    { href: '/admin/dashboard', label: '대시보드', icon: CircleGauge },
    { href: '/admin/map-preview', label: '지도 미리보기', icon: Map },
  ] },
  { key: 'catalog', label: '카탈로그', icon: Layers3, scope: 'connection', items: [
    { href: '/admin/catalog/workspaces', label: '워크스페이스', icon: Boxes },
    { href: '/admin/catalog/namespaces', label: '네임스페이스', icon: BookOpen },
    { href: '/admin/catalog/datastores', label: '데이터스토어', icon: Database },
    { href: '/admin/catalog/new-store', label: '저장소 마법사', icon: Wand2 },
    { href: '/admin/catalog/feature-types', label: '피처 타입', icon: FolderTree },
    { href: '/admin/catalog/layers', label: '레이어', icon: Layers3 },
    { href: '/admin/catalog/styles', label: '스타일', icon: FileCode2 },
    { href: '/admin/catalog/styles/edit?new=1', label: '새 스타일(편집기)', icon: FileCode2 },
    { href: '/admin/catalog/global-styles', label: '전역 스타일', icon: FileCode2 },
    { href: '/admin/catalog/layer-groups', label: '레이어 그룹', icon: Grid2x2 },
    { href: '/admin/catalog/coverage-stores', label: '커버리지스토어', icon: Database },
    { href: '/admin/catalog/coverages', label: '커버리지', icon: ImageIcon },
  ] },
  { key: 'services', label: '서비스', icon: Globe, scope: 'connection', items: [
    { href: '/admin/services/wms', label: 'WMS', icon: Activity },
    { href: '/admin/services/wfs', label: 'WFS', icon: Activity },
    { href: '/admin/services/wmts', label: 'WMTS', icon: Activity },
    { href: '/admin/services/wcs', label: 'WCS', icon: Activity },
    { href: '/admin/tile-cache', label: '타일 캐시', icon: Activity },
  ] },
  { key: 'system', label: '시스템', icon: ServerCog, scope: 'connection', items: [
    { href: '/admin/system/status', label: '시스템 상태', icon: ServerCog },
    { href: '/admin/system/monitor', label: '모니터링', icon: ChartLine },
    { href: '/admin/system/settings', label: '전역 설정', icon: Settings },
    { href: '/admin/system/logging', label: '로깅', icon: ScrollText },
    { href: '/admin/system/logs', label: '서버 로그', icon: Logs },
    { href: '/admin/system/security', label: '보안', icon: ShieldCheck },
    { href: '/admin/system/backup', label: '백업 · 복원', icon: DatabaseBackup },
    { href: '/admin/system/operations', label: '운영 작업', icon: Wrench },
  ] },
];

/** 앱 단위 화면(연결과 상관없음) — 레일 맨 아래 단추. 주소는 그대로 /admin/system/account. */
export const appItems: NavItem[] = [
  { href: '/admin/system/account', label: '관리자 계정', icon: KeyRound },
  { href: '/admin/system/users', label: '운영자 계정', icon: Users },
  { href: '/admin/system/audit', label: '감사 기록', icon: History },
  { href: '/admin/servers/compare', label: '서버 비교', icon: GitCompare },
  { href: '/admin/servers/migration', label: '마이그레이션 점검', icon: ClipboardCheck },
];

export const navItems = [
  ...navGroups.flatMap((group) => group.items.map((item) => ({ ...item, group: group.label }))),
  ...appItems.map((item) => ({ ...item, group: '관리자' })),
];

export function isActivePath(href: string, pathname: string) {
  return pathname === href || pathname.startsWith(`${href}/`);
}

export function groupOfPath(pathname: string) {
  return navGroups.find((group) => group.items.some((item) => isActivePath(item.href, pathname)))?.key ?? navGroups[0].key;
}

export function itemOfPath(pathname: string) {
  return navItems.find((item) => isActivePath(item.href, pathname));
}
