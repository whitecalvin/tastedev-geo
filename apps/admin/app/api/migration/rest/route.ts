import { requireApiUser } from '@/lib/tastegeo/auth';
import { connectionById } from '@/lib/servers/compare-server';
import { restMigrationReport } from '@/lib/servers/migration-rest';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

// 마이그레이션 — GeoServer 연결 하나를 REST 로 읽어(읽기만) TASTEGEO 로 옮길 때의 그대로 · 손봐야 · 안 옮겨짐을 가른다.
export async function GET(request: Request) {
  const t = translatorFor(request);
  const denied = await requireApiUser(); if (denied) return denied;
  const connection = connectionById(new URL(request.url).searchParams.get('server'));
  if (!connection) return Response.json({ status: 404, code: 'NO_SERVER', message: t('연결을 찾지 못했습니다.'), details: [] }, { status: 404 });
  if (connection.kind !== 'geoserver') return Response.json({ status: 400, code: 'NOT_GEOSERVER', message: t('GeoServer 연결만 점검합니다.'), details: [] }, { status: 400 });
  return Response.json(await restMigrationReport(connection), { headers: { 'cache-control': 'no-store' } });
}
