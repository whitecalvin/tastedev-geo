import { audited, requireApiUser } from '@/lib/tastegeo/auth';
import { isServiceAction, SERVICE_ACTION_LABEL } from '@/lib/system/service';
import { readServiceStatus, runServiceAction } from '@/lib/system/service-runner';

export const dynamic = 'force-dynamic';

// 이 장비의 TASTEGEO 서버 서비스 — GET 상태, POST { action: start | stop | restart }(대시보드의 서버 서비스 칸).
// 고른 연결과 상관없이 관리 콘솔이 도는 장비의 서비스만 다룬다(lib/system/service.ts).

export async function GET() {
  const denied = await requireApiUser(); if (denied) return denied;
  return Response.json(await readServiceStatus(), { headers: { 'cache-control': 'no-store' } });
}

async function postHandler(request: Request) {
  const denied = await requireApiUser(request); if (denied) return denied;
  const body = await request.json().catch(() => null) as { action?: unknown } | null;
  if (!isServiceAction(body?.action)) {
    return Response.json({ status: 400, code: 'INVALID_ACTION', message: '동작은 start · stop · restart 중 하나입니다.', details: [] }, { status: 400 });
  }
  const problem = await runServiceAction(body.action);
  if (problem) {
    return Response.json({ status: 502, code: 'SERVICE_ACTION_FAILED', message: `${SERVICE_ACTION_LABEL[body.action]}하지 못했습니다. ${problem}`, details: [] }, { status: 502 });
  }
  return Response.json(await readServiceStatus(), { headers: { 'cache-control': 'no-store' } });
}

export const POST = audited(postHandler);
