import { revalidateResponse } from '@/lib/servers/response-version';
import { assertConnectionVersion, assertTargetUnchanged } from '@/lib/servers/request-version';
import { connectionLease } from '@/lib/servers/lease';
import { ConnectionConflict } from '@/lib/servers/connections';
import { activeConnection } from '@/lib/servers/active';
import { buildServerUrl, defaultConnection, type ServerConnection } from '@/lib/servers/connections';
import type { ApiErrorBody } from './types';
import { k, kf } from '@/lib/i18n/format';
import { headers as requestHeaders } from 'next/headers';

// 서버 요청 — 지금 고른 연결(lib/servers/active.ts, 브라우저마다)로 간다. 연결을 넘기면 그 연결로(연결 시험 · 상태 점검).
// 인증 머리글은 이 앱 서버에서만 붙이고 브라우저로는 보내지 않는다.

const MAX_ERROR_BODY = 4_096;

export class TasteGeoClientError extends Error {
  constructor(public readonly body: ApiErrorBody) {
    super(body.message);
    this.name = 'TasteGeoClientError';
  }
}

function authorizationHeader(connection: ServerConnection): string | undefined {
  if (connection.authMode === 'bearer' && !connection.secret) {
    throw new ConnectionConflict(503, 'CONNECTION_SECRET_UNAVAILABLE', k('연결 인증 정보를 확인할 수 없습니다. 요청을 중단했습니다. 운영자가 세션 비밀 설정과 연결 파일을 확인하세요.'));
  }
  if (connection.authMode === 'bearer' && connection.secret) return `Bearer ${connection.secret}`;
  if (connection.authMode === 'basic') {
    return `Basic ${Buffer.from(`${connection.username}:${connection.secret}`, 'utf8').toString('base64')}`;
  }
  return undefined;
}

/** 기본 서버 아래의 주소(시험 · 옛 호출용). 요청은 tasteGeoRequest 가 고른 연결로 만든다. */
export function buildTasteGeoUrl(path: string, query?: URLSearchParams): URL {
  return buildServerUrl(defaultConnection(), path, query);
}

async function dispatchTasteGeoRequest(
  path: string,
  init: RequestInit = {},
  query?: URLSearchParams,
  connection?: ServerConnection,
): Promise<Response> {
  const target = connection ?? await activeConnection();
  if (!target) {
    throw new TasteGeoClientError({ status: 409, code: 'NO_CONNECTION', message: k('사용할 연결을 먼저 고르세요(왼쪽 트리 또는 연결 관리).'), details: [] });
  }
  // A cookie may change in another tab before this request reaches the proxy.
  // Never silently execute a map/catalog request against a different connection.
  let incoming: Headers | null = null;
  let expectedConnection: string | null = null;
  try { incoming = new Headers(await requestHeaders()); expectedConnection = incoming.get('x-tastegeo-connection'); } catch { /* Explicit non-request probes have no incoming headers. */ }
  if (expectedConnection !== null && expectedConnection !== target.id) {
    throw new TasteGeoClientError({ status: 409, code: 'CONNECTION_CHANGED', message: k('사용할 연결을 먼저 고르세요(왼쪽 트리 또는 연결 관리).'), details: [] });
  }
  if (incoming) assertConnectionVersion(target, incoming, !['GET', 'HEAD', 'OPTIONS'].includes((init.method ?? 'GET').toUpperCase()));
  const headers = new Headers(init.headers);
  const authorization = authorizationHeader(target);
  if (authorization) headers.set('authorization', authorization);
  if (!headers.has('accept')) headers.set('accept', 'application/json');

  const timeoutSignal = AbortSignal.timeout(target.timeoutMs);
  const signal = init.signal ? AbortSignal.any([init.signal, timeoutSignal]) : timeoutSignal;
  let response: Response;
  try {
    response = await fetch(buildServerUrl(target, path, query), {
      ...init,
      headers,
      signal,
      cache: 'no-store',
      redirect: 'manual',
    });
    if (incoming) response = await revalidateResponse(response, async () => { assertTargetUnchanged(target); return null; });
  } catch (error) {
    if (error instanceof ConnectionConflict) throw error;
    const timeout = error instanceof DOMException && error.name === 'TimeoutError';
    throw new TasteGeoClientError({
      status: timeout ? 504 : 503,
      code: timeout ? 'UPSTREAM_TIMEOUT' : 'UPSTREAM_UNAVAILABLE',
      message: timeout ? kf('{0} 서버 응답 시간이 초과되었습니다.', target.name) : kf('{0} 서버에 연결할 수 없습니다.', target.name),
      details: [],
    });
  }

  if (incoming) { try { assertTargetUnchanged(target); } catch (error) { await response.body?.cancel(); throw error; } }
  if (!response.ok) {
    const requestId = response.headers.get('x-request-id') ?? undefined;
    const raw = (await response.text()).slice(0, MAX_ERROR_BODY).trim();
    const safeMessage = raw && !/authorization|password|token|secret/i.test(raw)
      ? raw
      : kf('TasteGeo 서버가 HTTP {0} 응답을 반환했습니다.', response.status);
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

export async function tasteGeoRequest(path: string, init: RequestInit = {}, query?: URLSearchParams, connection?: ServerConnection): Promise<Response> {
  let incoming = false; try { await requestHeaders(); incoming = true; } catch { /* Internal/unit calls have no request context. */ }
  const target = connection ?? await activeConnection();
  try {
    if (incoming && target && !['GET', 'HEAD', 'OPTIONS'].includes((init.method ?? 'GET').toUpperCase())) {
      return await connectionLease(target.id, () => dispatchTasteGeoRequest(path, init, query, target));
    }
    return await dispatchTasteGeoRequest(path, init, query, target ?? undefined);
  } catch (error) {
    if (error instanceof ConnectionConflict) throw new TasteGeoClientError({ status: error.status, code: error.code, message: error.message, details: [] });
    throw error;
  }
}

export async function tasteGeoJson<T>(path: string, init?: RequestInit, query?: URLSearchParams, connection?: ServerConnection): Promise<T> {
  const response = await tasteGeoRequest(path, init, query, connection);
  return response.json() as Promise<T>;
}

export function normalizeClientError(error: unknown): ApiErrorBody {
  if (error instanceof TasteGeoClientError) return error.body;
  if (error instanceof ConnectionConflict) return { status: error.status, code: error.code, message: error.message, details: [] };
  return { status: 500, code: 'INTERNAL_ERROR', message: k('요청을 처리하지 못했습니다.'), details: [] };
}
