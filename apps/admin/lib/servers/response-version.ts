import { BodyReadError, discardBody, readBodyBytes } from '../http/bounded-body';
import { DOCUMENT_MAX_BYTES, DOWNLOAD_MAX_BYTES, ResponseReadError } from './response-errors';
export { DOCUMENT_MAX_BYTES, ResponseReadError } from './response-errors';
export type MemoryResponseOptions = { maxBytes?: number; timeoutMs?: number; signal?: AbortSignal; includeErrors?: boolean };

export function responseHeaders(response: Response, limit: number): Headers {
  const headers = new Headers(response.headers);
  const encoding = headers.get('content-encoding')?.trim().toLowerCase();
  if (encoding && encoding !== 'identity') {
    if (!['gzip', 'x-gzip', 'deflate', 'x-deflate', 'br'].includes(encoding) || response.status === 206) throw new ResponseReadError(502, 'UPSTREAM_RESPONSE_ENCODING');
    headers.delete('content-encoding'); headers.delete('content-length');
  }
  const declared = headers.get('content-length');
  if (declared !== null && !/^\d+$/.test(declared.trim())) throw new ResponseReadError(502, 'UPSTREAM_RESPONSE_LENGTH');
  if (declared !== null && Number(declared) > limit) throw new ResponseReadError(502, 'UPSTREAM_RESPONSE_TOO_LARGE');
  return headers;
}

/** Browser-compatible bounded buffering and an EOF target fence. */
export async function revalidateResponse(response: Response, validate: () => Promise<Response | null>, options: MemoryResponseOptions = {}): Promise<Response> {
  if (!response.ok && !options.includeErrors) return response;
  try {
    // Interceptors can expose an empty stream even for a bodyless HTTP status.
    // Never pass that stream (or zero bytes) to Response's null-body constructor.
    if (!response.body || [204, 205, 304].includes(response.status)) {
      discardBody(response.body);
      const denied = await validate();
      return denied ?? new Response(null, { status: response.status, statusText: response.statusText, headers: response.headers });
    }
    const limit = options.maxBytes ?? DOCUMENT_MAX_BYTES;
    const headers = responseHeaders(response, limit);
    let bytes: Uint8Array<ArrayBuffer>;
    try { bytes = await readBodyBytes({ body: response.body, headers }, limit, options); }
    catch (error) {
      if (error instanceof BodyReadError) {
        if (error.status === 413) throw new ResponseReadError(502, 'UPSTREAM_RESPONSE_TOO_LARGE');
        if (error.status === 408) {
          if (options.signal?.aborted && !(options.signal.reason instanceof DOMException && options.signal.reason.name === 'TimeoutError')) throw new ResponseReadError(502, 'UPSTREAM_RESPONSE_ABORTED');
          throw new ResponseReadError(504, 'UPSTREAM_TIMEOUT');
        }
      }
      throw new ResponseReadError(502, 'UPSTREAM_RESPONSE_INVALID');
    }
    const expected = headers.get('content-length');
    if (expected !== null && Number(expected) !== bytes.byteLength) throw new ResponseReadError(502, 'UPSTREAM_RESPONSE_LENGTH');
    const denied = await validate(); if (denied) return denied;
    if (options.signal?.aborted) throw new ResponseReadError(502, 'UPSTREAM_RESPONSE_ABORTED');
    return new Response(bytes, { status: response.status, statusText: response.statusText, headers });
  } catch (error) { discardBody(response.body); throw error; }
}

export function browserResponseLimit(path: string): number {
  const pathname = new URL(path, 'http://local').pathname;
  return /^\/api\/tastegeo\/(?:print|features\/download|extract\/[^/]+|tilepackages\/[^/]+\.(?:mbtiles|pmtiles))$/.test(pathname) ? DOWNLOAD_MAX_BYTES : DOCUMENT_MAX_BYTES;
}
