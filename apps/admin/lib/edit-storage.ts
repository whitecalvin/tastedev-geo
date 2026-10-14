/** A separate namespace avoids adoption of legacy unowned drafts and tab-pruning loss. */
export function editStorageKey(owner: string, tab: string, name: string): string {
  return `tastegeo-admin.edit:${JSON.stringify([owner, tab, name])}`;
}

/** Explicit discard must not leave raw fields that reappear on the next selection. */
export function isEditFieldKey(key: string, owner: string, tab: string, ids?: readonly string[]): boolean {
  if (!key.startsWith('tastegeo-admin.edit:')) return false;
  try {
    const [storedOwner, storedTab, name] = JSON.parse(key.slice('tastegeo-admin.edit:'.length)) as unknown[];
    return storedOwner === owner && storedTab === tab && typeof name === 'string' && name.startsWith('layerDetail.attributes.')
      && (!ids || ids.some(id => name === `layerDetail.attributes.${id}`));
  } catch { return false; }
}
