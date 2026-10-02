import { tasteGeoJson, tasteGeoRequest, normalizeClientError } from './client';
import { capabilitiesQuery, services, type ServiceId } from './capabilities';
import { extractResourceList } from './resources';
import { parsePrometheusMetrics } from './metrics';
import type { DashboardSnapshot } from './types';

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

async function probe(path: string): Promise<{ ok: boolean; ms: number }> {
  const started = performance.now();
  try { await tasteGeoRequest(path, { headers: { accept: 'text/plain, application/json' } }); return { ok: true, ms: Math.round(performance.now() - started) }; }
  catch { return { ok: false, ms: Math.round(performance.now() - started) }; }
}

async function probeService(id: ServiceId) {
  try {
    const response = await tasteGeoRequest(services[id].endpoint, { headers: { accept: 'application/xml,text/xml' } }, capabilitiesQuery(id));
    const xml = await response.text();
    return { id, label: services[id].label, state: 'healthy' as const, detail: `${services[id].version} · ${Math.round(xml.length / 1024)} KB` };
  } catch (error) {
    const normalized = normalizeClientError(error);
    return { id, label: services[id].label, state: normalized.status === 404 ? 'unknown' as const : 'degraded' as const, detail: normalized.status === 404 ? '사용 불가' : `HTTP ${normalized.status}` };
  }
}

export async function getDashboardSnapshot(): Promise<DashboardSnapshot> {
  const checkedAt = new Date().toISOString();
  const [live, ready] = await Promise.all([probe('/health/live'), probe('/health/ready')]);
  if (!live.ok) {
    return {
      state: 'offline', live: false, ready: false, responseTimeMs: live.ms, version: '연결 안 됨', build: '—',
      counts: { workspaces: null, datastores: null, layers: null, styles: null },
      services: Object.entries(services).map(([id, service]) => ({ id, label: service.label, state: 'offline', detail: '서버 오프라인' })),
      metrics: [], system: null, error: { status: 503, code: 'UPSTREAM_UNAVAILABLE', message: 'TasteGeo 서버에 연결할 수 없습니다.', details: [] }, checkedAt,
    };
  }

  const [versionResult, statusResult, systemResult, metricsResult, workspaceResult, serviceResults] = await Promise.all([
    tasteGeoJson<unknown>('/rest/about/version.json').catch(() => null),
    tasteGeoJson<unknown>('/rest/about/status.json').catch(() => null),
    tasteGeoJson<unknown>('/rest/about/system-status.json').catch(() => null),
    tasteGeoRequest('/metrics', { headers: { accept: 'text/plain' } }).then((response) => response.text()).catch(() => ''),
    tasteGeoJson<unknown>('/rest/workspaces.json').catch(() => null),
    Promise.all((Object.keys(services) as ServiceId[]).map(probeService)),
  ]);
  const workspaces = extractResourceList('workspaces', workspaceResult);
  const scopedCounts = await Promise.all(workspaces.slice(0, 32).map(async ({ name }) => {
    const encoded = encodeURIComponent(name);
    const [datastores, layers, styles] = await Promise.all([
      tasteGeoJson<unknown>(`/rest/workspaces/${encoded}/datastores.json`).catch(() => null),
      tasteGeoJson<unknown>(`/rest/workspaces/${encoded}/layers.json`).catch(() => null),
      tasteGeoJson<unknown>(`/rest/workspaces/${encoded}/styles.json`).catch(() => null),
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
    metrics: parsePrometheusMetrics(metricsResult), system: systemResult ?? statusResult, checkedAt,
  };
}
