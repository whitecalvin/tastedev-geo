import { NextResponse, type NextRequest } from 'next/server';
import { CONNECTION_HEADER, VERSION_HEADER, TAB_VERSION, tabVersion, TAB_CONNECTION, connectionPage, requestBinding } from './lib/servers/tab-binding';

/** Keep page data and legacy links on their starting tab connection. */
export function proxy(request: NextRequest) {
  const headers = new Headers(request.headers);
  headers.delete(CONNECTION_HEADER); headers.delete(VERSION_HEADER);
  const url = request.nextUrl;
  if (url.searchParams.has(TAB_CONNECTION)) {
    headers.set(VERSION_HEADER, tabVersion(url.searchParams));
    headers.set(CONNECTION_HEADER, url.searchParams.getAll(TAB_CONNECTION).length === 1 ? url.searchParams.get(TAB_CONNECTION)! : '');
  } else if (connectionPage(url.pathname)) {
    const inherited = requestBinding(headers);
    if (inherited !== null) {
      const id = url.pathname === '/admin/servers/view' ? url.searchParams.get('id') ?? inherited : inherited;
      if (request.method === 'GET') {
        const target = url.clone(); target.searchParams.delete('_rsc'); target.searchParams.set(TAB_CONNECTION, id);
        try { target.searchParams.set(TAB_VERSION, tabVersion(new URL(headers.get('referer') ?? '').searchParams)); } catch { target.searchParams.set(TAB_VERSION, ''); }
        return NextResponse.redirect(target);
      }
      headers.set(CONNECTION_HEADER, id);
      try { headers.set(VERSION_HEADER, tabVersion(new URL(headers.get('referer') ?? '').searchParams)); } catch { headers.set(VERSION_HEADER, ''); }
    }
  }
  return NextResponse.next({ request: { headers } });
}
export const config = { matcher: ['/admin/:path*'] };
