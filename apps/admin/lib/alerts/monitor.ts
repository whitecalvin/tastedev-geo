import { getServerStore } from '@/lib/servers/active';
import type { ServerConnection } from '@/lib/servers/connections';
import { TasteGeoClientError, tasteGeoRequest } from '@/lib/tastegeo/client';
import { hasRequestMetrics, MONITOR_SERVICES, parsePrometheusSamples, snapshotOf } from '@/lib/tastegeo/monitor';
import { parseDiskQuota } from '@/lib/tastegeo/tile-cache';
import { exceeds, measure, webhookBody, type AlertEvent, type AlertRule, type ServerSample } from './rules';
import { pushHistory, readAlertSettings, runtime } from './store';

// 알림 평가 — 1분마다 규칙을 켠 연결만 읽는다(고르지 않은 연결에 함부로 묻지 않는다: 규칙이 곧 그 연결을 지켜보라는 뜻).
// 읽기는 GET 만(/metrics, 디스크 규칙이 있으면 /gwc/rest/diskquota.json). 울림 · 풀림이 바뀔 때만 웹훅을 보낸다.

export const CHECK_INTERVAL_MS = 60_000;
const WEBHOOK_TIMEOUT_MS = 5_000;

/** 연결 하나를 읽는다. HTTP 응답이 오면(404 라도) 닿은 것, 연결 실패 · 시간 초과면 안 닿은 것. */
export async function sampleServer(connection: ServerConnection, needDisk: boolean, now: number): Promise<ServerSample> {
  const sample: ServerSample = { at: now, reachable: false, metrics: false, requests: 0, serverErrors: 0, durationSum: 0, durationCount: 0, cacheOccupancy: null, cacheLimit: null };
  try {
    const response = await tasteGeoRequest('/metrics', { headers: { accept: 'text/plain' } }, undefined, connection);
    sample.reachable = true;
    const samples = parsePrometheusSamples((await response.text()).slice(0, 512 * 1024));
    if (hasRequestMetrics(samples)) {
      sample.metrics = true;
      const snapshot = snapshotOf(samples, now);
      for (const service of MONITOR_SERVICES) {
        const counters = snapshot.services[service];
        sample.requests += counters.requests;
        sample.serverErrors += counters.serverErrors;
        sample.durationSum += counters.durationSum;
        sample.durationCount += counters.durationCount;
      }
    }
    sample.cacheOccupancy = samples.find((one) => one.name === 'geoserver_tile_cache_occupancy_bytes')?.value ?? null;
  } catch (error) {
    if (error instanceof TasteGeoClientError && error.body.status !== 503 && error.body.status !== 504) sample.reachable = true;
  }
  if (needDisk && sample.reachable) {
    try {
      const quota = parseDiskQuota(await (await tasteGeoRequest('/gwc/rest/diskquota.json', {}, undefined, connection)).json());
      sample.cacheLimit = quota?.limitBytes ?? null;
    } catch { /* 디스크 한도를 주지 않는 서버 */ }
  }
  return sample;
}

export async function sendWebhook(url: string, body: Record<string, unknown>): Promise<string | null> {
  try {
    const response = await fetch(url, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(body),
      signal: AbortSignal.timeout(WEBHOOK_TIMEOUT_MS),
      redirect: 'manual',
      cache: 'no-store',
    });
    return response.ok ? null : `HTTP ${response.status}`;
  } catch (error) {
    return error instanceof Error ? error.message.slice(0, 200) : 'failed';
  }
}

export type CheckDeps = {
  connection: (id: string) => ServerConnection | undefined;
  sample: (connection: ServerConnection, needDisk: boolean, now: number) => Promise<ServerSample>;
  send: (url: string, body: Record<string, unknown>) => Promise<string | null>;
};

const defaultDeps: CheckDeps = {
  connection: (id) => getServerStore().get(id),
  sample: sampleServer,
  send: sendWebhook,
};

/** 한 번 평가한다 — 바뀐 알림(울림 · 풀림)을 돌려준다. 겹쳐 돌지 않는다. */
export async function checkAlerts(now = Date.now(), deps: CheckDeps = defaultDeps): Promise<AlertEvent[]> {
  if (runtime.checking) return [];
  runtime.checking = true;
  try {
    const settings = readAlertSettings();
    const enabled = settings.rules.filter((rule) => rule.enabled);
    // 지워지거나 꺼진 규칙의 울림은 조용히 지운다.
    for (const id of [...runtime.active.keys()]) if (!enabled.some((rule) => rule.id === id)) runtime.active.delete(id);
    const byServer = new Map<string, AlertRule[]>();
    for (const rule of enabled) byServer.set(rule.serverId, [...(byServer.get(rule.serverId) ?? []), rule]);
    const events: AlertEvent[] = [];
    for (const [serverId, rules] of byServer) {
      const connection = deps.connection(serverId);
      if (!connection) continue;
      const sample = await deps.sample(connection, rules.some((rule) => rule.kind === 'cache_disk'), now);
      const previous = runtime.samples.get(serverId) ?? null;
      runtime.samples.set(serverId, sample);
      if (sample.reachable) runtime.downSince.delete(serverId);
      else if (!runtime.downSince.has(serverId)) runtime.downSince.set(serverId, now);
      const since = runtime.downSince.get(serverId);
      const downMinutes = since === undefined ? 0 : (now - since) / 60_000;
      for (const rule of rules) {
        const value = measure(rule, previous, sample, downMinutes);
        if (value === null) continue;
        const active = runtime.active.get(rule.id);
        const base = { at: now, ruleId: rule.id, serverId, serverName: connection.name, kind: rule.kind, threshold: rule.threshold, value };
        if (exceeds(rule, value)) {
          if (active) active.value = value;
          else { runtime.active.set(rule.id, { since: now, value }); events.push({ ...base, state: 'fired' }); }
        } else if (active) {
          runtime.active.delete(rule.id);
          events.push({ ...base, state: 'resolved' });
        }
      }
    }
    for (const event of events) {
      if (settings.webhookUrl) {
        const failure = await deps.send(settings.webhookUrl, webhookBody(event));
        if (failure) event.webhookError = failure;
      }
      pushHistory(event);
    }
    runtime.lastCheck = now;
    return events;
  } finally {
    runtime.checking = false;
  }
}

/** 관리 콘솔이 켜질 때 한 번(instrumentation.ts). */
export function startAlertMonitor(intervalMs = CHECK_INTERVAL_MS): void {
  if (runtime.started) return;
  runtime.started = true;
  const tick = () => { void checkAlerts().catch(() => undefined); };
  setTimeout(tick, 10_000).unref?.();
  setInterval(tick, intervalMs).unref?.();
}
