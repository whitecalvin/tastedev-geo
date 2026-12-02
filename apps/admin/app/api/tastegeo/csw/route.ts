import { apiErrorResponse, requireApiUser } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { cswAddress, cswQuery, parseCswPage } from '@/lib/tastegeo/csw';

export const dynamic = 'force-dynamic';

// CSW 화면 — 고른 연결의 /csw 에서 레코드를 찾는다(읽기만).
//   GET ?q=검색어&start=1  → { address, matched, records }
export async function GET(request: Request) {
  const denied = await requireApiUser(request); if (denied) return denied;
  const params = new URL(request.url).searchParams;
  const start = Math.max(1, Math.trunc(Number(params.get('start')) || 1));
  try {
    const headers = { accept: 'application/xml' };
    const [capabilities, found] = await Promise.all([
      tasteGeoRequest('/csw', { headers }, new URLSearchParams({ service: 'CSW', request: 'GetCapabilities' })).then((response) => response.text()),
      tasteGeoRequest('/csw', { headers }, cswQuery((params.get('q') ?? '').slice(0, 200), start)).then((response) => response.text()),
    ]);
    const page = parseCswPage(found);
    if (!page) return Response.json({ status: 502, code: 'INVALID_RESPONSE', message: 'the server did not answer with CSW records', details: [] }, { status: 502 });
    return Response.json({ address: cswAddress(capabilities), ...page }, { headers: { 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}
