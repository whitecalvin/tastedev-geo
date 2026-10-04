import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { groupPayload, parseLayerGroup, placeMember, qualifyLayer, removeMember } from '@/lib/tastegeo/layer-group';

describe('layer group members', () => {
  it('reads TASTEGEO and GeoServer layer group documents', () => {
    assert.deepEqual(parseLayerGroup({ layerGroup: { name: 'base', workspace: { name: 'sf' }, publishables: { published: [{ name: 'sf:roads' }, { name: 'sf:rivers' }] }, styles: { style: [null, { name: 'sf:blue' }] } } }), {
      name: 'base', workspace: 'sf', members: [{ name: 'sf:roads', style: null }, { name: 'sf:rivers', style: 'sf:blue' }],
    });
    // GeoServer: 하나면 객체, 기본 스타일은 "".
    assert.deepEqual(parseLayerGroup({ layerGroup: { name: 'one', publishables: { published: { '@type': 'layer', name: 'sf:roads', href: 'x' } }, styles: { style: '' } } })?.members, [{ name: 'sf:roads', style: null }]);
    assert.equal(parseLayerGroup({ nope: true }), null);
  });

  it('places, moves and removes members', () => {
    const members = [{ name: 'a', style: null }, { name: 'b', style: 's' }, { name: 'c', style: null }];
    assert.deepEqual(placeMember(members, 'd', null).map((one) => one.name), ['a', 'b', 'c', 'd']);
    assert.deepEqual(placeMember(members, 'd', 1).map((one) => one.name), ['a', 'd', 'b', 'c']);
    // 옮기기 — 아래로(앞 자리를 빼고 셈) · 위로, 스타일은 따라간다.
    assert.deepEqual(placeMember(members, 'a', 2).map((one) => one.name), ['b', 'a', 'c']);
    assert.deepEqual(placeMember(members, 'c', 0).map((one) => one.name), ['c', 'a', 'b']);
    assert.deepEqual(placeMember(members, 'b', null), [{ name: 'a', style: null }, { name: 'c', style: null }, { name: 'b', style: 's' }]);
    assert.deepEqual(removeMember(members, 'b').map((one) => one.name), ['a', 'c']);
  });

  it('writes the document each server expects', () => {
    const group = { name: 'base', workspace: 'sf', members: [] };
    const members = [{ name: 'sf:roads', style: null }, { name: 'sf:rivers', style: 'sf:blue' }];
    assert.deepEqual(groupPayload('tastegeo', group, members), { layerGroup: { name: 'base', workspace: { name: 'sf' }, publishables: { published: [{ name: 'sf:roads' }, { name: 'sf:rivers' }] }, styles: { style: [null, { name: 'sf:blue' }] } } });
    assert.deepEqual(groupPayload('geoserver', group, members), { layerGroup: { name: 'base', workspace: { name: 'sf' }, publishables: { published: [{ '@type': 'layer', name: 'sf:roads' }, { '@type': 'layer', name: 'sf:rivers' }] }, styles: { style: ['', { name: 'sf:blue' }] } } });
    assert.equal(qualifyLayer('sf', 'roads'), 'sf:roads');
    assert.equal(qualifyLayer('sf', 'topp:roads'), 'topp:roads');
  });
});
