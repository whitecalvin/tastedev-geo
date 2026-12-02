import { apiErrorResponse, audited, requireApiUser } from '@/lib/tastegeo/auth';
import { coverageStoreFromRest, dataStoreFromRest } from '@/lib/catalog-bundle/model';
import { readBodyBytes } from '@/lib/http/bounded-body';
import { storedZip } from '@/lib/http/stored-zip';
import { translatorFor } from '@/lib/i18n/server';
import { connectionById } from '@/lib/servers/compare-server';
import { DOWNLOAD_MAX_BYTES } from '@/lib/servers/response-errors';
import { copyDownloadHeaders } from '@/lib/servers/server-response-version';
import { tasteGeoJson, tasteGeoRequest } from '@/lib/tastegeo/client';
import { validName } from '@/lib/tastegeo/data-upload';
import { shapefileParts, transferFile } from '@/lib/tastegeo/migration-files';
import { parseResourceDirectory } from '@/lib/tastegeo/store-wizard';

export const dynamic = 'force-dynamic';

const resource = (path: string) => `/rest/resource/${path.split('/').map(encodeURIComponent).join('/')}`;

// GeoServer 전환 — 저장소의 데이터 파일을 GeoServer 의 /rest/resource 로 받아 TASTEGEO 올리기에 맞는 파일 하나로 준다(읽기만).
// 본문 {server, category, workspace, store}. 경로는 받지 않고 저장소 문서에서 정한다. 원본 데이터를 내주므로 편집자 이상(POST).
export const POST = audited(async (request: Request) => {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  const problem = (status: number, code: string, message: string) => Response.json({ status, code, message, details: [] }, { status });
  const body = await request.json().catch(() => null) as { server?: unknown; category?: unknown; workspace?: unknown; store?: unknown } | null;
  const connection = connectionById(typeof body?.server === 'string' ? body.server : null);
  if (!connection) return problem(404, 'NO_SERVER', t('연결을 찾지 못했습니다.'));
  if (connection.kind !== 'geoserver') return problem(400, 'NOT_GEOSERVER', t('GeoServer 연결만 점검합니다.'));
  const { category, workspace, store } = body ?? {};
  if ((category !== 'datastore' && category !== 'coveragestore') || typeof workspace !== 'string' || typeof store !== 'string' || !validName(workspace) || !validName(store)) {
    return problem(400, 'INVALID_STORE', t('TASTEGEO 로 파일을 옮길 저장소 이름에는 영문 · 숫자 · _ · - · . 만 쓸 수 있습니다.'));
  }
  try {
    const document = await tasteGeoJson<unknown>(`/rest/workspaces/${encodeURIComponent(workspace)}/${category}s/${encodeURIComponent(store)}.json`, undefined, undefined, connection);
    const found = category === 'datastore' ? dataStoreFromRest(workspace, document) : coverageStoreFromRest(workspace, document);
    if (!found) return problem(502, 'INVALID_STORE_DOCUMENT', t('저장소 정보를 읽지 못했습니다.'));
    const file = transferFile(found);
    if ('reason' in file) return problem(409, 'NOT_TRANSFERABLE', t(file.reason));
    if (file.kind !== 'shapefile') {
      const response = await tasteGeoRequest(resource(file.path), { signal: request.signal, headers: { accept: '*/*' } }, undefined, connection, 'download');
      const headers = new Headers({ 'content-type': 'application/octet-stream', 'cache-control': 'no-store' });
      copyDownloadHeaders(response, headers);
      return new Response(response.body, { headers });
    }
    const { directory } = shapefileParts(file.path, []);
    const listing = await tasteGeoJson<unknown>(directory ? resource(directory) : '/rest/resource', undefined, new URLSearchParams({ format: 'json' }), connection);
    const { names } = shapefileParts(file.path, parseResourceDirectory(listing));
    if (!names.some((name) => /\.shp$/i.test(name))) return problem(404, 'NO_FILE', t('저장소 폴더에서 .shp 파일을 찾지 못했습니다.'));
    // shortcut: Shapefile 의 여러 파일은 메모리에서 묶는다(합쳐서 512 MiB 까지), 더 큰 자료를 받아야 하면 흘려보내는 zip 으로 바꾼다.
    const files: Parameters<typeof storedZip>[0] = [];
    let left = DOWNLOAD_MAX_BYTES;
    for (const name of names) {
      const response = await tasteGeoRequest(resource(directory ? `${directory}/${name}` : name), { signal: request.signal, headers: { accept: '*/*' } }, undefined, connection, 'download');
      const data = await readBodyBytes(response, left, { signal: request.signal });
      left -= data.byteLength;
      files.push({ name, data });
    }
    return new Response(storedZip(files), { headers: { 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
});
