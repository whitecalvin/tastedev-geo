import { activeConnection } from '@/lib/servers/active';
import { tasteGeoRequest } from './client';
import type { ServerConnection } from '@/lib/servers/kinds';
import { CATALOG_VERSION } from '@/lib/catalog-draft';
import { k } from '@/lib/i18n/format';
import { isExternalStore, type ResourceId } from './resources';

/** 서버가 외부 서비스를 읽는 시간(30초)과 카탈로그를 다시 구성하는 시간. */
const EXTERNAL_STORE_TIMEOUT_MS = 90_000;

/** Old API integrations remain compatible; recovered-editor requests opt into
 * a mandatory version/owner contract and never fall back to unchecked writes. */
export async function catalogGuard(request: Request, path: string, query?: URLSearchParams): Promise<{ headers: Headers; connection?: ServerConnection } | Response> {
  const headers = new Headers();
  if (request.headers.get('x-tastegeo-catalog-draft') !== '1') return { headers };
  const version = request.headers.get(CATALOG_VERSION);
  if (!version || version.length > 160 || !request.headers.get('x-tastegeo-draft-owner')) {
    return Response.json({ status: 428, code: 'CATALOG_VERSION_REQUIRED', message: k('현재 서버 데이터를 다시 확인한 뒤 저장하세요.'), details: [] }, { status: 428 });
  }
  const connection = await activeConnection();
  if (!connection || connection.kind !== 'tastegeo') return Response.json({ status: 428, code: 'CATALOG_GUARD_UNSUPPORTED', message: k('이 연결은 복구 초안의 안전한 저장을 지원하지 않습니다.'), details: [] }, { status: 428 });
  // Pin the exact connection for both the capability read and mutation. A
  // renamed/reconfigured connection must not silently become another backend.
  const current = await tasteGeoRequest(path, {}, query, connection);
  if (!current.headers.get(CATALOG_VERSION)) return Response.json({ status: 428, code: 'CATALOG_GUARD_UNSUPPORTED', message: k('서버를 업데이트한 뒤 현재 데이터를 다시 확인하세요.'), details: [] }, { status: 428 });
  await current.body?.cancel();
  headers.set(CATALOG_VERSION, version);
  return { headers, connection };
}

/** 외부 저장소를 저장할 때는 서버가 원격 서비스를 읽는 동안 기다린다 — 먼저 끊으면 저장됐는지 알 수 없다. */
export async function writeConnection(resource: ResourceId, pinned?: ServerConnection): Promise<ServerConnection | undefined> {
  if (!isExternalStore(resource)) return pinned;
  const connection = pinned ?? await activeConnection();
  return connection ? { ...connection, timeoutMs: Math.max(connection.timeoutMs, EXTERNAL_STORE_TIMEOUT_MS) } : undefined;
}

export function catalogueHeaders(response: Response): Record<string, string> {
  const version = response.headers.get(CATALOG_VERSION);
  return { 'cache-control': 'no-store', ...(version ? { [CATALOG_VERSION]: version } : {}) };
}
