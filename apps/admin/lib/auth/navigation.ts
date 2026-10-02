const LOGIN_PATH = '/login';

export function safeReturnPath(value: unknown, fallback = '/admin/dashboard'): string {
  if (typeof value !== 'string' || !value.startsWith('/') || value.startsWith('//')) return fallback;
  try {
    const url = new URL(value, 'https://tastegeo.local');
    if (url.origin !== 'https://tastegeo.local' || url.pathname === LOGIN_PATH || url.pathname.startsWith('/api/auth/')) {
      return fallback;
    }
    return `${url.pathname}${url.search}${url.hash}`;
  } catch {
    return fallback;
  }
}

export function loginPath(returnTo: string): string {
  return `/login?returnTo=${encodeURIComponent(safeReturnPath(returnTo))}`;
}
