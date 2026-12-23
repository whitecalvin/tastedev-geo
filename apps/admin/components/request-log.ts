'use client';

import { useSyncExternalStore } from 'react';
import { browserResponseLimit, revalidateResponse, ResponseReadError } from '@/lib/servers/response-version';
import { CONNECTION_HEADER, VERSION_HEADER, bindTabRequest } from '@/lib/servers/tab-binding';
import { tr } from '@/lib/i18n/client';

// 요청 기록 — 이 관리 화면이 서버(관리 API)에 보낸 요청을 아래 서랍(components/bottom-drawer.tsx)에 보인다.
// window.fetch 를 한 번 감싸 /api/tastegeo · /api/servers · /api/auth/password 요청만 적는다(최근 300개, 이 탭의 메모리에만).
// 보낸 문서와 주소에서 비밀번호 · 토큰 · 인증 키(authkey)는 가린다. 응답 본문은 실패한 것만 앞부분을 남긴다.

export type RequestEntry = {
  id: number;
  at: number;
  method: string;
  /** 경로 + 물음(호스트 없이). */
  url: string;
  status: number | null;
  ms: number | null;
  /** 실패(4xx · 5xx · 네트워크) — 서랍의 「오류」. 화면이 스스로 취소한 요청은 넣지 않는다. */
  failed: boolean;
  requestBody: string | null;
  responseText: string | null;
  error: string | null;
};

const LIMIT = 300;
const WATCHED = /^\/api\/(?:tastegeo|servers|auth\/password)(?:\/|\?|$)/;
const SECRET_KEYS = /("(?:secret|password|passwd|currentPassword|newPassword|confirmPassword|token|authkey)"\s*:\s*)"(?:[^"\\]|\\.)*"/gi;

let entries: RequestEntry[] = [];
let nextId = 1;
const listeners = new Set<() => void>();
function emit() { entries = entries.slice(-LIMIT); for (const listen of listeners) listen(); }
function subscribe(listen: () => void) { listeners.add(listen); return () => listeners.delete(listen); }
const EMPTY: RequestEntry[] = [];
export function useRequestLog(): RequestEntry[] { return useSyncExternalStore(subscribe, () => entries, () => EMPTY); }
/** 지금까지의 기록. 시험용으로 내보낸다. */
export function requestLog(): readonly RequestEntry[] { return entries; }
export function clearRequestLog() { entries = []; emit(); }

/** 비밀 값을 가린다(JSON 의 secret · password · token 같은 키). 시험용으로 내보낸다. */
export function redactBody(text: string): string {
  return text.replace(SECRET_KEYS, '$1"••••"');
}

/** 주소의 물음에서 비밀 값(이름에 pass · secret · token · key 가 든 것, authkey 포함)을 가린다. 시험용으로 내보낸다. */
export function redactUrl(url: URL): string {
  const query = [...url.searchParams].map(([key, value]) => `${encodeURIComponent(key)}=${/pass|secret|token|key/i.test(key) ? '••••' : encodeURIComponent(value)}`).join('&');
  return `${url.pathname}${query ? `?${query}` : ''}`;
}

function pathOf(input: RequestInfo | URL): string | null {
  const raw = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url;
  try {
    const url = new URL(raw, window.location.origin);
    if (url.origin !== window.location.origin) return null;
    return redactUrl(url);
  } catch { return null; }
}

/** 화면 이동 · 다시 그리기로 스스로 취소한 요청인가(시간 초과는 실패로 센다). */
function cancelled(signal: AbortSignal | null | undefined): boolean {
  return Boolean(signal?.aborted) && !(signal?.reason instanceof DOMException && signal.reason.name === 'TimeoutError');
}

let installed = false;

