import { tasteGeoJson, tasteGeoRequest, normalizeClientError } from './client';
import { activeConnection } from '@/lib/servers/active';
import { hasMetrics, healthPaths, KIND_LABELS, type ServerConnection } from '@/lib/servers/connections';
import { capabilitiesQuery, capabilitiesVersion, services, type ServiceId } from './capabilities';
import { extractResourceList } from './resources';
import { parsePrometheusMetrics } from './metrics';
import type { DashboardSnapshot } from './types';
import { k, kf } from '@/lib/i18n/format';

function firstString(value: unknown, candidates: string[]): string {
  if (!value || typeof value !== 'object') return '—';
  const record = value as Record<string, unknown>;
  for (const key of candidates) if (typeof record[key] === 'string') return record[key] as string;
  for (const nested of Object.values(record)) {
    const found = firstString(nested, candidates);
    if (found !== '—') return found;
  }
  return '—';
}

async function probe(connection: ServerConnection, path: string): Promise<{ ok: boolean; ms: number }> {
  const started = performance.now();
  try { await tasteGeoRequest(path, { headers: { accept: 'text/plain, application/json' } }, undefined, connection); return { ok: true, ms: Math.round(performance.now() - started) }; }
  catch { return { ok: false, ms: Math.round(performance.now() - started) }; }
}

async function probeService(connection: ServerConnection, id: ServiceId) {
  try {
    const response = await tasteGeoRequest(services[id].endpoint, { headers: { accept: 'application/xml,text/xml' } }, capabilitiesQuery(id), connection);
    const xml = await response.text();
    const version = capabilitiesVersion(xml, id);
    if (!version) return { id, label: services[id].label, state: 'degraded' as const, detail: k('사용 불가') };
    return { id, label: services[id].label, state: 'healthy' as const, detail: `${version} · ${Math.round(xml.length / 1024)} KB` };
  } catch (error) {
    const normalized = normalizeClientError(error);
    return { id, label: services[id].label, state: normalized.status === 404 ? 'unknown' as const : 'degraded' as const, detail: normalized.status === 404 ? k('사용 불가') : `HTTP ${normalized.status}` };
  }
}

/** 고른 연결의 요약. 고르기 전이면 null — 어느 서버에도 묻지 않는다. */
export async function getDashboardSnapshot(): Promise<DashboardSnapshot | null> {
  const checkedAt = new Date().toISOString();
  const connection = await activeConnection();
  if (!connection) return null;
  const server = { id: connection.id, name: connection.name, kind: connection.kind, baseUrl: connection.baseUrl };
  const health = healthPaths(connection.kind);
  const [live, ready] = health.live === health.ready
    ? await probe(connection, health.live).then((one) => [one, one] as const)
    : await Promise.all([probe(connection, health.live), probe(connection, health.ready)]);
  const json = <T,>(path: string) => tasteGeoJson<T>(path, undefined, undefined, connection);
  if (!live.ok) {
    return {
      state: 'offline', live: false, ready: false, responseTimeMs: live.ms, version: k('연결 안 됨'), build: '—',
      counts: { workspaces: null, datastores: null, layers: null, styles: null },
      services: Object.entries(services).map(([id, service]) => ({ id, label: service.label, state: 'offline', detail: k('서버 오프라인') })),
      metrics: [], system: null, error: { status: 503, code: 'UPSTREAM_UNAVAILABLE', message: kf('{0}({1}) 서버에 연결할 수 없습니다.', connection.name, KIND_LABELS[connection.kind]), details: [] }, checkedAt, server,
    };
  }

  const [versionResult, statusResult, systemResult, metricsResult, workspaceResult, serviceResults] = await Promise.all([
    json<unknown>('/rest/about/version.json').catch(() => null),
    json<unknown>('/rest/about/status.json').catch(() => null),
    json<unknown>('/rest/about/system-status.json').catch(() => null),
    hasMetrics(connection.kind)
      ? tasteGeoRequest('/metrics', { headers: { accept: 'text/plain' } }, undefined, connection).then((response) => response.text()).catch(() => '')
      : Promise.resolve(''),
    json<unknown>('/rest/workspaces.json').catch(() => null),
    Promise.all((Object.keys(services) as ServiceId[]).map((id) => probeService(connection, id))),
  ]);
  const workspaces = extractResourceList('workspaces', workspaceResult);
  const scopedCounts = await Promise.all(workspaces.slice(0, 32).map(async ({ name }) => {
    const encoded = encodeURIComponent(name);
    const [datastores, layers, styles] = await Promise.all([
      json<unknown>(`/rest/workspaces/${encoded}/datastores.json`).catch(() => null),
      json<unknown>(`/rest/workspaces/${encoded}/layers.json`).catch(() => null),
      json<unknown>(`/rest/workspaces/${encoded}/styles.json`).catch(() => null),
    ]);
    return {
      datastores: extractResourceList('datastores', datastores).length,
      layers: extractResourceList('layers', layers).length,
      styles: extractResourceList('styles', styles).length,
    };
  }));
  const totals = scopedCounts.reduce((sum, current) => ({ datastores: sum.datastores + current.datastores, layers: sum.layers + current.layers, styles: sum.styles + current.styles }), { datastores: 0, layers: 0, styles: 0 });
  const version = firstString(versionResult, ['version', 'Version']);
  const build = firstString(versionResult, ['revision', 'build', 'commit']);
  return {
    state: ready.ok ? 'healthy' : 'degraded', live: live.ok, ready: ready.ok, responseTimeMs: ready.ms,
    version, build, counts: { workspaces: workspaces.length, ...totals }, services: serviceResults,
    metrics: parsePrometheusMetrics(metricsResult), system: systemResult ?? statusResult, checkedAt, server,
  };
}
