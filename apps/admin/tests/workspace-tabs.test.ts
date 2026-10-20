import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { closedMany, normalizeAppTabs, describeLocation, openLocation, tabKey, type WorkspaceTab } from '@/components/workspace-tabs';
import { closeTargets } from '@/lib/shell/bench';

const tab = (key: string, extra: Partial<WorkspaceTab> = {}): WorkspaceTab => ({ key, href: key.split('|')[1] ?? key, serverId: 's', title: key, hint: '', section: 'page', pinned: false, dirty: false, ...extra });
const next = (key: string) => ({ key, href: key, serverId: 's', title: key, hint: '', section: 'page' });

describe('workspace tabs', () => {
  it('keys tabs by connection and address, without ?action=', () => {
    assert.deepEqual(tabKey('g', '/admin/catalog/layers', new URLSearchParams('workspace=sf&action=edit&name=a')), { key: 'g|/admin/catalog/layers?workspace=sf&name=a', href: '/admin/catalog/layers?workspace=sf&name=a' });
    assert.equal(tabKey('', '/admin/servers', new URLSearchParams()).key, '|/admin/servers');
    assert.equal(tabKey('other', '/admin/servers/view', new URLSearchParams('id=default')).key, 'default|/admin/servers/view?id=default');
    assert.equal(describeLocation('/admin/servers/view', new URLSearchParams('id=default')).title, '서버 연결 요약');
  });

  it('opens every screen in a new tab, reuses an open one, and drops the oldest clean tab past 24', () => {
    let state = openLocation([], '', next('a'));
    state = openLocation(state.tabs, state.active, next('b'));
    assert.deepEqual(state.tabs.map((one) => [one.key, one.pinned]), [['a', true], ['b', true]]);
    state = openLocation(state.tabs, state.active, next('a'));
    assert.deepEqual([state.tabs.length, state.active], [2, 'a'], 'open tab is reused');
    const layer = (name: string) => ({ ...next(`s|/admin/catalog/layers/view?workspace=tiger&name=${name}`), section: 'layer' });
    state = openLocation(state.tabs, state.active, layer('giant_polygon'));
    state = openLocation(state.tabs, state.active, layer('poly_landmarks'));
    assert.equal(state.tabs.length, 4);
    const unbound = openLocation([tab('|/admin/dashboard', { serverId: '' })], '|/admin/dashboard', { ...next('g|/admin/dashboard'), href: '/admin/dashboard', serverId: 'g' });
    assert.deepEqual(unbound.tabs.map((one) => one.key), ['g|/admin/dashboard'], 'the tab opened before choosing a connection is taken over');
    let many = [tab('dirty', { dirty: true, pinned: true }), ...Array.from({ length: 23 }, (_, index) => tab(`t${index}`, { pinned: true }))];
    many = openLocation(many, 't22', next('new')).tabs;
    assert.equal(many.length, 24);
    assert.deepEqual([many[0].key, many[1].key, many.at(-1)?.key], ['dirty', 't1', 'new'], 'oldest clean tab t0 is closed, the dirty one stays');
  });

  it('closes others, right, left, saved and all from the tab menu', () => {
    const list = [tab('a'), tab('b', { dirty: true }), tab('c'), tab('d')];
    assert.deepEqual(closeTargets(list, 'b', 'one'), ['b']);
    assert.deepEqual(closeTargets(list, 'b', 'others'), ['a', 'c', 'd']);
    assert.deepEqual(closeTargets(list, 'b', 'right'), ['c', 'd']);
    assert.deepEqual(closeTargets(list, 'b', 'left'), ['a']);
    assert.deepEqual(closeTargets(list, 'b', 'saved'), ['a', 'c', 'd']);
    assert.deepEqual(closeTargets(list, 'b', 'all'), ['a', 'b', 'c', 'd']);
    assert.deepEqual(closeTargets(list, 'd', 'right'), [], 'nothing to the right of the last tab');
    assert.deepEqual(closeTargets(list, 'gone', 'others'), []);

    // The active tab closing moves to the tab the menu was opened on, else the nearest kept one.
    assert.deepEqual(closedMany(list, 'd', new Set(['c', 'd']), 'b'), { tabs: [list[0], list[1]], active: 'b' });
    assert.deepEqual(closedMany(list, 'd', new Set(['b', 'c', 'd']), 'b'), { tabs: [list[0]], active: 'a' });
    assert.deepEqual(closedMany(list, 'a', new Set(['c']), 'b').active, 'a', 'active tab kept');
    assert.deepEqual(closedMany(list, 'a', new Set(['a', 'b', 'c', 'd']), 'b'), { tabs: [], active: '' });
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


describe('application connection tabs', () => {
  it('uses one global management key, while summaries and catalogs retain owners', () => {
    assert.equal(tabKey('deleted', '/admin/servers', new URLSearchParams()).key, '|/admin/servers');
    assert.equal(tabKey('other', '/admin/servers/compare', new URLSearchParams()).key, '|/admin/servers/compare');
    assert.equal(tabKey('other', '/admin/servers/view', new URLSearchParams('id=default')).key, 'default|/admin/servers/view?id=default');
    assert.equal(tabKey('a', '/admin/catalog/namespaces', new URLSearchParams()).key, 'a|/admin/catalog/namespaces');
  });
  it('migrates and merges legacy management tabs, preserving active, pinned and dirty state', () => {
    const old = [tab('deleted|/admin/servers', { serverId: 'deleted', pinned: true }), tab('a|/admin/servers', { serverId: 'a', dirty: true }), tab('a|/admin/catalog/namespaces', { serverId: 'a' })];
    const migrated = normalizeAppTabs(old, 'a|/admin/servers');
    assert.equal(migrated.active, '|/admin/servers'); assert.equal(migrated.tabs.length, 2);
    assert.equal(migrated.tabs[0].serverId, ''); assert.equal(migrated.tabs[0].pinned, true); assert.equal(migrated.tabs[0].dirty, true);
    assert.deepEqual(normalizeAppTabs(migrated.tabs, migrated.active), migrated);
    assert.equal(old[0].key, 'deleted|/admin/servers');
  });
});