/** 한 번만 감싼다(AdminShell 이 부른다). */
export function installRequestLog() {
  if (installed || typeof window === 'undefined') return;
  installed = true;
  const original = window.fetch.bind(window);
  window.fetch = async (input: RequestInfo | URL, init?: RequestInit) => {
    init = bindTabRequest(input, init, new URL(window.location.href || window.location.origin));
    const path = pathOf(input);
    if (!path || (!WATCHED.test(path) && !path.startsWith('/api/help/publication'))) return original(input, init);
    const method = (init?.method ?? (input instanceof Request ? input.method : 'GET')).toUpperCase();
    const body = typeof init?.body === 'string' ? redactBody(init.body).slice(0, 4000) : init?.body ? tr('(글이 아닌 본문)') : null;
    const entry: RequestEntry = { id: nextId++, at: Date.now(), method, url: path, status: null, ms: null, failed: false, requestBody: body, responseText: null, error: null };
    entries = [...entries, entry];
    emit();
    const started = performance.now();
    const signal = init?.signal ?? (input instanceof Request ? input.signal : undefined);
    const update = (patch: Partial<RequestEntry>) => { entries = entries.map((one) => (one.id === entry.id ? { ...one, ...patch } : one)); emit(); };
    try {
      let response = await original(input, init);
      // Bound error bodies too before creating a diagnostic clone.
      if (!response.ok) {
        try { response = await revalidateResponse(response, async () => null, { maxBytes: 65536, includeErrors: true, signal: init?.signal ?? undefined }); }
        catch (error) {
          if (!(error instanceof ResponseReadError)) throw error;
          response = Response.json({ status: error.status, code: error.code, message: tr('요청을 처리하지 못했습니다.') }, { status: error.status });
        }
      }
      const scope = new Headers(init?.headers ?? (input instanceof Request ? input.headers : undefined));
      const id = scope.get(CONNECTION_HEADER), version = scope.get(VERSION_HEADER);
      if (response.ok) {
        // Revalidate after delivery too: a browser/network may hold an old 200 response.
        try { response = await revalidateResponse(response, async () => {
          if (!id || version === null) return null;
          const metadata = await original('/api/servers', { cache: 'no-store', signal: init?.signal });
          const checkedMetadata = await revalidateResponse(metadata, async () => null, { includeErrors: true, maxBytes: metadata.ok ? undefined : 65536, signal: init?.signal ?? undefined });
          if (!checkedMetadata.ok) return checkedMetadata;
          const server = (await checkedMetadata.json()).servers.find((one: { id: string }) => one.id === id);
          if (!server || server.targetVersion !== version) return Response.json({ status: 409, code: 'CONNECTION_VERSION_CHANGED', message: tr('연결 설정이 변경되었습니다. 이전 응답을 사용하지 않았습니다.') }, { status: 409 });
          return null;
        }, { maxBytes: browserResponseLimit(path), signal: init?.signal ?? undefined }); }
        catch (error) {
          if (!(error instanceof ResponseReadError)) throw error;
          response = Response.json({ status: error.status, code: error.code, message: tr('요청을 처리하지 못했습니다.') }, { status: error.status });
        }
      }
      if (response.status === 409 || response.status === 428) {
        const body = await response.clone().json().catch(() => null);
        if (body?.code === 'CONNECTION_VERSION_CHANGED' || body?.code === 'CONNECTION_VERSION_REQUIRED') window.dispatchEvent(new Event('tastegeo:connection-changed'));
      }
      const ms = Math.round(performance.now() - started);
      if (cancelled(signal)) { update({ ms, error: tr('취소') }); return response; }
      update({ status: response.status, ms, failed: !response.ok });
      if (!response.ok) {
        void response.clone().text().then((text) => update({ responseText: redactBody(text).slice(0, 4000) })).catch(() => undefined);
      }
      return response;
    } catch (error) {
      if (cancelled(signal)) update({ ms: Math.round(performance.now() - started), error: tr('취소') });
      else update({ ms: Math.round(performance.now() - started), failed: true, error: error instanceof Error ? error.message : tr('요청 실패') });
      throw error;
    }
  };
}
