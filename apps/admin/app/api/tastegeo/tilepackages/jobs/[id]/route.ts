import { apiErrorResponse, audited, requireApiUser } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';

export const dynamic = 'force-dynamic';

// 타일 패키지 내보내기 멈추기 — DELETE /rest/tilepackages/jobs/{id}.

export const DELETE = audited(async (request: Request, context: { params: Promise<{ id: string }> }) => {
  const denied = await requireApiUser(request); if (denied) return denied;
  const { id } = await context.params;
  if (!/^\d{1,12}$/.test(id)) return Response.json({ status: 400, code: 'INVALID_REQUEST', message: 'invalid export id', details: [] }, { status: 400 });
  try {
    await tasteGeoRequest(`/rest/tilepackages/jobs/${id}`, { method: 'DELETE' });
    return new Response(null, { status: 204 });
  } catch (error) { return apiErrorResponse(error); }
});
