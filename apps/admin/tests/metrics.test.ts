import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { parsePrometheusMetrics } from '@/lib/tastegeo/metrics';

describe('Prometheus parser', () => {
  it('ignores comments and malformed values while aggregating labels', () => {
    const metrics = parsePrometheusMetrics('# HELP requests\nrequests_total{service="wms"} 2\nrequests_total{service="wfs"} 3\nnot valid\nsecret_token abc');
    assert.deepEqual(metrics, [{ name: 'requests_total', value: 5 }]);
  });
});
