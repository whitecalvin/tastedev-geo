import assert from 'node:assert/strict';
import { afterEach, describe, it, mock } from 'node:test';
import { catalogHref, treeChildren, TreePathError } from '@/lib/servers/tree';
import type { ServerConnection } from '@/lib/servers/kinds';

const geoserver: ServerConnection = {
  id: 'g', name: 'G', kind: 'geoserver', baseUrl: 'http://gis:8080/geoserver', authMode: 'none', username: '', secret: '', timeoutMs: 1000, builtin: false,
};

function serve(routes: Record<string, unknown>) {
  const asked: string[] = [];
  mock.method(globalThis, 'fetch', async (url: URL) => {
    const path = new URL(String(url)).pathname.replace('/geoserver', '');
    asked.push(path);
    if (!(path in routes)) return new Response('missing', { status: 404 });
    return new Response(JSON.stringify(routes[path]), { status: 200 });
  });
  return asked;
}

describe('server object tree', () => {
  afterEach(() => mock.restoreAll());

  it('starts with the connection pages and folders, and lists services and system pages without asking the server', async () => {
    const asked = serve({});
    const root = await treeChildren(geoserver, '');
    assert.deepEqual(root.map((node) => node.path), ['dashboard', 'map', 'workspaces', 'namespaces', 'styles', 'layergroups', 'services', 'system']);
    assert.deepEqual(root.filter((node) => !node.expandable).map((node) => node.href), ['/admin/dashboard', '/admin/map-preview']);
    const system = await treeChildren(geoserver, 'system');
    assert.deepEqual(system.map((node) => node.href), ['/admin/system/status', '/admin/system/monitor', '/admin/system/settings', '/admin/system/logging', '/admin/system/logs', '/admin/system/security', '/admin/catalog/url-checks', '/admin/system/control-flow', '/admin/system/backup', '/admin/system/operations']);
    const services = await treeChildren(geoserver, 'services');
    assert.deepEqual(services.map((node) => [node.label, node.href]), [
      ['WMS', '/admin/services/wms'], ['WFS', '/admin/services/wfs'], ['WMTS', '/admin/services/wmts'], ['WCS', '/admin/services/wcs'], ['WPS', '/admin/services/wps'], ['CSW', '/admin/services/csw'], ['OGC API', '/admin/services/ogc'], ['타일 캐시', '/admin/tile-cache'],
    ]);
    assert.equal(asked.length, 0);
  });

  it('lists workspaces sorted and unique, then the folders under one workspace', async () => {
    serve({ '/rest/workspaces.json': { workspaces: { workspace: [{ name: 'topp' }, { name: 'sf' }, { name: 'topp' }] } } });
    const workspaces = await treeChildren(geoserver, 'workspaces');
    assert.deepEqual(workspaces.map((node) => node.label), ['sf', 'topp']);
    assert.equal(workspaces[0].href, '/admin/catalog/workspaces?name=sf');
    const folders = await treeChildren(geoserver, 'workspaces/sf');
    assert.deepEqual(folders.map((node) => node.label), ['데이터스토어', '커버리지스토어', '외부 WMS 저장소', '레이어', '스타일', '레이어 그룹']);
    assert.equal(folders[0].href, '/admin/catalog/datastores?workspace=sf');
  });

  it('opens stores into feature types and keeps names with slashes in their own segment', async () => {
    const asked = serve({
      '/rest/workspaces/sf/datastores.json': { dataStores: { dataStore: [{ name: 'a/b' }] } },
      '/rest/workspaces/sf/datastores/a%2Fb/featuretypes.json': { featureTypes: { featureType: [{ name: 'roads' }] } },
    });
    const stores = await treeChildren(geoserver, 'workspaces/sf/datastores');
    assert.equal(stores[0].path, 'workspaces/sf/datastores/a%2Fb');
    assert.equal(stores[0].expandable, true);
    const types = await treeChildren(geoserver, stores[0].path);
    assert.deepEqual(types.map((node) => [node.kind, node.href]), [['featuretype', '/admin/catalog/feature-types?workspace=sf&store=a%2Fb&name=roads']]);
    assert.ok(asked.includes('/rest/workspaces/sf/datastores/a%2Fb/featuretypes.json'));
  });

  it('opens external WMS stores into their layers, and lists external WFS stores on TASTEGEO only', async () => {
    serve({
      '/rest/workspaces/sf/wmsstores.json': { wmsStores: { wmsStore: [{ name: 'remote' }] } },
      '/rest/workspaces/sf/wmsstores/remote/wmslayers.json': { wmsLayers: { wmsLayer: [{ name: 'roads' }] } },
      '/rest/workspaces/sf/wfsstores.json': { wfsStores: { wfsStore: [{ name: 'features' }] } },
    });
    const [store] = await treeChildren(geoserver, 'workspaces/sf/wmsstores');
    assert.deepEqual([store.kind, store.expandable, store.href], ['wmsstore', true, '/admin/catalog/wms-stores?workspace=sf&name=remote']);
    assert.deepEqual((await treeChildren(geoserver, store.path)).map((node) => [node.kind, node.href]), [['layer', '/admin/catalog/wms-layers?workspace=sf&store=remote&name=roads']]);
    const native: ServerConnection = { ...geoserver, kind: 'tastegeo' };
    assert.ok((await treeChildren(native, 'workspaces/sf')).some((node) => node.label === '외부 WFS 저장소'));
    const [wfs] = await treeChildren(native, 'workspaces/sf/wfsstores');
    assert.deepEqual([wfs.kind, wfs.expandable], ['wfsstore', false]);
  });

  it('lists global styles from /rest/styles under the styles folder', async () => {
    const asked = serve({ '/rest/styles.json': { styles: { style: [{ name: 'point' }, { name: 'line' }] } } });
    const styles = await treeChildren(geoserver, 'styles');
    assert.deepEqual(styles.map((node) => [node.label, node.kind, node.href]), [
      ['line', 'style', '/admin/catalog/styles/edit?name=line'], ['point', 'style', '/admin/catalog/styles/edit?name=point'],
    ]);
    assert.ok(asked.includes('/rest/styles.json'));
  });

  it('opens a layer group into its members, marked for drag and drop', async () => {
    serve({
      '/rest/workspaces/sf/layergroups.json': { layerGroups: { layerGroup: [{ name: 'base' }] } },
      '/rest/workspaces/sf/layergroups/base.json': { layerGroup: { name: 'base', publishables: { published: [{ name: 'sf:roads' }, { name: 'topp:states' }] } } },
    });
    const groups = await treeChildren(geoserver, 'workspaces/sf/layergroups');
    assert.deepEqual([groups[0].expandable, groups[0].group], [true, { workspace: 'sf', name: 'base' }]);
    const members = await treeChildren(geoserver, groups[0].path);
    assert.deepEqual(members.map((node) => [node.label, node.layer, node.member?.index, node.href]), [
      ['roads', 'sf:roads', 0, '/admin/catalog/layers/view?workspace=sf&name=roads'],
      ['topp:states', 'topp:states', 1, '/admin/catalog/layers/view?workspace=topp&name=states'],
    ]);
  });

  it('treats layers, styles and layer groups as leaves', async () => {
    serve({ '/rest/workspaces/sf/layers.json': { layers: { layer: [{ name: 'roads' }] } } });
    const layers = await treeChildren(geoserver, 'workspaces/sf/layers');
    assert.deepEqual(layers.map((node) => [node.kind, node.expandable]), [['layer', false]]);
  });

  it('refuses unknown or malformed paths', async () => {
    for (const bad of ['nope', 'workspaces/sf/unknown', 'workspaces/sf/layers/roads', 'workspaces//x', `workspaces/${'x'.repeat(200)}`]) {
      await assert.rejects(() => treeChildren(geoserver, bad), TreePathError, bad);
    }
  });

  it('builds catalog links with only the given scope', () => {
    assert.equal(catalogHref('layers', {}), '/admin/catalog/layers');
    assert.equal(catalogHref('coverages', { workspace: 'w', store: 's', name: 'n' }), '/admin/catalog/coverages?workspace=w&store=s&name=n');
  });
});
