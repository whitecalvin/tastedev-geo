import { NextResponse, type NextRequest } from 'next/server';
import { CONNECTION_HEADER, TAB_CONNECTION, connectionPage, requestBinding } from './lib/servers/tab-binding';

/** Keep page data and legacy links on their starting tab connection. */
export function proxy(request: NextRequest) {
  const headers = new Headers(request.headers);
  headers.delete(CONNECTION_HEADER);
  const url = request.nextUrl;
  if (url.searchParams.has(TAB_CONNECTION)) {
    headers.set(CONNECTION_HEADER, url.searchParams.getAll(TAB_CONNECTION).length === 1 ? url.searchParams.get(TAB_CONNECTION)! : '');
  } else if (connectionPage(url.pathname)) {
    const inherited = requestBinding(headers);
    if (inherited !== null) {
      const id = url.pathname === '/admin/servers/view' ? url.searchParams.get('id') ?? inherited : inherited;
      if (request.method === 'GET') {
        const target = url.clone(); target.searchParams.delete('_rsc'); target.searchParams.set(TAB_CONNECTION, id);
        return NextResponse.redirect(target);
      }
      headers.set(CONNECTION_HEADER, id);
    }
  }
  return NextResponse.next({ request: { headers } });
}
export const config = { matcher: ['/admin/:path*'] };
