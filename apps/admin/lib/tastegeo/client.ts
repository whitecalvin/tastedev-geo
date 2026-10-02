import { getTasteGeoEnvironment } from './env';
import type { ApiErrorBody } from './types';

const MAX_ERROR_BODY = 4_096;

export class TasteGeoClientError extends Error {
  constructor(public readonly body: ApiErrorBody) {
    super(body.message);
    this.name = 'TasteGeoClientError';
  }
}

function authorizationHeader(): string | undefined {
  const env = getTasteGeoEnvironment();
  if (env.TASTEGEO_AUTH_MODE === 'bearer' && env.TASTEGEO_BEARER_TOKEN) {
    return `Bearer ${env.TASTEGEO_BEARER_TOKEN}`;
  }
  if (env.TASTEGEO_AUTH_MODE === 'basic' && env.TASTEGEO_PASSWORD) {
    const encoded = Buffer.from(`${env.TASTEGEO_USERNAME}:${env.TASTEGEO_PASSWORD}`, 'utf8').toString('base64');
    return `Basic ${encoded}`;
  }
  return undefined;
}

export function buildTasteGeoUrl(path: string, query?: URLSearchParams): URL {
  if (!path.startsWith('/') || path.startsWith('//')) throw new Error('TasteGeo path must be root-relative');
  const base = new URL(getTasteGeoEnvironment().TASTEGEO_BASE_URL);
  const url = new URL(path, `${base.origin}/`);
  if (url.origin !== base.origin) throw new Error('TasteGeo origin mismatch');
  if (query) url.search = query.toString();
  return url;
}

export async function tasteGeoRequest(
  path: string,
  init: RequestInit = {},
  query?: URLSearchParams,
): Promise<Response> {
  const env = getTasteGeoEnvironment();
  const headers = new Headers(init.headers);
  const authorization = authorizationHeader();
  if (authorization) headers.set('authorization', authorization);
  if (!headers.has('accept')) headers.set('accept', 'application/json');

  const timeoutSignal = AbortSignal.timeout(env.TASTEGEO_REQUEST_TIMEOUT_MS);
  const signal = init.signal ? AbortSignal.any([init.signal, timeoutSignal]) : timeoutSignal;
  let response: Response;
  try {
    response = await fetch(buildTasteGeoUrl(path, query), {
      ...init,
      headers,
      signal,
      cache: 'no-store',
      redirect: 'manual',
    });
  } catch (error) {
    const timeout = error instanceof DOMException && error.name === 'TimeoutError';
    throw new TasteGeoClientError({
      status: timeout ? 504 : 503,
      code: timeout ? 'UPSTREAM_TIMEOUT' : 'UPSTREAM_UNAVAILABLE',
      message: timeout ? 'TasteGeo 서버 응답 시간이 초과되었습니다.' : 'TasteGeo 서버에 연결할 수 없습니다.',
      details: [],
    });
  }

  if (!response.ok) {
    const requestId = response.headers.get('x-request-id') ?? undefined;
    const raw = (await response.text()).slice(0, MAX_ERROR_BODY).trim();
    const safeMessage = raw && !/authorization|password|token|secret/i.test(raw)
      ? raw
      : `TasteGeo 서버가 HTTP ${response.status} 응답을 반환했습니다.`;
    throw new TasteGeoClientError({
      status: response.status,
      code: response.status === 401 ? 'UNAUTHENTICATED' : response.status === 403 ? 'FORBIDDEN' : 'UPSTREAM_ERROR',
      message: safeMessage,
      details: [],
      requestId,
    });
  }
  return response;
}

export async function tasteGeoJson<T>(path: string, init?: RequestInit, query?: URLSearchParams): Promise<T> {
  const response = await tasteGeoRequest(path, init, query);
  return response.json() as Promise<T>;
}

export function normalizeClientError(error: unknown): ApiErrorBody {
  if (error instanceof TasteGeoClientError) return error.body;
  return { status: 500, code: 'INTERNAL_ERROR', message: '요청을 처리하지 못했습니다.', details: [] };
}
