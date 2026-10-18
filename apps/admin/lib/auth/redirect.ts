import { NextResponse } from 'next/server';

/** Let the browser retain its public origin behind a reverse proxy. */
export function localAuthRedirect(path: string): NextResponse {
  const base = 'https://tastegeo.invalid';
  const url = new URL(path, base);
  if (!path.startsWith('/') || url.origin !== base) {
    throw new Error('Authentication redirect must be a local path.');
  }
  // NextResponse.redirect requires an absolute URL. A relative Location avoids
  // exposing Next's internal hostname/port and does not trust forwarded headers.
  return new NextResponse(null, {
    status: 303,
    headers: { location: `${url.pathname}${url.search}${url.hash}`, 'cache-control': 'no-store' },
  });
}
