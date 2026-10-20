import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createElement, type ReactNode } from 'react';
import { renderHook, act, cleanup } from '@testing-library/react';
import { JSDOM } from 'jsdom';
import { PathnameContext, SearchParamsContext } from 'next/dist/shared/lib/hooks-client-context.shared-runtime.js';
import { useTabState } from '@/lib/tab-state';
import { EditSessionProvider } from '@/components/edit-session';

test('object and array fallbacks and setters remain stable across renders until stored', () => {
  const dom = new JSDOM('<html><body></body></html>', { url: 'http://localhost/admin/catalog/namespaces' });
  const names = ['window', 'document', 'sessionStorage', 'IS_REACT_ACT_ENVIRONMENT'] as const;
  const original = names.map((name) => Object.getOwnPropertyDescriptor(globalThis, name));
  Object.defineProperties(globalThis, {
    window: { configurable: true, value: dom.window },
    document: { configurable: true, value: dom.window.document },
    sessionStorage: { configurable: true, value: dom.window.sessionStorage },
    IS_REACT_ACT_ENVIRONMENT: { configurable: true, value: true, writable: true },
  });
  const search = new URLSearchParams();
  const wrapper = ({ children }: { children: ReactNode }) => createElement(EditSessionProvider, { owner: 'fallback-test' } as Parameters<typeof EditSessionProvider>[0], createElement(PathnameContext.Provider, { value: '/admin/catalog/namespaces' }, createElement(SearchParamsContext.Provider, { value: search }, children)));
  try {
    const hook = renderHook(() => ({ object: useTabState('test.scope', {} as { workspace?: string }), array: useTabState<string[]>('test.checked', []) }), { wrapper });
    const first = hook.result.current;
    hook.rerender();
    assert.equal(hook.result.current.object[0], first.object[0]);
    assert.equal(hook.result.current.array[0], first.array[0]);
    assert.equal(hook.result.current.object[1], first.object[1]);
    act(() => hook.result.current.object[1]((current) => current));
    assert.equal(dom.window.sessionStorage.length, 0, 'no-op functional updates do not invent stored values');
    act(() => hook.result.current.object[1]({ workspace: 'alpha' }));
    hook.rerender();
    assert.deepEqual(hook.result.current.object[0], { workspace: 'alpha' });
    assert.equal(hook.result.current.array[0], first.array[0]);
  } finally {
    cleanup(); dom.window.close();
    names.forEach((name, index) => { const descriptor = original[index]; if (descriptor) Object.defineProperty(globalThis, name, descriptor); else Reflect.deleteProperty(globalThis, name); });
  }
});
