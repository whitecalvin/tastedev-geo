// 스타일 원문의 형식 — SLD(XML) 와 MBStyle(Mapbox GL 스타일 JSON). 서버(TASTEGEO)는 MBStyle 을 SLD 로 바꿔 저장한다.
// 브라우저에서도 쓰므로 node 모듈을 가져오지 않는다.

export type StyleFormat = 'sld' | 'mbstyle';

export const STYLE_CONTENT_TYPE: Record<StyleFormat, string> = {
  sld: 'application/vnd.ogc.sld+xml',
  mbstyle: 'application/vnd.geoserver.mbstyle+json',
};

/** 원문이 MBStyle(layers 목록이 있는 JSON 객체)인지. */
export function isMbStyle(text: string): boolean {
  if (!text.trimStart().startsWith('{')) return false;
  try {
    const value = JSON.parse(text) as { layers?: unknown };
    return Boolean(value) && typeof value === 'object' && Array.isArray(value.layers);
  } catch {
    return false;
  }
}

export function styleFormatOf(text: string): StyleFormat {
  return isMbStyle(text) ? 'mbstyle' : 'sld';
}
