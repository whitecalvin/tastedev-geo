import type { NextRequest } from 'next/server';
import { readAudit } from '@/lib/auth/audit';
import { guard } from '@/lib/servers/api';

export const runtime = 'nodejs';
export const dynamic = 'force-dynamic';

// 감사 기록 — 최근 기록, 새것이 먼저(?limit= 최대 2000). 관리자만(lib/auth/roles.ts).
export async function GET(request: NextRequest) {
  const denied = await guard(request, false); if (denied) return denied;
  const limit = Math.min(Math.max(Number.parseInt(request.nextUrl.searchParams.get('limit') ?? '500', 10) || 500, 1), 2_000);
  return Response.json({ entries: readAudit(limit) }, { headers: { 'cache-control': 'no-store' } });
}
