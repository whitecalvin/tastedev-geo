import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { linkOf, ogcUrl, parseCollections, parseStyles, tileTemplate } from '../lib/tastegeo/ogc-api.ts';

describe('OGC API screen', () => {
  it('reads links, collections and styles from the API documents', () => {
    assert.equal(linkOf({ links: [{ href: 'a', rel: 'data' }, { href: 'b', rel: 'self' }] }, 'self'), 'b');
    assert.equal(linkOf(null, 'self'), null);
    assert.deepEqual(parseCollections({ collections: [{ id: 'topp:states', title: 'States', extent: { spatial: { bbox: [[1, 2, 3, 4]] } } }, { id: 'sf:roads' }, { title: 'no id' }] }), [
      { id: 'topp:states', title: 'States', bbox: [1, 2, 3, 4] },
      { id: 'sf:roads', title: 'sf:roads', bbox: null },
    ]);
    assert.deepEqual(parseStyles({ styles: [{ id: 'a' }, { id: 2 }, { id: 'b' }] }), ['a', 'b']);
    assert.equal(tileTemplate('http://h/ogc/tiles/v1', 'topp:states'), 'http://h/ogc/tiles/v1/collections/topp:states/tiles/WebMercatorQuad/{tileMatrix}/{tileRow}/{tileCol}?f=mvt');
    assert.equal(ogcUrl('/features/v1/collections', { limit: '5' }), '/api/tastegeo/ogc?path=%2Ffeatures%2Fv1%2Fcollections&limit=5');
  });
});
