/** Bound bytes before decoding/parsing, including bodies with no declared length. */
export const ADMIN_BODY_MAX = 16 * 1024 * 1024;
export const AUTH_BODY_MAX = 8_192;
export const BODY_TIMEOUT_MS = 30_000;

export class BodyReadError extends Error {
  constructor(public readonly status: number, public readonly code: string) { super(code); }
}

export function discardBody(body: ReadableStream<Uint8Array> | null): void {
  // A hostile stream's cancel promise may never settle. Cancellation is best effort.
  if (body && !body.locked) void body.cancel().catch(() => undefined);
}

export async function readBodyBytes(
  source: Pick<Request, 'body' | 'headers'>,
  maxBytes: number,
  options: { signal?: AbortSignal; timeoutMs?: number; truncate?: boolean } = {},
): Promise<Uint8Array<ArrayBuffer>> {
  if (!Number.isSafeInteger(maxBytes) || maxBytes < 0) throw new RangeError('Invalid byte limit');
  const declared = source.headers.get('content-length');
  if (!options.truncate && declared !== null) {
    if (!/^\d+$/.test(declared.trim())) { discardBody(source.body); throw new BodyReadError(400, 'INVALID_CONTENT_LENGTH'); }
    if (Number(declared) > maxBytes) { discardBody(source.body); throw new BodyReadError(413, 'PAYLOAD_TOO_LARGE'); }
  }
  if (options.signal?.aborted) { discardBody(source.body); throw new BodyReadError(408, 'REQUEST_ABORTED'); }
  if (!source.body) return new Uint8Array(0);
  const reader = source.body.getReader();
  const expiresAt = performance.now() + (options.timeoutMs ?? BODY_TIMEOUT_MS);
  let buffer = new Uint8Array(0);
  let size = 0, failed = false;
  const append = (value: Uint8Array) => {
    const count = Math.min(value.byteLength, maxBytes - size);
    if (!count) return;
    if (size + count > buffer.byteLength) {
      const grown = new Uint8Array(Math.min(maxBytes, Math.max(4096, size + count, buffer.byteLength * 2)));
      grown.set(buffer.subarray(0, size)); buffer = grown;
    }
    buffer.set(value.subarray(0, count), size); size += count;
  };
  let timer: ReturnType<typeof setTimeout> | undefined;
  let interrupt!: () => void;
  const deadline = new Promise<never>((_, reject) => {
    interrupt = () => reject(new BodyReadError(408, 'REQUEST_ABORTED'));
    options.signal?.addEventListener('abort', interrupt, { once: true });
    timer = setTimeout(() => reject(new BodyReadError(408, 'REQUEST_TIMEOUT')), options.timeoutMs ?? BODY_TIMEOUT_MS);
  });
  // One timeout race for the whole read. Per-frame races would retain a callback
  // on the unresolved deadline for every tiny or empty network frame.
  const reading = async () => {
    while (true) {
      if (options.signal?.aborted) throw new BodyReadError(408, 'REQUEST_ABORTED');
      if (performance.now() >= expiresAt) throw new BodyReadError(408, 'REQUEST_TIMEOUT');
      const { done, value } = await reader.read();
      if (done) break;
      if (value.byteLength > maxBytes - size) {
        if (!options.truncate) throw new BodyReadError(413, 'PAYLOAD_TOO_LARGE');
        append(value);
        failed = true; break;
      }
      append(value);
      if (options.truncate && size === maxBytes) { failed = true; break; }
    }
    return buffer.subarray(0, size);
  };
  try {
    return await Promise.race([reading(), deadline]);
  } catch (error) {
    failed = true;
    if (error instanceof BodyReadError) throw error;
    // Fetch may reject its reader before our abort listener wins Promise.race.
    if (options.signal?.aborted) throw new BodyReadError(408, 'REQUEST_ABORTED');
    throw new BodyReadError(400, 'INVALID_BODY');
  } finally {
    clearTimeout(timer);
    options.signal?.removeEventListener('abort', interrupt);
    if (failed) void reader.cancel().catch(() => undefined);
    reader.releaseLock();
  }
}

export async function readBodyText(source: Pick<Request, 'body' | 'headers'>, maxBytes: number, options: Parameters<typeof readBodyBytes>[2] = {}): Promise<string> {
  return new TextDecoder().decode(await readBodyBytes(source, maxBytes, options));
}
