import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { hasRequestMetrics, niceMax, parsePrometheusSamples, pointBetween, pushPoint, snapshotOf, totalsOf } from '@/lib/tastegeo/monitor';

const text = (wms: number, wmsErrors: number, seconds: number, count: number, hits: number, misses: number) => [
  '# TYPE geoserver_requests_total counter',
  `geoserver_requests_total ${wms + 3}`,
  `geoserver_requests_by_result_total{service="wms",outcome="success"} ${wms - wmsErrors}`,
  `geoserver_requests_by_result_total{service="wms",outcome="server_error"} ${wmsErrors}`,
  'geoserver_requests_by_result_total{service="wfs",outcome="client_error"} 3',
  '# TYPE geoserver_request_duration_seconds summary',
  `geoserver_request_duration_seconds_sum{service="wms"} ${seconds}`,
  `geoserver_request_duration_seconds_count{service="wms"} ${count}`,
  `geoserver_tile_cache_hits_total ${hits}`,
  `geoserver_tile_cache_misses_total ${misses}`,
].join('\n');

describe('monitor', () => {
  it('reads labelled Prometheus samples', () => {
    const samples = parsePrometheusSamples(text(10, 1, 2.5, 10, 6, 4));
    assert.ok(hasRequestMetrics(samples));
    assert.deepEqual(samples[1], { name: 'geoserver_requests_by_result_total', labels: { service: 'wms', outcome: 'success' }, value: 9 });
    assert.ok(!hasRequestMetrics(parsePrometheusSamples('jvm_memory_bytes 1')));
    const totals = totalsOf(snapshotOf(samples, 0));
    assert.deepEqual(totals, { requests: 13, errors: 4, avgMs: 250, cacheHitRate: 0.6 });
  });

  it('turns two snapshots into rates, error share, latency and cache hits', () => {
    const before = snapshotOf(parsePrometheusSamples(text(10, 1, 2.5, 10, 6, 4)), 0);
    const after = snapshotOf(parsePrometheusSamples(text(30, 6, 4.5, 30, 15, 5)), 5000);
    const point = pointBetween(before, after);
    assert.ok(point);
    assert.equal(point.rate.wms, 4);
    assert.equal(point.rate.wfs, 0);
    assert.equal(point.totalRate, 4);
    assert.equal(point.errorRate, 0.25);
    assert.equal(point.serverErrorRate, 0.25);
    assert.equal(point.avgMs.wms, 100);
    assert.equal(point.avgMs.wfs, null);
    assert.equal(point.cacheHitRate, 0.9);
    // 서버가 다시 시작해 카운터가 줄면 그 구간은 건너뛴다.
    assert.equal(pointBetween(after, snapshotOf(parsePrometheusSamples(text(2, 0, 0.1, 2, 0, 0)), 10_000)), null);
    assert.equal(pointBetween(before, { ...before }), null);
  });

  it('keeps a bounded series and picks a readable axis', () => {
    const before = snapshotOf([], 0);
    const point = pointBetween(before, snapshotOf([], 1000))!;
    assert.equal(point.errorRate, null);
    assert.equal(pushPoint([point, point], point, 2).length, 2);
    assert.equal(niceMax(0), 1);
    assert.equal(niceMax(3.2), 5);
    assert.equal(niceMax(120), 200);
    assert.equal(niceMax(0.04), 0.05);
  });
});
