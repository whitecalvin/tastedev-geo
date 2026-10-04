import { requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoJson } from '@/lib/tastegeo/client';
import { normalizeDataPath, parseResourceDirectory } from '@/lib/tastegeo/store-wizard';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

// 데이터 폴더 둘러보기 — 저장소 마법사가 파일 · 폴더를 고를 때 쓴다(GET /rest/resource/<경로>?format=json, 읽기만).
// 경로는 데이터 폴더 기준의 상대 경로만 받는다(.. · 절대 경로 거절). 비어 있으면 데이터 폴더 맨 위.
export async function GET(request: Request) {
  const t = translatorFor(request);
  const denied = await requireApiUser(); if (denied) return denied;
  const raw = new URL(request.url).searchParams.get('path') ?? '';
  const path = raw.trim() === '' ? '' : normalizeDataPath(raw);
  if (path === null) {
    return Response.json({ status: 400, code: 'INVALID_PATH', message: t('데이터 폴더 안의 경로가 아닙니다.'), details: [] }, { status: 400 });
  }
  try {
    const target = path ? `/rest/resource/${path.split('/').map(encodeURIComponent).join('/')}` : '/rest/resource';
    const listing = await tasteGeoJson<unknown>(target, undefined, new URLSearchParams({ format: 'json' }));
    return Response.json({ path, entries: parseResourceDirectory(listing) }, { headers: { 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}
