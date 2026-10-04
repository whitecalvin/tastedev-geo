import { requireApiUser } from '@/lib/tastegeo/auth';
import { LAYER_NAME } from '@/lib/tastegeo/compare';
import { compareSide, connectionById } from '@/lib/servers/compare-server';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

// 서버 비교 — 한 연결의 레이어 하나(설정 · 원본 · 피처 수 · 범위). 읽기만(components/server-compare.tsx).
export async function GET(request: Request) {
  const t = translatorFor(request);
  const denied = await requireApiUser(); if (denied) return denied;
  const params = new URL(request.url).searchParams;
  const connection = connectionById(params.get('server'));
  if (!connection) return Response.json({ status: 404, code: 'NO_SERVER', message: t('연결을 찾지 못했습니다.'), details: [] }, { status: 404 });
  const layer = params.get('layer') ?? '';
  if (!LAYER_NAME.test(layer)) return Response.json({ status: 400, code: 'INVALID_LAYER', message: t('레이어 이름은 워크스페이스:이름 꼴이어야 합니다.'), details: [] }, { status: 400 });
  return Response.json(await compareSide(connection, layer), { headers: { 'cache-control': 'no-store' } });
}
