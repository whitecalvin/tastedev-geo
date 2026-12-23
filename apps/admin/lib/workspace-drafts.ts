import { resourceDefinitions, type ResourceId } from './tastegeo/resources';
import { parseSldDraft } from './sld-draft';
import { publicationProgress } from './help/publication-progress';
import { k } from '@/lib/i18n/format';

const PREFIX = 'tastegeo-admin.edit:';
type StorageReader = Pick<Storage, 'length' | 'key' | 'getItem'>;
export type RecoveryPointer = { kind: 'feature'; layer: string; key?: string; generation?: string } | { kind: 'publication'; id: string | null; targetRevision: string | null };
export type WorkspaceDraft = { id: string; href: string; label: string; name: string; keys: string[]; snapshots: string[]; canDiscard: boolean; recovery?: RecoveryPointer };

/** Read only the current owner's known editor contracts; never adopt legacy/unbound data. */
export function workspaceDrafts(storage: StorageReader, owner: string, serverId: string): WorkspaceDraft[] {
  if (!owner || !serverId) return [];
  const groups = new Map<string, WorkspaceDraft>();
  for (let i = 0; i < storage.length; i++) {
    const key = storage.key(i);
    if (!key?.startsWith(PREFIX)) continue;
    try {
      const parts: unknown = JSON.parse(key.slice(PREFIX.length));
      if (!Array.isArray(parts) || parts.length !== 3) continue;
      const [storedOwner, tab, field] = parts;
      if (storedOwner !== owner || typeof tab !== 'string' || typeof field !== 'string' || !tab.startsWith(serverId + '|')) continue;
      const raw = storage.getItem(key);
      if (!raw || raw.length > 200_000) continue;
      const value = JSON.parse(raw);
      if (!value || typeof value !== 'object') continue;
      let href = tab.slice(serverId.length + 1), label = '', name = '', canDiscard = true;
      let recovery: RecoveryPointer | undefined;
      if (field === 'publication.wizard.v1' && href === 'publication') {
        const progress = publicationProgress(value, owner, serverId);
        if (!progress) continue;
        href = '/admin/catalog/publish'; label = k('레이어 발행 마법사'); name = progress.config.layer;
        // Removing the only pointer to an uncertain server operation would defeat recovery.
        canDiscard = !progress.createKey && !progress.recordId;
        recovery = { kind: 'publication', id: progress.recordId ?? progress.createKey, targetRevision: progress.targetRevision };
      } else {
        const sldRoute = href;
        if (field.startsWith('sld.editor.v1:') && href.startsWith('|')) href = href.slice(1);
        const url = new URL(href, 'https://workspace.invalid');
        if (url.origin !== 'https://workspace.invalid' || !href.startsWith('/admin/') || href.includes('\\') || url.hash || url.searchParams.has('action')) continue;
        if (field === 'catalog.editor.v1') {
          const resource = url.pathname.slice('/admin/catalog/'.length) as ResourceId;
          if (!url.pathname.startsWith('/admin/catalog/') || !Object.hasOwn(resourceDefinitions, resource) || value.serverId !== serverId
            || !['create', 'edit'].includes(value.mode) || typeof value.text !== 'string' || typeof value.name !== 'string' || !value.scope) continue;
          label = resourceDefinitions[resource].singular; name = value.name;
        } else if (field.startsWith('sld.editor.v1:')) {
          // SLD scope routes include the unbound leading |, by the original editor contract.
          const route = sldRoute.startsWith('|') ? sldRoute : null;
          if (!route) continue;
          href = route.slice(1);
          const sldUrl = new URL(href, 'https://workspace.invalid');
          if (sldUrl.pathname !== '/admin/catalog/styles/edit') continue;
          const draft = parseSldDraft(raw, { owner, serverId, route, create: sldUrl.searchParams.get('new') === '1' });
          if (!draft || field !== `sld.editor.v1:${draft.create ? 'new' : 'edit'}` || draft.text === draft.baseline) continue;
          label = k('SLD 스타일'); name = draft.name;
        } else if (url.pathname === '/admin/catalog/layers/view' && field.startsWith('layerDetail.')) {
          const meaningful = field === 'layerDetail.edit' && Array.isArray(value.changes) && value.changes.length > 0
            || field === 'layerDetail.editSave' && typeof value.key === 'string'
            || field.startsWith('layerDetail.attributes.') && value.fields && value.original;
          if (!meaningful) continue;
          label = k('피처 편집'); name = url.searchParams.get('name') ?? '';
          const workspace = url.searchParams.get('workspace');
          recovery = { kind: 'feature', layer: workspace && !name.includes(':') ? `${workspace}:${name}` : name,
            ...(field === 'layerDetail.editSave' ? { key: value.key, generation: value.generation } : {}) };
          canDiscard = field !== 'layerDetail.editSave';
        } else continue;
      }
      const id = `${serverId}|${href}`;
      const previous = groups.get(id);
      if (previous) { previous.keys.push(key); previous.snapshots.push(raw); previous.canDiscard &&= canDiscard; if (recovery?.kind === 'feature' && recovery.key) previous.recovery = recovery; }
      else groups.set(id, { id, href, label, name: name.slice(0, 160), keys: [key], snapshots: [raw], canDiscard, recovery });
    } catch { /* Corrupt/unrecognized drafts must not break or become executable navigation. */ }
  }
  return [...groups.values()].sort((a, b) => a.href.localeCompare(b.href));
}
