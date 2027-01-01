import { revalidateResponse, ResponseReadError, type ResponsePolicy } from '@/lib/servers/server-response-version';
import { assertConnectionVersion, assertTargetUnchanged } from '@/lib/servers/request-version';
import { CONNECTION_HEADER, VERSION_HEADER } from '@/lib/servers/tab-binding';
import { connectionLease } from '@/lib/servers/lease';
import { ConnectionConflict } from '@/lib/servers/connections';
import { activeConnection } from '@/lib/servers/active';
import { buildServerUrl, defaultConnection, type ServerConnection } from '@/lib/servers/connections';
import type { ApiErrorBody } from './types';
import { k, kf } from '@/lib/i18n/format';
import { headers as requestHeaders } from 'next/headers';
import { BodyReadError, readBodyText } from '@/lib/http/bounded-body';

// 서버 요청 — 지금 고른 연결(lib/servers/active.ts, 브라우저마다)로 간다. 연결을 넘기면 그 연결로(연결 시험 · 상태 점검).
// 인증 머리글은 이 앱 서버에서만 붙이고 브라우저로는 보내지 않는다.

const MAX_ERROR_BODY = 4_096;
/** 외부 저장소를 거절한 까닭 — 서버의 영문 안내를 화면 글로 바꾼다. */
const SERVER_REASONS: Record<string, string> = {
  'capabilities URL is not allowed by any enabled URL check': k('외부 주소 허용 규칙에 맞지 않는 주소입니다. 시스템의 「외부 주소 허용 규칙」에 먼저 등록하세요.'),
  'external service capabilities cannot be published': k('외부 서비스를 게시하지 못했습니다. HTTPS 기능 문서 주소인지, 워크스페이스에 같은 이름의 레이어가 있는지 확인하세요.'),
  'invalid credential reference': k('인증 환경 변수 이름이 올바르지 않습니다.'),
  'external service or its credential is unavailable': k('외부 서비스가 응답하지 않거나, 지정한 인증 환경 변수가 서버에 없습니다.'),
};
/** 데이터 파일을 주고받는 요청의 제한 시간 — 서버의 올리기 제한 시간(1시간)과 같다. */
const TRANSFER_TIMEOUT_MS = 60 * 60 * 1_000;
/** 데이터 파일 전송 — version 은 두 연결을 쓰는 요청이 이 연결에 대해 확인한 버전(요청 머리글에는 연결 하나만 담을 수 있다). */
export type Transfer = { version?: string };

export class TasteGeoClientError extends Error {
  constructor(public readonly body: ApiErrorBody) {
    super(body.message);
    this.name = 'TasteGeoClientError';
  }
}

function upstreamFailure(target: ServerConnection, timeout: boolean): TasteGeoClientError {
  return new TasteGeoClientError({
    status: timeout ? 504 : 503,
    code: timeout ? 'UPSTREAM_TIMEOUT' : 'UPSTREAM_UNAVAILABLE',
    message: timeout ? kf('{0} 서버 응답 시간이 초과되었습니다.', target.name) : kf('{0} 서버에 연결할 수 없습니다.', target.name),
    details: [],
  });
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
  responsePolicy: ResponsePolicy = 'document',
  transfer?: Transfer,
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
  if (incoming) assertConnectionVersion(target, transfer?.version === undefined ? incoming : new Headers({ [CONNECTION_HEADER]: target.id, [VERSION_HEADER]: transfer.version }), !['GET', 'HEAD', 'OPTIONS'].includes((init.method ?? 'GET').toUpperCase()));
  const headers = new Headers(init.headers);
  const authorization = authorizationHeader(target);
  if (authorization) headers.set('authorization', authorization);
  if (!headers.has('accept')) headers.set('accept', 'application/json');
  if (responsePolicy !== 'document') headers.set('accept-encoding', 'identity');

  const limit = transfer ? TRANSFER_TIMEOUT_MS : target.timeoutMs;
  const timeoutSignal = AbortSignal.timeout(limit);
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
    response = await revalidateResponse(response, async () => { if (incoming) assertTargetUnchanged(target); return null; }, { policy: responsePolicy, signal, consumerSignal: init.signal ?? null, timeoutMs: limit });
  } catch (error) {
    if (error instanceof ConnectionConflict) throw error;
    if (error instanceof ResponseReadError) throw new TasteGeoClientError({ status: error.status, code: error.code, message: k('요청을 처리하지 못했습니다.'), details: [] });
    const timeout = error instanceof DOMException && error.name === 'TimeoutError';
    throw upstreamFailure(target, timeout);
  }

  if (incoming) { try { assertTargetUnchanged(target); } catch (error) { void response.body?.cancel().catch(() => undefined); throw error; } }
  if (!response.ok) {
    const requestId = response.headers.get('x-request-id') ?? undefined;
    let raw: string;
    try { raw = (await readBodyText(response, MAX_ERROR_BODY, { truncate: true, signal })).trim(); }
    catch (error) {
      if (error instanceof BodyReadError) throw upstreamFailure(target, error.status === 408);
      throw error;
    }
    const safeMessage = raw && !/authorization|password|token|secret/i.test(raw)
      ? SERVER_REASONS[raw] ?? raw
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

export async function tasteGeoRequest(path: string, init: RequestInit = {}, query?: URLSearchParams, connection?: ServerConnection, responsePolicy: ResponsePolicy = 'document', transfer?: Transfer): Promise<Response> {
  let incoming = false; try { await requestHeaders(); incoming = true; } catch { /* Internal/unit calls have no request context. */ }
  const target = connection ?? await activeConnection();
  try {
    // 오래 걸리는 전송은 연결을 잠그지 않는다 — 잠그면 끝날 때까지 다른 변경이 모두 거절된다. 연결이 바뀌었는지는 응답 뒤에 확인한다.
    if (incoming && target && !transfer && !['GET', 'HEAD', 'OPTIONS'].includes((init.method ?? 'GET').toUpperCase())) {
      return await connectionLease(target.id, () => dispatchTasteGeoRequest(path, init, query, target, responsePolicy));
    }
    return await dispatchTasteGeoRequest(path, init, query, target ?? undefined, responsePolicy, transfer);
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
  if (error instanceof BodyReadError) return { status: error.status, code: error.code, message: error.status === 413 ? k('요청이 너무 큽니다.') : k('요청이 올바르지 않습니다.'), details: [] };
  if (error instanceof TasteGeoClientError) return error.body;
  if (error instanceof ConnectionConflict) return { status: error.status, code: error.code, message: error.message, details: [] };
  return { status: 500, code: 'INTERNAL_ERROR', message: k('요청을 처리하지 못했습니다.'), details: [] };
}
