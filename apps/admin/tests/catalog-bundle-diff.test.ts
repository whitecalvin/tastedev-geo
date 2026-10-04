import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { diffBundles, entryId, normalizeSld, pickBundle } from '@/lib/catalog-bundle/diff';
import { emptyBundle, type CatalogBundle } from '@/lib/catalog-bundle/model';

const SLD = '<?xml version="1.0"?>\n<StyledLayerDescriptor>\n  <NamedLayer><Name>x</Name></NamedLayer>\n</StyledLayerDescriptor>';

function source(): CatalogBundle {
  return {
    ...emptyBundle({ name: 'gs', kind: 'geoserver' }, { kind: 'server' }, '2026-10-05T00:00:00Z'),
    workspaces: [{ name: 'topp', uri: null }, { name: 'sf', uri: null }],
    styles: [{ workspace: 'topp', name: 'roads_line', sld: SLD }, { workspace: null, name: 'line', sld: SLD }],
    dataStores: [{ workspace: 'topp', name: 'pg', kind: 'postgis', type: 'PostGIS', params: { host: 'db', schema: 'public' } }],
    featureTypes: [
      { workspace: 'topp', store: 'pg', name: 'roads', nativeName: 'roads', srs: 'EPSG:5186', title: '도로', abstract: null, keywords: ['b', 'a'] },
      { workspace: 'topp', store: 'pg', name: 'rivers', nativeName: null, srs: 'EPSG:5186', title: null, abstract: null, keywords: [] },
    ],
    layers: [
      { workspace: 'topp', name: 'roads', defaultStyle: 'topp:roads_line', styles: ['line'], queryable: true },
      { workspace: 'topp', name: 'rivers', defaultStyle: 'line', styles: [], queryable: true },
    ],
    layerGroups: [{ workspace: 'topp', name: 'base', title: null, members: [{ layer: 'topp:roads', style: null }, { layer: 'topp:rivers', style: null }] }],
  };
}

describe('catalog bundle diff', () => {
  it('tells missing, changed, same and extra apart across server kinds', () => {
    const target: CatalogBundle = {
      ...emptyBundle({ name: 'tg', kind: 'tastegeo' }, { kind: 'server' }),
      workspaces: [{ name: 'topp', uri: null }, { name: 'only_here', uri: null }],
      styles: [{ workspace: 'topp', name: 'roads_line', sld: SLD.replace(/\n\s*/g, '') }],
      // TASTEGEO 는 host 를 가리고 종류 글이 달라도 같다고 본다.
      dataStores: [{ workspace: 'topp', name: 'pg', kind: 'postgis', type: 'postgis', params: { schema: 'public' } }],
      featureTypes: [{ workspace: 'topp', store: 'pg', name: 'roads', nativeName: 'roads', srs: 'EPSG:4326', title: '도로', abstract: null, keywords: ['a', 'b'] }],
      layers: [{ workspace: 'topp', name: 'roads', defaultStyle: 'roads_line', styles: ['line'], queryable: null }],
    };
    const diff = diffBundles(source(), target);
    const state = (category: string, key: string) => diff.find((one) => one.category === category && one.key === key);
    assert.equal(state('workspace', 'topp')?.state, 'same');
    assert.equal(state('workspace', 'sf')?.state, 'missing');
    assert.equal(state('workspace', 'only_here')?.state, 'extra');
    assert.equal(state('style', 'topp:roads_line')?.state, 'same', 'whitespace and the XML declaration do not count');
    assert.equal(state('style', 'line')?.state, 'missing');
    assert.equal(state('datastore', 'topp:pg')?.state, 'same');
    assert.deepEqual(state('featuretype', 'topp:roads'), { category: 'featuretype', key: 'topp:roads', state: 'changed', fields: ['srs'] });
    assert.equal(state('layer', 'topp:roads')?.state, 'same', 'qualified or not, unknown queryable');
    assert.equal(state('layergroup', 'topp:base')?.state, 'missing');
    assert.equal(normalizeSld(SLD), '<StyledLayerDescriptor><NamedLayer><Name>x</Name></NamedLayer></StyledLayerDescriptor>');
  });

  it('picks the chosen items with only the dependencies the target lacks', () => {
    const target: CatalogBundle = {
      ...emptyBundle({ name: 'tg', kind: 'tastegeo' }, { kind: 'server' }),
      workspaces: [{ name: 'topp', uri: null }],
      dataStores: [{ workspace: 'topp', name: 'pg', kind: 'postgis', type: 'PostGIS', params: {} }],
      featureTypes: [{ workspace: 'topp', store: 'pg', name: 'roads', nativeName: 'roads', srs: 'EPSG:5186', title: null, abstract: null, keywords: [] }],
      layers: [{ workspace: 'topp', name: 'roads', defaultStyle: null, styles: [], queryable: true }],
      styles: [{ workspace: 'topp', name: 'roads_line', sld: SLD }],
    };
    const diff = diffBundles(source(), target);
    const picked = pickBundle(source(), diff, new Set([entryId({ category: 'layergroup', key: 'topp:base' })]));
    assert.deepEqual(picked.layerGroups.map((one) => one.name), ['base']);
    assert.deepEqual(picked.layers.map((one) => one.name), ['rivers'], 'roads is already there');
    assert.deepEqual(picked.featureTypes.map((one) => one.name), ['rivers']);
    assert.deepEqual(picked.dataStores, [], 'the store is already there');
    assert.deepEqual(picked.styles.map((one) => one.name), ['line'], 'the global style rivers uses');
    assert.deepEqual(picked.workspaces, [], 'topp exists on the target');
    const changed = pickBundle(source(), diff, new Set(['featuretype|topp:roads']));
    assert.deepEqual(changed.featureTypes.map((one) => one.name), ['roads']);
    assert.deepEqual(changed.layers, []);
  });
});
