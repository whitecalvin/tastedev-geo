import { activeConnection } from '@/lib/servers/active';
import { tasteGeoRequest } from './client';
import type { ServerConnection } from '@/lib/servers/kinds';
import { CATALOG_VERSION } from '@/lib/catalog-draft';
import { k } from '@/lib/i18n/format';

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

export function catalogueHeaders(response: Response): Record<string, string> {
  const version = response.headers.get(CATALOG_VERSION);
  return { 'cache-control': 'no-store', ...(version ? { [CATALOG_VERSION]: version } : {}) };
}
