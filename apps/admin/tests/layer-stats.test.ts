import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { parseLayerStats, sortLayers } from '@/lib/tastegeo/layer-stats';

describe('layer statistics', () => {
  const document = {
    layers: [
      { name: 'topp:roads', requests: 4, clientErrors: 1, serverErrors: 1, durationMicros: 8_000, maxMicros: 5_000, cacheHits: 3, cacheMisses: 1, incompleteMaps: 2 },
      { name: 'topp:rivers', requests: 10, clientErrors: 0, serverErrors: 0, durationMicros: 10_000, maxMicros: 2_000, cacheHits: 0, cacheMisses: 0 },
      { name: 'tiles:only', requests: 0, clientErrors: 0, serverErrors: 0, durationMicros: 0, maxMicros: 0, cacheHits: 1, cacheMisses: 9 },
      { requests: 1 },
    ],
    slow: [{ atMs: 1_700_000_000_000, requestId: 'r1', service: 'WMS', operation: 'GetMap', layers: ['topp:roads'], status: 200, micros: 5_000 }],
    limits: { layers: 500, slow: 20 },
  };

  it('reads averages, maxima and cache hit rates', () => {
    const report = parseLayerStats(document);
    assert.ok(report);
    assert.equal(report.layers.length, 3);
    const roads = report.layers[0];
    assert.equal(roads.avgMs, 2);
    assert.equal(roads.maxMs, 5);
    assert.equal(roads.cacheHitRate, 0.75);
    assert.deepEqual(report.layers.map((row) => row.incompleteMaps), [2, 0, 0]);
    assert.equal(report.layers[1].cacheHitRate, null);
    assert.equal(report.layers[2].avgMs, null);
    assert.deepEqual(report.slow, [{ at: 1_700_000_000_000, requestId: 'r1', service: 'WMS', operation: 'GetMap', layers: ['topp:roads'], status: 200, ms: 5 }]);
    assert.equal(parseLayerStats({ layers: 'x' }), null);
    assert.equal(parseLayerStats(null), null);
  });

  it('sorts busy, slow, failing and poorly cached layers first', () => {
    const rows = parseLayerStats(document)!.layers;
    const names = (key: Parameters<typeof sortLayers>[1]) => sortLayers(rows, key).map((row) => row.name);
    assert.deepEqual(names('requests'), ['topp:rivers', 'topp:roads', 'tiles:only']);
    assert.deepEqual(names('avg'), ['topp:roads', 'topp:rivers', 'tiles:only']);
    assert.deepEqual(names('max'), ['topp:roads', 'topp:rivers', 'tiles:only']);
    assert.deepEqual(names('errors'), ['topp:roads', 'tiles:only', 'topp:rivers']);
    assert.deepEqual(names('cache'), ['tiles:only', 'topp:roads', 'topp:rivers']);
  });
});
