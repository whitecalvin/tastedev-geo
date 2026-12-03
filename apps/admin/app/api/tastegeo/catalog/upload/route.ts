import { auditRequest, requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { getAdminSession } from '@/lib/auth/session';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { uploadPath, type UploadKind } from '@/lib/tastegeo/data-upload';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

const KINDS: UploadKind[] = ['shapefile', 'geopackage', 'geoparquet', 'geotiff'];

// 데이터 올리기 — 화면이 보낸 파일을 그대로 서버 REST(PUT …/file.shp · file.gpkg · file.parquet · file.geotiff)로 흘려보낸다.
// 본문이 크므로 감사 기록에는 내용 대신 종류 · 크기만 남긴다.
export async function PUT(request: Request) {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  const params = new URL(request.url).searchParams;
  const kind = params.get('kind') as UploadKind | null;
  const path = kind && KINDS.includes(kind) ? uploadPath(params.get('workspace') ?? '', params.get('store') ?? '', kind) : null;
  if (!path || !request.body) {
    return Response.json({ status: 400, code: 'INVALID_UPLOAD', message: t('워크스페이스 · 저장소 이름과 파일이 필요합니다.'), details: [] }, { status: 400 });
  }
  const query = new URLSearchParams({ configure: params.get('configure') === 'none' ? 'none' : 'all' });
  const note = `upload ${kind} ${request.headers.get('content-length') ?? '?'} bytes`;
  let response: Response;
  try {
    const upstream = await tasteGeoRequest(path, {
      method: 'PUT',
      headers: { 'content-type': request.headers.get('content-type') ?? 'application/octet-stream', accept: 'application/json' },
      body: request.body,
      // 본문을 흘려보내는 요청(Node fetch 가 요구한다).
      duplex: 'half',
    } as RequestInit, query, undefined, 'document', {});
    response = new Response(upstream.body, { status: upstream.status, headers: { 'content-type': upstream.headers.get('content-type') ?? 'application/json' } });
  } catch (error) {
    response = apiErrorResponse(error);
  }
  auditRequest(request, await getAdminSession().catch(() => null), response.status, note);
  return response;
}
