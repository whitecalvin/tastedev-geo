import { tasteGeoRequest } from '@/lib/tastegeo/client';

export const dynamic = 'force-dynamic';

export async function GET(): Promise<Response> {
  try {
    await tasteGeoRequest('/health/ready', {
      headers: { accept: 'application/json' },
    });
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
