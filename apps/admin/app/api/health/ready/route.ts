import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { defaultConnection, healthPaths } from '@/lib/servers/connections';

export const dynamic = 'force-dynamic';

export async function GET(): Promise<Response> {
  try {
    // 이 관리자 웹이 함께 설치된 서버(기본 서버)의 준비 상태 — 화면에서 고른 연결과는 상관없다.
    const connection = defaultConnection();
    await tasteGeoRequest(healthPaths(connection.kind).ready, {
      headers: { accept: 'application/json' },
    }, undefined, connection);
    return Response.json(
      { status: 'ready', upstream: 'ready' },
      { status: 200, headers: { 'cache-control': 'no-store' } },
    );
  } catch {
    return Response.json(
      { status: 'not_ready', upstream: 'unavailable' },
      { status: 503, headers: { 'cache-control': 'no-store' } },
    );
  }
}
