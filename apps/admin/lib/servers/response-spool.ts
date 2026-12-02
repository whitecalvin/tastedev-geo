import { mkdir, mkdtemp, open, rmdir, unlink, type FileHandle } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { tmpdir } from 'node:os';
import { discardBody } from '../http/bounded-body';
import { ConnectionConflict } from './connections';

import { ResponseReadError } from './response-errors';
export { DOWNLOAD_MAX_BYTES } from './response-errors';
import { DOWNLOAD_MAX_BYTES } from './response-errors';

const POOL = Symbol.for('tastegeo.response-spool.v1');
const shared = globalThis as typeof globalThis & { [POOL]?: Set<symbol> };
const leases = shared[POOL] ??= new Set<symbol>();
export const MAX_DOWNLOADS = 4;
export type SpoolOptions = { maxBytes?: number; timeoutMs?: number; idleMs?: number; signal?: AbortSignal; consumerSignal?: AbortSignal | null; spoolRoot?: string };

export function interrupted(signal?: AbortSignal): ResponseReadError {
  return signal?.aborted && !(signal.reason instanceof DOMException && signal.reason.name === 'TimeoutError')
    ? new ResponseReadError(502, 'UPSTREAM_RESPONSE_ABORTED') : new ResponseReadError(504, 'UPSTREAM_TIMEOUT');
}

/** Unlink the open private file immediately; even a process exit leaves no data.
 * A process-wide lease lasts until output EOF/cancel/idle expiry. */
