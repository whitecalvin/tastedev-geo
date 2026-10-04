import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { expireHours, formatBytes, layerSettingsBody, layerSettingsProblem, parameterCombinations, gwcPathProblem, massTruncateBody, parseDiskQuota, parseCachedLayers, parseLayerConfig, parseSeedTasks, seedProblem, seedRequestBody } from '@/lib/tastegeo/tile-cache';

describe('tile cache', () => {
  it('opens only the GeoWebCache paths the screen needs', () => {
    assert.equal(gwcPathProblem(['layers.json'], 'GET'), null);
    assert.equal(gwcPathProblem(['layers', 'topp:states.json'], 'GET'), null);
    assert.equal(gwcPathProblem(['seed', 'topp:states.json'], 'POST'), null);
    assert.equal(gwcPathProblem(['masstruncate'], 'POST'), null);
    assert.ok(gwcPathProblem(['layers', 'topp:states.json'], 'POST'));
    assert.ok(gwcPathProblem(['global'], 'GET'));
    assert.ok(gwcPathProblem(['layers', '..', 'x'], 'GET'));
    assert.ok(gwcPathProblem(['layers', 'a/b'], 'GET'));
    assert.ok(gwcPathProblem([], 'GET'));
    assert.equal(gwcPathProblem(['seed'], 'POST'), null);
    assert.ok(gwcPathProblem(['diskquota.json'], 'POST'));
    assert.equal(gwcPathProblem(['layers', 'topp:states.json'], 'PUT'), null);
    assert.ok(gwcPathProblem(['seed', 'topp:states.json'], 'PUT'));
    assert.ok(gwcPathProblem(['layers.json'], 'PUT'));
  });

  it('reads and builds the layer expiry and quota (TASTEGEO)', () => {
    const config = parseLayerConfig({ GeoServerLayer: { name: 'demo:roads', expireCache: 7200, tastegeo: { cachedBytes: 10, quotaBytes: 5242880 } } });
    assert.equal(config?.quotaBytes, 5242880);
    assert.equal(config?.expireCache, 7200);
    assert.equal(expireHours(7200), 2);
    assert.equal(expireHours(90), 0.025);
    assert.deepEqual(layerSettingsBody('demo:roads', 1.5, 5), { GeoServerLayer: { name: 'demo:roads', expireCache: 5400, tastegeo: { quotaBytes: 5242880 } } });
    assert.equal(layerSettingsProblem(0, 0), null);
    assert.ok(layerSettingsProblem(-1, 0));
    assert.ok(layerSettingsProblem(87601, 0));
    assert.ok(layerSettingsProblem(1, Number.NaN));
  });

  it('reads cached layers, layer settings and seed tasks in either shape', () => {
    assert.deepEqual(parseCachedLayers(['b', 'a', 'a']), ['a', 'b']);
    assert.deepEqual(parseCachedLayers({ layers: { layer: [{ name: 'topp:states' }] } }), ['topp:states']);
    assert.deepEqual(parseCachedLayers({ layers: { layer: { name: 'one' } } }), ['one']);
    assert.deepEqual(parseLayerConfig({ GeoServerLayer: { name: 'topp:states', enabled: true, mimeFormats: ['image/png', 'image/jpeg'], gridSubsets: [{ gridSetName: 'EPSG:4326' }, { gridSetName: 'EPSG:900913' }], metaWidthHeight: [4, 4], expireCache: 0 } }), {
      name: 'topp:states', enabled: true, formats: ['image/png', 'image/jpeg'], gridsets: ['EPSG:4326', 'EPSG:900913'], metatile: [4, 4], expireCache: 0, quotaBytes: null, filters: [],
    });
    // XStream 꼴 — {string:[…]} · {gridSubset:[…]}
    assert.deepEqual(parseLayerConfig({ wmsLayer: { name: 'x', mimeFormats: { string: ['image/png'] }, gridSubsets: { gridSubset: { gridSetName: 'EPSG:4326' } } } })?.gridsets, ['EPSG:4326']);
    assert.deepEqual(parseSeedTasks({ 'long-array-array': [[10, 100, 30, 7, 1], [100, 100, 0, 8, 2]] }, 'topp:states'), [
      { done: 10, total: 100, remaining: 30, id: 7, status: 'running', layer: 'topp:states' },
      { done: 100, total: 100, remaining: 0, id: 8, status: 'done', layer: 'topp:states' },
    ]);
    assert.deepEqual(parseSeedTasks({}), []);
  });

  it('builds seed and truncate requests and checks their input', () => {
    const input = { layer: 'topp:states', type: 'seed' as const, gridSet: 'EPSG:4326', format: 'image/png', zoomStart: 0, zoomStop: 8, threads: 2 };
    assert.equal(seedProblem(input), null);
    assert.deepEqual(seedRequestBody(input), { seedRequest: { name: 'topp:states', gridSetId: 'EPSG:4326', zoomStart: 0, zoomStop: 8, format: 'image/png', type: 'seed', threadCount: 2 } });
    assert.ok(seedProblem({ ...input, zoomStart: 9 }));
    assert.ok(seedProblem({ ...input, threads: 0 }));
    assert.ok(seedProblem({ ...input, gridSet: '' }));
    assert.deepEqual(parseDiskQuota({ 'org.geowebcache.diskquota.DiskQuotaConfig': { enabled: false, globalExpirationPolicyName: 'LFU', globalQuota: { id: 0, bytes: 524288000 } } }), { enabled: false, limitBytes: 524288000, policy: 'LFU' });
    assert.equal(formatBytes(524288000), '500 MB');
    assert.equal(formatBytes(1536), '1.5 KB');
    assert.equal(massTruncateBody('a&b'), '<truncateLayer><layerName>a&amp;b</layerName></truncateLayer>');
  });

  it('reads parameter filters (WMTS dimensions) and sends the chosen values', () => {
    const config = parseLayerConfig({ GeoServerLayer: { name: 'demo:temp', mimeFormats: ['image/png'], gridSubsets: [{ gridSetName: 'EPSG:900913' }],
      parameterFilters: { stringParameterFilter: [{ key: 'TIME', defaultValue: '2021', values: { string: ['2020', '2021'] } }], styleParameterFilter: { key: 'STYLES', defaultValue: '' } } } });
    assert.deepEqual(config?.filters, [{ key: 'TIME', defaultValue: '2021', values: ['2020', '2021'] }, { key: 'STYLES', defaultValue: '', values: [] }]);
    assert.deepEqual(parseLayerConfig({ GeoServerLayer: { name: 'x' } })?.filters, []);
    const body = seedRequestBody({ layer: 'demo:temp', type: 'seed', gridSet: 'EPSG:900913', format: 'image/png', zoomStart: 0, zoomStop: 2, threads: 1, parameters: { TIME: '2020' } }) as { seedRequest: { parameters?: unknown } };
    assert.deepEqual(body.seedRequest.parameters, { entry: [{ string: ['TIME', '2020'] }] });
    const plain = seedRequestBody({ layer: 'a:b', type: 'seed', gridSet: 'g', format: 'image/png', zoomStart: 0, zoomStop: 1, threads: 1 }) as { seedRequest: Record<string, unknown> };
    assert.ok(!('parameters' in plain.seedRequest));
  });

  it('turns several chosen dimension values into one seed per combination', () => {
    assert.deepEqual(parameterCombinations({}), [{}]);
    assert.deepEqual(parameterCombinations({ TIME: ['2020', '2021'], ELEVATION: ['0'], STYLES: [] }), [{ TIME: '2020', ELEVATION: '0' }, { TIME: '2021', ELEVATION: '0' }]);
    assert.equal(parameterCombinations({ A: ['1', '2', '3'], B: ['x', 'y'] }).length, 6);
    assert.deepEqual(parameterCombinations({ A: ['1', '1', ''] }), [{ A: '1' }]);
  });
});
