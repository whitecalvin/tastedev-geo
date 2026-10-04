import { requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';

export const dynamic = 'force-dynamic';

// 레이어별 통계 대리 — 고른 연결의 /admin/stats(TASTEGEO)를 그대로 넘긴다(components/layer-stats.tsx).

export async function GET() {
  const denied = await requireApiUser(); if (denied) return denied;
  try {
    const response = await tasteGeoRequest('/admin/stats', { headers: { accept: 'application/json' } });
    return new Response(response.body, { status: response.status, headers: { 'content-type': response.headers.get('content-type') ?? 'application/json', 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}
