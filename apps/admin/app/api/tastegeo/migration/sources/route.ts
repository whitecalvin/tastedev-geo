import { requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';

export const dynamic = 'force-dynamic';

// 마이그레이션 — 고른 TASTEGEO 서버의 TASTEGEO_MIGRATION_ROOT 아래 폴더 목록(/admin/migration/sources).
export async function GET() {
  const denied = await requireApiUser(); if (denied) return denied;
  try {
    const response = await tasteGeoRequest('/admin/migration/sources', { headers: { accept: 'application/json' } });
    return new Response(response.body, { headers: { 'content-type': 'application/json', 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}
