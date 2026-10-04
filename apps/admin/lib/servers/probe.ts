import { normalizeClientError, tasteGeoJson, tasteGeoRequest } from '@/lib/tastegeo/client';
import { healthPaths, KIND_LABELS, type ServerConnection } from './connections';
import { k, kf } from '@/lib/i18n/format';

export type ProbeResult = {
  ok: boolean;
  ms: number;
  /** 서버가 알려 준 판(못 받으면 null). */
  version: string | null;
  message: string;
};

function findVersion(value: unknown): string | null {
  if (!value || typeof value !== 'object') return null;
  const record = value as Record<string, unknown>;
  for (const key of ['version', 'Version']) if (typeof record[key] === 'string') return record[key] as string;
  for (const nested of Object.values(record)) {
    const found = findVersion(nested);
    if (found) return found;
  }
  return null;
}

/** 연결 시험 — 종류에 맞는 상태 점검 경로를 묻고, 되면 판 번호(/rest/about/version.json)도 묻는다. 인증까지 확인된다. */
export async function probeConnection(connection: ServerConnection): Promise<ProbeResult> {
  const started = performance.now();
  try {
    await tasteGeoRequest(healthPaths(connection.kind).ready, { headers: { accept: 'application/json, text/plain' } }, undefined, connection);
    const about = await tasteGeoJson<unknown>('/rest/about/version.json', undefined, undefined, connection).catch((error) => {
      const body = normalizeClientError(error);
      if (body.status === 401 || body.status === 403) throw error;
      return null;
    });
    const ms = Math.round(performance.now() - started);
    const version = findVersion(about);
    return { ok: true, ms, version, message: kf('{0} 연결됨{1} · {2} ms', KIND_LABELS[connection.kind], version ? ` · ${version}` : '', ms) };
  } catch (error) {
    const ms = Math.round(performance.now() - started);
    const body = normalizeClientError(error);
    const message = body.status === 401 || body.status === 403
      ? k('서버에는 닿았지만 인증이 거부되었습니다 — 계정 · 비밀번호 · 토큰을 확인하세요.')
      : body.status === 404
        ? kf('서버에는 닿았지만 {0} 경로가 없습니다 — 종류와 주소(경로 앞부분, 예: /geoserver)를 확인하세요.', KIND_LABELS[connection.kind])
        : body.message;
    return { ok: false, ms, version: null, message };
  }
}
