import type { LucideIcon } from 'lucide-react';
import { Activity, BellRing, BookOpen, Boxes, Cable, ChartLine, CircleGauge, ClipboardCheck, Database, DatabaseBackup, Download, FileCode2, FolderTree, Gauge, GitCompare, Globe, Grid2x2, History, Image as ImageIcon, KeyRound, Layers3, Logs, Map, ScrollText, Server, ServerCog, Settings, ShieldCheck, Upload, Users, Wand2, Wrench } from 'lucide-react';
import { k } from '@/lib/i18n/format';

// 관리 메뉴 — 레일의 묶음과 왼쪽 판의 화면 나무(tastedev-admin lib/navigation.ts 와 같은 꼴).
export type NavItem = { href: string; label: string; icon: LucideIcon };
/** scope — app: 앱 전체(서버 연결 목록), connection: 지금 고른 서버 연결에 딸린 화면. 레일이 둘을 구분선으로 나눈다. */
export type NavGroup = { key: string; label: string; icon: LucideIcon; scope: 'app' | 'connection'; items: NavItem[] };

export const navGroups: NavGroup[] = [
  // 서버 — DB 관리 도구의 접속 나무처럼 왼쪽 판에 등록된 연결을 늘어놓는다(components/servers/server-explorer.tsx).
  { key: 'servers', label: k('서버'), icon: Server, scope: 'app', items: [
    { href: '/admin/servers', label: k('연결 관리'), icon: Cable },
  ] },
  { key: 'overview', label: k('운영'), icon: CircleGauge, scope: 'connection', items: [
    { href: '/admin/dashboard', label: k('대시보드'), icon: CircleGauge },
    { href: '/admin/map-preview', label: k('지도 미리보기'), icon: Map },
  ] },
  { key: 'catalog', label: k('카탈로그'), icon: Layers3, scope: 'connection', items: [
    { href: '/admin/catalog/workspaces', label: k('워크스페이스'), icon: Boxes },
    { href: '/admin/catalog/namespaces', label: k('네임스페이스'), icon: BookOpen },
    { href: '/admin/catalog/datastores', label: k('데이터스토어'), icon: Database },
    { href: '/admin/catalog/new-store', label: k('저장소 마법사'), icon: Wand2 },
    { href: '/admin/catalog/upload', label: k('데이터 올리기'), icon: Upload },
    { href: '/admin/catalog/extract', label: k('데이터 추출'), icon: Download },
    { href: '/admin/catalog/feature-types', label: k('피처 타입'), icon: FolderTree },
    { href: '/admin/catalog/layers', label: k('레이어'), icon: Layers3 },
    { href: '/admin/catalog/styles', label: k('스타일'), icon: FileCode2 },
    { href: '/admin/catalog/styles/edit?new=1', label: k('새 스타일(편집기)'), icon: FileCode2 },
    { href: '/admin/catalog/global-styles', label: k('전역 스타일'), icon: FileCode2 },
    { href: '/admin/catalog/layer-groups', label: k('레이어 그룹'), icon: Grid2x2 },
    { href: '/admin/catalog/global-layer-groups', label: k('전역 레이어 그룹'), icon: Grid2x2 },
    { href: '/admin/catalog/coverage-stores', label: k('커버리지스토어'), icon: Database },
    { href: '/admin/catalog/coverages', label: k('커버리지'), icon: ImageIcon },
    { href: '/admin/catalog/wms-stores', label: k('외부 WMS 저장소'), icon: Globe },
    { href: '/admin/catalog/wms-layers', label: k('외부 WMS 레이어'), icon: Layers3 },
    { href: '/admin/catalog/wfs-stores', label: k('외부 WFS 저장소'), icon: Globe },
  ] },
  { key: 'services', label: k('서비스'), icon: Globe, scope: 'connection', items: [
    { href: '/admin/services/wms', label: 'WMS', icon: Activity },
    { href: '/admin/services/wfs', label: 'WFS', icon: Activity },
    { href: '/admin/services/wmts', label: 'WMTS', icon: Activity },
    { href: '/admin/services/wcs', label: 'WCS', icon: Activity },
    { href: '/admin/services/wps', label: 'WPS', icon: Activity },
    { href: '/admin/services/csw', label: 'CSW', icon: Activity },
    { href: '/admin/services/ogc', label: 'OGC API', icon: Activity },
    { href: '/admin/tile-cache', label: k('타일 캐시'), icon: Activity },
  ] },
  { key: 'system', label: k('시스템'), icon: ServerCog, scope: 'connection', items: [
    { href: '/admin/system/status', label: k('시스템 상태'), icon: ServerCog },
    { href: '/admin/system/monitor', label: k('모니터링'), icon: ChartLine },
    { href: '/admin/system/settings', label: k('전역 설정'), icon: Settings },
    { href: '/admin/system/logging', label: k('로깅'), icon: ScrollText },
    { href: '/admin/system/logs', label: k('서버 로그'), icon: Logs },
    { href: '/admin/system/security', label: k('보안'), icon: ShieldCheck },
    { href: '/admin/catalog/url-checks', label: k('외부 주소 허용 규칙'), icon: ShieldCheck },
    { href: '/admin/system/control-flow', label: k('요청 제한'), icon: Gauge },
    { href: '/admin/system/backup', label: k('백업 · 복원'), icon: DatabaseBackup },
    { href: '/admin/system/operations', label: k('운영 작업'), icon: Wrench },
  ] },
  { key: 'help', label: k('도움말'), icon: BookOpen, scope: 'app', items: [
    { href: '/admin/help', label: k('도움말'), icon: BookOpen },
    { href: '/admin/help/rest-api', label: k('REST API 문서'), icon: FileCode2 },
  ] },
];

/** 앱 단위 화면(연결과 상관없음) — 레일 맨 아래 단추. 주소는 그대로 /admin/system/account. */
export const appItems: NavItem[] = [
  { href: '/admin/system/account', label: k('관리자 계정'), icon: KeyRound },
  { href: '/admin/system/users', label: k('운영자 계정'), icon: Users },
  { href: '/admin/system/audit', label: k('감사 기록'), icon: History },
  { href: '/admin/system/alerts', label: k('알림'), icon: BellRing },
  { href: '/admin/servers/compare', label: k('서버 비교'), icon: GitCompare },
  { href: '/admin/servers/migration', label: k('GeoServer 전환'), icon: ClipboardCheck },
];

export const navItems = [
  ...navGroups.flatMap((group) => group.items.map((item) => ({ ...item, group: group.label }))),
  ...appItems.map((item) => ({ ...item, group: k('관리자') })),
];

export function isActivePath(href: string, pathname: string) {
  return pathname === href || pathname.startsWith(`${href}/`);
}

export function groupOfPath(pathname: string) {
  return navGroups.find((group) => group.items.some((item) => isActivePath(item.href, pathname)))?.key ?? navGroups[0].key;
}

export function itemOfPath(pathname: string) {
  return [...navItems].sort((a, b) => b.href.length - a.href.length).find((item) => isActivePath(item.href, pathname));
}
