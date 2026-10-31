/** Shared browser/server error codes; never contains backend paths or credentials. */
export class ResponseReadError extends Error {
  constructor(public readonly status: number, public readonly code: string) { super(code); }
}
export const DOCUMENT_MAX_BYTES = 16 * 1024 * 1024;
export const DOWNLOAD_MAX_BYTES = 512 * 1024 * 1024;
