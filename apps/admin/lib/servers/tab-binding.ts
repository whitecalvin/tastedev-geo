/** A binding names a registered connection, never an upstream URL or credential. */
export const TAB_CONNECTION = '__connection';
export const TAB_VERSION = '__connectionVersion';
export const VERSION_HEADER = 'x-tastegeo-connection-version';
export const CONNECTION_HEADER = 'x-tastegeo-connection';

export function tabBinding(search: URLSearchParams): string | null {
  const ids = search.getAll(TAB_CONNECTION); return ids.length === 0 ? null : ids.length === 1 ? ids[0] : '';
}

export function unboundParams(search: URLSearchParams): URLSearchParams {
  const params = new URLSearchParams(search); params.delete(TAB_CONNECTION); params.delete(TAB_VERSION); return params;
}
export function boundTabHref(href: string, id: string, version?: string): string {
  const url = new URL(href, 'http://admin.invalid');
  if (url.origin !== 'http://admin.invalid' || !url.pathname.startsWith('/admin/')) return '/admin/workspace';
  const previous = url.searchParams.get(TAB_CONNECTION);
  url.searchParams.set(TAB_CONNECTION, id);
  if (version !== undefined) url.searchParams.set(TAB_VERSION, version);
  else if (previous !== id) url.searchParams.delete(TAB_VERSION);
  if (url.pathname === '/admin/servers/view') url.searchParams.set('id', id);
  return `${url.pathname}${url.search}${url.hash}`;
}
/** Preserve an explicit invalid/empty binding; it must never borrow the default. */
export function requestBinding(headers: Headers): string | null {
  if (headers.has(CONNECTION_HEADER)) return headers.get(CONNECTION_HEADER)!;
  const referer = headers.get('referer');
  if (referer) {
    try { const url = new URL(referer); if (url.pathname.startsWith('/admin/') && url.searchParams.has(TAB_CONNECTION)) {
      if (url.host !== headers.get('host')) return '';
      return tabBinding(url.searchParams);
    } } catch { /* No implicit scope. */ }
  }
  return null;
}

export function requestVersion(headers: Headers, id: string): string | null {
  if (headers.has(VERSION_HEADER)) return headers.get(VERSION_HEADER)!;
  try {
    const page = new URL(headers.get('referer') ?? '');
    if (page.host === headers.get('host') && tabBinding(page.searchParams) === id) {
      const versions = page.searchParams.getAll(TAB_VERSION); return versions.length === 1 ? versions[0] : '';
    }
  } catch { /* No page scope. */ }
  return null;
}
export function tabVersion(search: URLSearchParams): string {
  const values = search.getAll(TAB_VERSION); return values.length === 1 ? values[0] : '';
}

/** Pin legacy client calls too; explicit cleanup/request scopes always take precedence. */
export function bindTabRequest(input: RequestInfo | URL, init: RequestInit | undefined, page: URL): RequestInit | undefined {
  const id = tabBinding(page.searchParams);
  if (id === null) return init;
  const url = new URL(typeof input === 'string' ? input : input instanceof URL ? input.href : input.url, page);
  if (url.origin !== page.origin || !/^\/api\/(?:tastegeo(?:\/|$)|help\/publication(?:\/|$))/.test(url.pathname)) return init;
  const headers = new Headers(init?.headers ?? (input instanceof Request ? input.headers : undefined));
  if (!headers.has(CONNECTION_HEADER)) headers.set(CONNECTION_HEADER, id);
  if (!headers.has(VERSION_HEADER) && headers.get(CONNECTION_HEADER) === id) headers.set(VERSION_HEADER, tabVersion(page.searchParams));
  return { ...init, headers };
}

export function connectionPage(pathname: string): boolean {
  return pathname.startsWith('/admin/') && pathname !== '/admin/workspace'
    && (pathname === '/admin/servers/view' || !pathname.startsWith('/admin/servers'));
}
