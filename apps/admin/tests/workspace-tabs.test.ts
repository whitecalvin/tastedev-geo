import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { describeLocation, openLocation, tabKey, type WorkspaceTab } from '@/components/workspace-tabs';

const tab = (key: string, extra: Partial<WorkspaceTab> = {}): WorkspaceTab => ({ key, href: key.split('|')[1] ?? key, serverId: 's', title: key, hint: '', section: 'page', pinned: false, dirty: false, ...extra });
const next = (key: string) => ({ key, href: key, serverId: 's', title: key, hint: '', section: 'page' });

describe('workspace tabs', () => {
  it('keys tabs by connection and address, without ?action=', () => {
    assert.deepEqual(tabKey('g', '/admin/catalog/layers', new URLSearchParams('workspace=sf&action=edit&name=a')), { key: 'g|/admin/catalog/layers?workspace=sf&name=a', href: '/admin/catalog/layers?workspace=sf&name=a' });
    assert.equal(tabKey('', '/admin/servers', new URLSearchParams()).key, '|/admin/servers');
  });

  it('replaces the preview tab, keeps pinned and dirty ones, and reuses an open tab', () => {
    let state = openLocation([], '', next('a'));
    assert.deepEqual(state.tabs.map((one) => one.key), ['a']);
    state = openLocation(state.tabs, state.active, next('b'));
    assert.deepEqual(state.tabs.map((one) => one.key), ['b'], 'preview tab a is replaced');
    state = openLocation([tab('a', { pinned: true })], 'a', next('b'));
    assert.deepEqual(state.tabs.map((one) => one.key), ['a', 'b'], 'pinned a stays');
    state = openLocation([tab('a', { dirty: true })], 'a', next('b'));
    assert.deepEqual(state.tabs.map((one) => one.key), ['a', 'b'], 'dirty a stays');
    state = openLocation([tab('a', { pinned: true }), tab('b')], 'b', next('a'));
    assert.deepEqual([state.tabs.length, state.active], [2, 'a'], 'open tab is reused');
  });

  it('opens each picked layer or style in a new pinned tab, keeping the list tab', () => {
    const layer = (name: string) => ({ ...next(`s|/admin/catalog/layers/view?workspace=tiger&name=${name}`), section: 'layer' });
    let state = openLocation([], '', next('s|/admin/catalog/layers?workspace=tiger'));
    state = openLocation(state.tabs, state.active, layer('giant_polygon'));
    state = openLocation(state.tabs, state.active, layer('poly_landmarks'));
    assert.deepEqual(state.tabs.map((one) => [one.title.split('name=')[1] ?? 'list', one.pinned]), [['list', false], ['giant_polygon', true], ['poly_landmarks', true]]);
    assert.equal(state.active, 's|/admin/catalog/layers/view?workspace=tiger&name=poly_landmarks');
    const style = { ...next('s|/admin/catalog/styles/edit?name=point'), section: 'style' };
    assert.equal(openLocation(state.tabs, state.active, style).tabs.length, 4);
  });

  it('names tabs from the address', () => {
    assert.equal(describeLocation('/admin/catalog/layers/view', new URLSearchParams('workspace=sf&name=roads')).title, 'roads');
    assert.equal(describeLocation('/admin/catalog/layers/view', new URLSearchParams('workspace=sf&name=roads')).section, 'layer');
    assert.equal(describeLocation('/admin/catalog/styles/edit', new URLSearchParams('new=1')).title, '새 스타일');
    assert.equal(describeLocation('/admin/catalog/datastores', new URLSearchParams('workspace=sf')).title, '데이터스토어 · sf');
    assert.equal(describeLocation('/admin/dashboard', new URLSearchParams()).title, '대시보드');
    assert.equal(describeLocation('/admin/catalog/new-store', new URLSearchParams('workspace=sf')).section, 'wizard');
  });
});
