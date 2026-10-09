// OGC API 화면 — 서버의 OGC API(Features · Tiles · Styles) JSON 문서에서 표에 쓸 값을 꺼낸다. node 모듈 없음.

export type OgcLink = { href: string; rel: string; type?: string; title?: string };
export type OgcCollection = { id: string; title: string; bbox: number[] | null };

/** 대리 API 주소 — path 는 /features/v1/... 꼴. */
export function ogcUrl(path: string, query: Record<string, string> = {}): string {
  return `/api/tastegeo/ogc?${new URLSearchParams({ path, ...query })}`;
}

/** 문서의 rel 이 같은 첫 링크 주소. */
export function linkOf(document: unknown, rel: string): string | null {
  const links = (document as { links?: OgcLink[] } | null)?.links;
  return Array.isArray(links) ? links.find((one) => one.rel === rel)?.href ?? null : null;
}

/** Features 의 collections 문서 → 표의 줄. */
export function parseCollections(document: unknown): OgcCollection[] {
  const list = (document as { collections?: Array<Record<string, unknown>> } | null)?.collections;
  if (!Array.isArray(list)) return [];
  return list.filter((one) => typeof one.id === 'string').map((one) => {
    const bbox = (one.extent as { spatial?: { bbox?: number[][] } } | undefined)?.spatial?.bbox?.[0];
    return { id: String(one.id), title: typeof one.title === 'string' ? one.title : String(one.id), bbox: Array.isArray(bbox) && bbox.length === 4 ? bbox : null };
  });
}

/** 컬렉션의 벡터 타일 주소 틀(WebMercatorQuad) — API 기준 주소(…/ogc/tiles/v1)에서 만든다. */
export function tileTemplate(tilesBase: string, collection: string): string {
  return `${tilesBase}/collections/${collection}/tiles/WebMercatorQuad/{tileMatrix}/{tileRow}/{tileCol}?f=mvt`;
}

/** Styles 의 styles 문서 → 스타일 이름. */
export function parseStyles(document: unknown): string[] {
  const list = (document as { styles?: Array<{ id?: unknown }> } | null)?.styles;
  return Array.isArray(list) ? list.map((one) => one.id).filter((id): id is string => typeof id === 'string') : [];
}
