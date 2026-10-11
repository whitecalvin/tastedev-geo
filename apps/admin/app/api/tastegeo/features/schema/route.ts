import { apiErrorResponse, requireApiUser } from '@/lib/tastegeo/auth';
import { fetchFeatureSchema, LAYER_NAME } from '@/lib/tastegeo/feature-edit-server';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

// 피처 편집 스키마 — 레이어의 속성 칸(이름 · 형식 · 빈 값 허용)과 도형 칸을 DescribeFeatureType 에서 읽어 JSON 으로.
export async function GET(request: Request) {
  const t = translatorFor(request);
  const denied = await requireApiUser(); if (denied) return denied;
  const layer = new URL(request.url).searchParams.get('layer') ?? '';
  if (!LAYER_NAME.test(layer)) return Response.json({ status: 400, code: 'INVALID_LAYER', message: t('레이어 이름은 워크스페이스:이름 꼴이어야 합니다.'), details: [] }, { status: 400 });
  try {
    const found = await fetchFeatureSchema(layer);
    if ('schema' in found) return Response.json(found.schema, { headers: { 'cache-control': 'no-store' } });
    return Response.json({ status: found.status, code: 'NO_SCHEMA', message: found.message, details: [] }, { status: found.status });
  } catch (error) { return apiErrorResponse(error); }
}
