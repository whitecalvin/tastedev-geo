import { requireApiUser } from '@/lib/tastegeo/auth';
import { connectionById } from '@/lib/servers/compare-server';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { exportBundle, type RestReader } from '@/lib/catalog-bundle/export';
import type { BundleRoot } from '@/lib/catalog-bundle/model';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

const NAME = /^[^/\\?#]{1,200}$/;
const KINDS = new Set(['server', 'workspace', 'datastore', 'coveragestore', 'featuretype', 'coverage', 'layer', 'layergroup', 'style']);

/** 받은 시작 노드를 검사한다 — 이름은 경로에 들어가므로 / \ ? # 를 막는다. */
function rootOf(value: unknown): BundleRoot | null {
  const root = value as Record<string, unknown> | null;
  if (!root || typeof root.kind !== 'string' || !KINDS.has(root.kind)) return null;
  const ok = (key: string, optional = false) => (optional && (root[key] === null || root[key] === undefined)) || (typeof root[key] === 'string' && NAME.test(root[key] as string));
  switch (root.kind) {
    case 'server': return { kind: 'server' };
    case 'workspace': return ok('workspace') ? { kind: 'workspace', workspace: root.workspace as string } : null;
    case 'datastore': case 'coveragestore': return ok('workspace') && ok('store') ? { kind: root.kind, workspace: root.workspace as string, store: root.store as string } : null;
    case 'featuretype': case 'coverage': return ok('workspace') && ok('store') && ok('name') ? { kind: root.kind, workspace: root.workspace as string, store: root.store as string, name: root.name as string } : null;
    case 'layer': case 'layergroup': return ok('workspace') && ok('name') ? { kind: root.kind, workspace: root.workspace as string, name: root.name as string } : null;
    case 'style': return ok('workspace', true) && ok('name') ? { kind: 'style', workspace: (root.workspace as string | null) ?? null, name: root.name as string } : null;
  }
  return null;
}

// 설정 내보내기 — 고른 연결(GeoServer · TASTEGEO)의 고른 노드부터 REST 를 읽어(읽기만) 중립 묶음(lib/catalog-bundle)을 만든다.
// 본문 {server, root}. 읽기라 읽기 전용 계정도 쓴다.
export async function POST(request: Request) {
  const t = translatorFor(request);
  const denied = await requireApiUser(); if (denied) return denied;
  const body = await request.json().catch(() => null) as { server?: unknown; root?: unknown } | null;
  const connection = connectionById(typeof body?.server === 'string' ? body.server : null);
  if (!connection) return Response.json({ status: 404, code: 'NO_SERVER', message: t('연결을 찾지 못했습니다.'), details: [] }, { status: 404 });
  const root = rootOf(body?.root);
  if (!root) return Response.json({ status: 400, code: 'INVALID_ROOT', message: t('내보낼 노드가 올바르지 않습니다.'), details: [] }, { status: 400 });
  const reader: RestReader = {
    json: async (path) => { const text = await (await tasteGeoRequest(path, { headers: { accept: 'application/json' } }, undefined, connection)).text(); return text.trim() ? JSON.parse(text) : null; },
    text: async (path) => (await tasteGeoRequest(path, { headers: { accept: 'application/vnd.ogc.sld+xml, application/xml' } }, undefined, connection)).text(),
  };
  const bundle = await exportBundle(reader, { name: connection.name, kind: connection.kind === 'geoserver' ? 'geoserver' : 'tastegeo' }, root);
  return Response.json(bundle, { headers: { 'cache-control': 'no-store' } });
}
