import { attachmentHeader } from '@/lib/tastegeo/names';
import { copyDownloadHeaders } from '@/lib/servers/server-response-version';
import { apiErrorResponse, audited, requireApiUser } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { validPackageFile } from '@/lib/tastegeo/tile-packages';

export const dynamic = 'force-dynamic';

// 타일 패키지 파일 하나 — GET 내려받기(그대로 흘려 보낸다) · DELETE 지우기.

type Context = { params: Promise<{ file: string }> };

const invalid = () => Response.json({ status: 400, code: 'INVALID_REQUEST', message: 'invalid package file', details: [] }, { status: 400 });

export async function GET(request: Request, context: Context) {
  const denied = await requireApiUser(request); if (denied) return denied;
  const { file } = await context.params;
  if (!validPackageFile(file)) return invalid();
  try {
    const response = await tasteGeoRequest(`/rest/tilepackages/${file}`, { signal: request.signal, headers: { accept: '*/*' } }, undefined, undefined, 'download');
    const headers = new Headers({ 'content-type': 'application/octet-stream', 'content-disposition': attachmentHeader(file), 'cache-control': 'no-store' });
    const length = response.headers.get('content-length');
    if (length) headers.set('content-length', length);
    copyDownloadHeaders(response, headers);
    return new Response(response.body, { status: response.status, headers });
  } catch (error) { return apiErrorResponse(error); }
}

export const DELETE = audited(async (request: Request, context: Context) => {
  const denied = await requireApiUser(request); if (denied) return denied;
  const { file } = await context.params;
  if (!validPackageFile(file)) return invalid();
  try {
    await tasteGeoRequest(`/rest/tilepackages/${file}`, { method: 'DELETE' });
    return new Response(null, { status: 204 });
  } catch (error) { return apiErrorResponse(error); }
});
