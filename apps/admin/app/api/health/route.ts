export const dynamic = 'force-dynamic';
export const runtime = 'nodejs';

export function GET() {
  return Response.json(
    { status: 'healthy', service: 'tastegeo-admin' },
    { status: 200, headers: { 'cache-control': 'no-store' } },
  );
}
