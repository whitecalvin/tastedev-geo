'use client';

import { useCallback, useState, type Dispatch, type SetStateAction } from 'react';
import { useTabState } from '@/lib/tab-state';
import { sanitizeCatalogDraft, type CatalogEditor } from '@/lib/catalog-draft';

export function useCatalogDraft(owner: string) {
  const [stored, persist] = useTabState<CatalogEditor | null>('catalog.editor.v1', null, owner);
  const [live, setLive] = useState<CatalogEditor | null | undefined>(undefined);
  const [hidden, setHidden] = useState(false);
  const editor = live === undefined ? stored : live;
  const update = useCallback<Dispatch<SetStateAction<CatalogEditor | null>>>((next) => {
    const resolved = typeof next === 'function' ? next(editor) : next;
    setLive(resolved);
    setHidden(false);
    persist(sanitizeCatalogDraft(resolved));
  }, [editor, persist]);
  return { editor, setEditor: update, restored: live === undefined && stored !== null, visible: !hidden, suspend: () => setHidden(true) };
}
