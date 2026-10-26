import type { FormValues } from '@/lib/tastegeo/resource-forms';

export const CATALOG_VERSION = 'x-tastegeo-catalog-version';
export const PRIVATE_VALUE = '[비밀 값 재입력 필요]';
export type CatalogEditor = {
  mode: 'create' | 'edit'; name: string; text: string; view: 'form' | 'json'; values: FormValues;
  connectionVersion?: string;
  version: string | null; baseline: string; serverId: string;
  scope: { workspace?: string; store?: string };
};

const privateKey = /password|passwd|secret|token|authorization|credential|api[_-]?key/i;
function clean(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(clean);
  if (value && typeof value === 'object') return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, privateKey.test(key) && item ? PRIVATE_VALUE : clean(item)]));
  if (typeof value === 'string' && (/[a-z][a-z\d+.-]*:\/\/[^/\s]*@/i.test(value) || /(?:password|token|secret|api[_-]?key)\s*[=:>]/i.test(value))) return PRIVATE_VALUE;
  return value;
}

export function sanitizeCatalogText(text: string): string {
  try { return JSON.stringify(clean(JSON.parse(text)), null, 2); }
  catch { return privateKey.test(text) ? PRIVATE_VALUE : String(clean(text)); }
}

/** Only the persisted copy is sanitized; typed secrets stay in component memory. */
export function sanitizeCatalogDraft(editor: CatalogEditor | null): CatalogEditor | null {
  if (!editor) return null;
  return { ...editor, text: sanitizeCatalogText(editor.text), baseline: sanitizeCatalogText(editor.baseline), values: clean(editor.values) as FormValues };
}

export function hasPrivatePlaceholder(value: unknown): boolean {
  return JSON.stringify(value).includes(PRIVATE_VALUE);
}