export async function spoolResponse(response: Response, validate: () => Promise<Response | null>, headers: Headers, expectedLength: number | null, options: SpoolOptions): Promise<Response> {
  if (leases.size >= MAX_DOWNLOADS) { discardBody(response.body); throw new ResponseReadError(503, 'UPSTREAM_RESPONSE_BUSY'); }
  const lease = Symbol(); leases.add(lease);
  const consumerSignal = options.consumerSignal === undefined ? options.signal : options.consumerSignal ?? undefined;
  const limit = options.maxBytes ?? DOWNLOAD_MAX_BYTES;
  const root = options.spoolRoot ?? process.env.TASTEGEO_ADMIN_RESPONSE_SPOOL_DIR?.trim()
    ?? join(/* turbopackIgnore: true */ process.env.TASTEGEO_ADMIN_CREDENTIALS_FILE ? dirname(process.env.TASTEGEO_ADMIN_CREDENTIALS_FILE) : tmpdir(), 'tastegeo-response-spool');
  let file: FileHandle | undefined, directory: string | undefined, path: string | undefined;
  let reader: ReadableStreamDefaultReader<Uint8Array> | undefined;
  let closed = false, idle: ReturnType<typeof setTimeout> | undefined;
  let output: ReadableStreamDefaultController<Uint8Array> | undefined;
  let cleanupPromise: Promise<void> | undefined;
  const cleanup = (): Promise<void> => cleanupPromise ??= (async () => {
    closed = true; clearTimeout(idle);
    consumerSignal?.removeEventListener('abort', abort);
    try { await file?.close(); }
    finally {
      leases.delete(lease);
      if (path) await unlink(path).catch(() => undefined);
      if (directory) await rmdir(directory).catch(() => undefined);
    }
  })();
  const abort = () => { output?.error(interrupted(consumerSignal)); void cleanup().catch(() => undefined); };
  const armIdle = () => {
    clearTimeout(idle);
    idle = setTimeout(() => { output?.error(new ResponseReadError(504, 'UPSTREAM_RESPONSE_IDLE')); void cleanup().catch(() => undefined); }, options.idleMs ?? 30_000);
    idle.unref?.();
  };
  let timer: ReturnType<typeof setTimeout> | undefined;
  let interrupt!: () => void;
  try {
    await mkdir(/* turbopackIgnore: true */ root, { recursive: true, mode: 0o700 });
    directory = await mkdtemp(join(/* turbopackIgnore: true */ root, 'download-')); path = join(/* turbopackIgnore: true */ directory, 'body');
    file = await open(/* turbopackIgnore: true */ path, 'wx+', 0o600);
    await unlink(/* turbopackIgnore: true */ path); path = undefined;
    await rmdir(/* turbopackIgnore: true */ directory); directory = undefined;
    if (options.signal?.aborted) throw interrupted(options.signal);
    reader = response.body!.getReader();
    let total = 0;
    const expires = performance.now() + (options.timeoutMs ?? 30_000);
    const deadline = new Promise<never>((_, reject) => {
      interrupt = () => reject(interrupted(options.signal));
      options.signal?.addEventListener('abort', interrupt, { once: true });
      timer = setTimeout(() => reject(new ResponseReadError(504, 'UPSTREAM_TIMEOUT')), options.timeoutMs ?? 30_000);
    });
    const receive = async () => {
      while (true) {
        if (options.signal?.aborted) throw interrupted(options.signal);
        if (performance.now() >= expires) throw new ResponseReadError(504, 'UPSTREAM_TIMEOUT');
        const { value, done } = await reader!.read(); if (done) break;
        if (value.byteLength > limit - total) throw new ResponseReadError(502, 'UPSTREAM_RESPONSE_TOO_LARGE');
        let offset = 0;
        while (offset < value.byteLength) {
          const { bytesWritten } = await file!.write(value, offset, value.byteLength - offset, total + offset);
          if (!bytesWritten) throw new ResponseReadError(502, 'UPSTREAM_RESPONSE_IO');
          offset += bytesWritten;
        }
        total += value.byteLength;
      }
    };
    await Promise.race([receive(), deadline]);
    clearTimeout(timer); options.signal?.removeEventListener('abort', interrupt);
    reader.releaseLock(); reader = undefined;
    if (expectedLength !== null && expectedLength !== total) throw new ResponseReadError(502, 'UPSTREAM_RESPONSE_LENGTH');
    const denied = await validate(); if (denied) { await cleanup(); return denied; }
    if (options.signal?.aborted) throw interrupted(options.signal);
    headers.set('content-length', String(total));
    let position = 0;
    const body = new ReadableStream<Uint8Array>({
      start(controller) {
        output = controller;
        consumerSignal?.addEventListener('abort', abort, { once: true });
        if (consumerSignal?.aborted) abort(); else armIdle();
      },
      async pull(controller) {
        if (closed) return; armIdle();
        try {
          const bytes = new Uint8Array(Math.min(65536, total - position));
          const { bytesRead } = await file!.read(bytes, 0, bytes.byteLength, position);
          if (position < total && !bytesRead) throw new ResponseReadError(502, 'UPSTREAM_RESPONSE_IO');
          const changed = await validate(); if (changed) throw new ResponseReadError(409, 'CONNECTION_CHANGED');
          if (closed) return;
          if (consumerSignal?.aborted) throw interrupted(consumerSignal);
          position += bytesRead;
          if (bytesRead) controller.enqueue(bytes.subarray(0, bytesRead));
          if (position === total) { await cleanup(); controller.close(); } else armIdle();
        } catch (error) { if (!closed) controller.error(error); await cleanup(); }
      },
      cancel() { return cleanup(); },
    }, { highWaterMark: 0 });
    return new Response(body, { status: response.status, statusText: response.statusText, headers });
  } catch (error) {
    if (reader) { void reader.cancel().catch(() => undefined); reader.releaseLock(); }
    else discardBody(response.body);
    void cleanup().catch(() => undefined);
    if (error instanceof ResponseReadError || error instanceof ConnectionConflict) throw error;
    if (options.signal?.aborted) throw interrupted(options.signal);
    throw new ResponseReadError(502, 'UPSTREAM_RESPONSE_IO');
  } finally { clearTimeout(timer); if (interrupt) options.signal?.removeEventListener('abort', interrupt); }
}
