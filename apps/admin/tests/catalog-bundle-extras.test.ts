import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import {
  dataRuleDocument, dataRulesFromRest, gridSetFromGeoServerXml, gridSetFromTasteGeo, gridSetGeoServerXml, gridSetNames,
  serviceDocument, serviceFromRest, tileLayerFromGeoServerXml, tileLayerFromTasteGeo, tileLayerTasteGeoDocument, withGeoServerExpiry,
  type BundleGridSet,
} from '@/lib/catalog-bundle/extras';

const CITY: BundleGridSet = { name: 'city-5186', epsg: 5186, originX: -30000, originY: -60000, tilesWide: 2, tilesHigh: 1, resolution: 2048, maxLevel: 3 };

describe('settings beyond the catalog', () => {
  it('maps service settings, including GeoServer\'s abstrct spelling', () => {
    const geoserver = serviceFromRest('wfs', { wfs: { enabled: true, name: 'WFS', title: 'Roads', abstrct: 'All roads', serviceLevel: 'COMPLETE', maxFeatures: 1000, featureBounding: true, foo: 1 } });
    assert.deepEqual(geoserver, { service: 'wfs', enabled: true, title: 'Roads', abstract: 'All roads', serviceLevel: 'COMPLETE', maxFeatures: 1000, featureBounding: true });
    assert.deepEqual(serviceDocument(geoserver!, 'tastegeo'), { wfs: { enabled: true, title: 'Roads', abstract: 'All roads', serviceLevel: 'COMPLETE', maxFeatures: 1000, featureBounding: true } });
    const wms = serviceFromRest('wms', { wms: { enabled: false, title: '', abstract: 'Maps' } });
    assert.deepEqual(serviceDocument(wms!, 'geoserver'), { wms: { enabled: false, abstrct: 'Maps' } });
    assert.equal(serviceFromRest('wcs', null), null);
  });

  it('round-trips a gridset between TASTEGEO JSON and GWC XML', () => {
    assert.equal(gridSetFromTasteGeo({ gridSet: { ...CITY, builtin: true } }), null, 'built-in gridsets stay');
    assert.deepEqual(gridSetFromTasteGeo({ gridSet: { ...CITY, builtin: false } }), CITY);
    const xml = gridSetGeoServerXml(CITY);
    assert.match(xml, /<resolutions><double>2048<\/double><double>1024<\/double><double>512<\/double><double>256<\/double><\/resolutions>/);
    assert.deepEqual(gridSetFromGeoServerXml(xml), CITY);
    // GWC 가 위쪽 기준으로 적은 범위도 같은 원점으로.
    const topLeft = xml.replace('<alignTopLeft>false</alignTopLeft>', '<alignTopLeft>true</alignTopLeft>');
    assert.deepEqual(gridSetFromGeoServerXml(topLeft), CITY);
  });

  it('refuses gridsets TASTEGEO cannot draw', () => {
    const base = gridSetGeoServerXml(CITY);
    assert.deepEqual(gridSetFromGeoServerXml(base.replace('<double>1024</double>', '<double>1000</double>')), { name: 'city-5186', problem: 'not-halving' });
    assert.deepEqual(gridSetFromGeoServerXml(base.replace('<tileWidth>256</tileWidth>', '<tileWidth>512</tileWidth>')), { name: 'city-5186', problem: 'tile-size' });
    assert.deepEqual(gridSetFromGeoServerXml(base.replace(/<resolutions>.*<\/resolutions>/, '<scaleDenominators><double>1</double></scaleDenominators>')), { name: 'city-5186', problem: 'scales-only' });
    assert.deepEqual(gridSetNames('<gridSets><gridSet><name>a</name></gridSet><gridSet><name>b</name></gridSet></gridSets>'), ['a', 'b']);
    assert.deepEqual(gridSetNames(['x', 1]), ['x']);
  });

  it('carries tile cache expiry both ways and quota only to TASTEGEO', () => {
    assert.equal(tileLayerFromTasteGeo('topp:roads', { GeoServerLayer: { expireCache: 0, tastegeo: { quotaBytes: 0 } } }), null, 'defaults are not carried');
    const tastegeo = tileLayerFromTasteGeo('topp:roads', { GeoServerLayer: { expireCache: 3600, tastegeo: { quotaBytes: 1024 } } });
    assert.deepEqual(tastegeo, { layer: 'topp:roads', expireSeconds: 3600, quotaBytes: 1024 });
    assert.deepEqual(tileLayerTasteGeoDocument(tastegeo!), { GeoServerLayer: { name: 'topp:roads', expireCache: 3600, tastegeo: { quotaBytes: 1024 } } });
    const xml = '<GeoServerLayer><name>topp:roads</name><enabled>true</enabled><expireCache>60</expireCache></GeoServerLayer>';
    assert.deepEqual(tileLayerFromGeoServerXml('topp:roads', xml), { layer: 'topp:roads', expireSeconds: 60, quotaBytes: null });
    assert.equal(withGeoServerExpiry(xml, 3600), '<GeoServerLayer><name>topp:roads</name><enabled>true</enabled><expireCache>3600</expireCache></GeoServerLayer>');
    assert.equal(withGeoServerExpiry('<GeoServerLayer><name>x</name></GeoServerLayer>\n', 5), '<GeoServerLayer><name>x</name><expireCache>5</expireCache></GeoServerLayer>');
  });

  it('reads and writes GeoServer data access rules', () => {
    const document = { 'topp.roads.r': 'ROLE_B, ROLE_A', 'topp.*.w': 'ADMIN', 'sf.rivers.r': '*', '*.*.r': '*', broken: 'x' };
    assert.deepEqual(dataRulesFromRest(document, { workspace: 'topp' }), [{ rule: 'topp.*.w', roles: ['ADMIN'] }, { rule: 'topp.roads.r', roles: ['ROLE_A', 'ROLE_B'] }]);
    assert.deepEqual(dataRulesFromRest(document, { layers: ['sf:rivers'] }), [{ rule: 'sf.rivers.r', roles: ['*'] }]);
    assert.equal(dataRulesFromRest(document).length, 4);
    assert.deepEqual(dataRuleDocument([{ rule: 'topp.roads.r', roles: ['ROLE_A', 'ROLE_B'] }]), { 'topp.roads.r': 'ROLE_A,ROLE_B' });
  });
});
