import { discardBody } from '../http/bounded-body';
import { revalidateResponse as memoryResponse, responseHeaders } from './response-version';
import { DOWNLOAD_MAX_BYTES, spoolResponse, type SpoolOptions } from './response-spool';
export { ResponseReadError } from './response-errors';
export type ResponsePolicy = 'document' | 'download';

/** Only trusted API call sites select disk-backed downloads. */
export async function revalidateResponse(response: Response, validate: () => Promise<Response | null>, options: SpoolOptions & { policy?: ResponsePolicy } = {}): Promise<Response> {
  if (options.policy !== 'download' || !response.ok || !response.body) return memoryResponse(response, validate, options);
  try {
    const limit = options.maxBytes ?? DOWNLOAD_MAX_BYTES;
    const headers = responseHeaders(response, limit);
    const expected = headers.get('content-length');
    return await spoolResponse(response, validate, headers, expected === null ? null : Number(expected), { ...options, maxBytes: limit });
  } catch (error) { discardBody(response.body); throw error; }
}

export function copyDownloadHeaders(response: Response, headers: Headers): void {
  for (const name of ['content-length', 'content-range', 'accept-ranges']) {
    const value = response.headers.get(name); if (value !== null) headers.set(name, value);
  }
}
