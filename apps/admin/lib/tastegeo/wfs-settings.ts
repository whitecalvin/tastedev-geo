// WFS 세부 설정 — 서비스 설정 JSON 의 정해 둔 키만 읽고 쓴다(components/service-panel.tsx). 나머지 키는 그대로 남는다.

export const WFS_SERVICE_LEVELS = ['BASIC', 'TRANSACTIONAL', 'COMPLETE'] as const;
/** 서버가 받는 가장 큰 값. */
export const WFS_MAX_FEATURES = 2_147_483_647;
export type WfsSettings = { maxFeatures: string; serviceLevel: string; featureBounding: boolean };

function parse(text: string): Record<string, unknown> | null {
  try {
    const wfs = (JSON.parse(text) as { wfs?: unknown } | null)?.wfs;
    return wfs && typeof wfs === 'object' && !Array.isArray(wfs) ? wfs as Record<string, unknown> : null;
  } catch { return null; }
}

/** 고치는 중인 JSON 이 깨졌으면 null — 칸을 잠근다. */
export function readWfsSettings(text: string): WfsSettings | null {
  const wfs = parse(text);
  return wfs && { maxFeatures: String(wfs.maxFeatures ?? ''), serviceLevel: String(wfs.serviceLevel ?? ''), featureBounding: wfs.featureBounding === true || wfs.featureBounding === 'true' };
}

/** 값 하나를 바꾼 JSON. 비우면 키를 빼고, 서버는 그 설정의 현재 값을 유지한다. */
export function writeWfsSetting(text: string, key: keyof WfsSettings, value: string | boolean): string {
  const wfs = parse(text);
  if (!wfs) return text;
  const next = { ...wfs };
  if (value === '') delete next[key];
  else next[key] = key === 'maxFeatures' ? Number(value) : value;
  return JSON.stringify({ ...JSON.parse(text), wfs: next }, null, 2);
}

export function validMaxFeatures(value: string): boolean {
  return value === '' || (/^\d+$/.test(value) && Number(value) >= 1 && Number(value) <= WFS_MAX_FEATURES);
}
