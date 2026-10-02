export const dynamic = 'force-dynamic';

export function GET(): Response {
  return Response.json(
    { status: 'ok', component: 'tastegeo-admin' },
    { status: 200, headers: { 'cache-control': 'no-store' } },
  );
}
