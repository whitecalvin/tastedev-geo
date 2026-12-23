import { editStorageKey } from './edit-storage';
import { sanitizeCatalogText } from './catalog-draft';
import { k } from '@/lib/i18n/format';

export type SldDraftScope = { owner: string; serverId: string; route: string; create: boolean };
export type SldDraft = SldDraftScope & { connectionVersion?: string; workspace: string | null; name: string; text: string; baseline: string; version: string | null };
export function sldDraftKey(scope: SldDraftScope): string {
  return editStorageKey(scope.owner, `${scope.serverId}|${scope.route}`, `sld.editor.v1:${scope.create ? 'new' : 'edit'}`);
}
export function parseSldDraft(raw: string | null, scope: SldDraftScope): SldDraft | null {
  if (!raw) return null;
  try {
    const value = JSON.parse(raw) as SldDraft;
    if (!value || (['owner', 'serverId', 'route', 'create'] as const).some(key => value[key] !== scope[key])) return null;
    if (typeof value.name !== 'string' || typeof value.text !== 'string' || typeof value.baseline !== 'string'
      || (value.workspace !== null && typeof value.workspace !== 'string') || (value.version !== null && typeof value.version !== 'string')) return null;
    return value;
  } catch { return null; }
}
export function encodeSldDraft(draft: SldDraft): string {
  // Reject oversized input before scanning XML/URLs or duplicating the string.
  if (draft.text.length + draft.baseline.length > 200_000) throw new Error(k('초안 보관 한도를 초과했습니다. 내용을 별도 파일로 보관하세요.'));
  const text = JSON.stringify({ ...draft, text: sanitizeCatalogText(draft.text), baseline: sanitizeCatalogText(draft.baseline) });
  if (text.length > 200_000) throw new Error(k('초안 보관 한도를 초과했습니다. 내용을 별도 파일로 보관하세요.'));
  return text;
}
