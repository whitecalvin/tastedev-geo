import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { measure, normalizeSettings, webhookBody, type AlertRule, type ServerSample } from '@/lib/alerts/rules';
import { checkAlerts, type CheckDeps } from '@/lib/alerts/monitor';
import { runtime, writeAlertSettings } from '@/lib/alerts/store';
import type { ServerConnection } from '@/lib/servers/connections';

const sample = (change: Partial<ServerSample> = {}): ServerSample => ({
  at: 0, reachable: true, metrics: true, requests: 0, serverErrors: 0, durationSum: 0, durationCount: 0, cacheOccupancy: null, cacheLimit: null, ...change,
});
const rule = (change: Partial<AlertRule>): AlertRule => ({ id: 'r1', serverId: 'geo', kind: 'server_errors', threshold: 5, enabled: true, ...change });

describe('alert rules', () => {
  it('measures error rate and response time between two reads', () => {
    const before = sample({ requests: 100, serverErrors: 1, durationSum: 10, durationCount: 100 });
    const after = sample({ requests: 200, serverErrors: 11, durationSum: 40, durationCount: 200 });
    assert.equal(measure(rule({}), before, after, 0), 10);
    assert.equal(measure(rule({ kind: 'slow_response' }), before, after, 0), 300);
    // Too few requests, no previous read, or a restarted server give no value.
    assert.equal(measure(rule({}), before, sample({ requests: 110 }), 0), null);
    assert.equal(measure(rule({}), null, after, 0), null);
    assert.equal(measure(rule({}), after, before, 0), null);
    assert.equal(measure(rule({ kind: 'cache_disk' }), null, sample({ cacheOccupancy: 45, cacheLimit: 50 }), 0), 90);
    assert.equal(measure(rule({ kind: 'unreachable' }), null, sample({ reachable: false }), 4), 4);
  });

  it('checks settings and webhook addresses', () => {
    let next = 0;
    const id = () => `id${++next}`;
    const ok = normalizeSettings({ webhookUrl: ' https://hooks.example.com/x ', rules: [{ serverId: 'geo', kind: 'cache_disk', threshold: 80 }] }, id);
    assert.deepEqual(ok.settings, { webhookUrl: 'https://hooks.example.com/x', rules: [{ id: 'id1', serverId: 'geo', kind: 'cache_disk', threshold: 80, enabled: true }] });
    assert.ok(normalizeSettings({ webhookUrl: 'ftp://x', rules: [] }, id).problem);
    assert.ok(normalizeSettings({ webhookUrl: 'https://user:pw@x', rules: [] }, id).problem);
    assert.ok(normalizeSettings({ rules: [{ serverId: 'geo', kind: 'server_errors', threshold: 101 }] }, id).problem);
    assert.ok(normalizeSettings({ rules: [{ serverId: 'geo', kind: 'nope', threshold: 1 }] }, id).problem);
    assert.ok(normalizeSettings({ rules: [{ kind: 'server_errors', threshold: 1 }] }, id).problem);
    const body = webhookBody({ at: 0, state: 'fired', ruleId: 'r1', serverId: 'geo', serverName: '운영', kind: 'server_errors', threshold: 5, value: 12.5 });
    assert.equal(body.state, 'fired');
    assert.match(String(body.text), /운영/);
    assert.match(String(body.text), /13%|12\.5%/);
  });

  it('fires once, sends the webhook, and resolves when the value drops', async () => {
    writeAlertSettings({ webhookUrl: 'https://hooks.example.com/alerts', rules: [rule({ id: 'errors' }), rule({ id: 'down', kind: 'unreachable', threshold: 2 }), rule({ id: 'off', enabled: false })] }, null);
    runtime.active.clear(); runtime.samples.clear(); runtime.downSince.clear(); runtime.history.length = 0;
    const sent: Array<Record<string, unknown>> = [];
    const reads: ServerSample[] = [
      sample({ requests: 100 }),
      sample({ requests: 200, serverErrors: 20 }),
      sample({ requests: 300, serverErrors: 40 }),
      sample({ requests: 400, serverErrors: 41 }),
      sample({ reachable: false, metrics: false }),
      sample({ reachable: false, metrics: false }),
      sample({ reachable: false, metrics: false }),
    ];
    let read = 0;
    const deps: CheckDeps = {
      connection: (id) => (id === 'geo' ? { id: 'geo', name: '운영 GeoServer' } as ServerConnection : undefined),
      sample: async () => reads[read++],
      send: async (_url, body) => { sent.push(body); return null; },
    };
    const minute = 60_000;
    assert.deepEqual(await checkAlerts(0, deps), []);
    const fired = await checkAlerts(minute, deps);
    assert.deepEqual(fired.map((event) => [event.ruleId, event.state]), [['errors', 'fired']]);
    assert.deepEqual(await checkAlerts(2 * minute, deps), [], 'still firing: no new event');
    const resolved = await checkAlerts(3 * minute, deps);
    assert.deepEqual(resolved.map((event) => [event.ruleId, event.state]), [['errors', 'resolved']]);
    assert.deepEqual(await checkAlerts(4 * minute, deps), []);
    assert.deepEqual(await checkAlerts(5 * minute, deps), []);
    const down = await checkAlerts(6 * minute, deps);
    assert.deepEqual(down.map((event) => [event.ruleId, event.state, event.value]), [['down', 'fired', 2]]);
    assert.equal(sent.length, 3);
    assert.equal(runtime.history.length, 3);
    assert.equal(runtime.history[0].ruleId, 'down');
    assert.ok(runtime.active.has('down'));
  });
});
