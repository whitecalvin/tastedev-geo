import { requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';

export const dynamic = 'force-dynamic';

// 지표 대리 — 고른 연결의 /metrics(Prometheus 글)를 그대로 넘긴다(components/monitor.tsx).

export async function GET() {
  const denied = await requireApiUser(); if (denied) return denied;
  try {
    const response = await tasteGeoRequest('/metrics', { headers: { accept: 'text/plain' } });
    const text = (await response.text()).slice(0, 512 * 1024);
    return new Response(text, { headers: { 'content-type': 'text/plain; charset=utf-8', 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}
