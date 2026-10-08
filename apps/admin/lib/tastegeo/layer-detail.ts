// 레이어 상세 화면(components/layer-detail.tsx)의 읽기 규칙 — 시험이 함께 쓴다. 브라우저에서도 쓰므로 node 모듈을 가져오지 않는다.
//
// 한 레이어를 세 곳에서 모은다.
//   REST  /rest/workspaces/<ws>/layers/<이름>  — 기본 스타일 · 원본 · 조회 가능(TASTEGEO 는 짧게, GeoServer 는 type · styles 까지)
//   WMS   GetCapabilities 의 <Layer>            — 제목 · 요약 · 좌표계 목록 · 경위도 범위 · 스타일
//   WFS   GetFeature(GeoJSON, 처음 N개)         — 속성 열 · 도형 종류(벡터만)

export type LayerRestInfo = {
  name: string;
  /** GeoServer 는 VECTOR · RASTER 를 알려 준다. TASTEGEO 는 비어 있다. */
  type: string | null;
  defaultStyle: string | null;
  styles: string[];
  resource: string | null;
  queryable: boolean | null;
};

const text = (value: unknown): string | null => (typeof value === 'string' && value.trim() ? value.trim() : null);

/** REST 레이어 문서(TASTEGEO · GeoServer)를 한 꼴로. */
export function parseLayerRest(value: unknown): LayerRestInfo | null {
  const layer = (value as { layer?: Record<string, unknown> } | null)?.layer;
  if (!layer || typeof layer !== 'object') return null;
  const named = (inner: unknown) => text((inner as { name?: unknown } | null)?.name);
  const rawStyles = (layer.styles as { style?: unknown } | undefined)?.style;
  const styles = (Array.isArray(rawStyles) ? rawStyles : rawStyles ? [rawStyles] : []).map(named).filter((one): one is string => Boolean(one));
  return {
    name: text(layer.name) ?? '',
    type: text(layer.type),
    defaultStyle: named(layer.defaultStyle),
    styles,
    resource: named(layer.resource),
    queryable: typeof layer.queryable === 'boolean' ? layer.queryable : null,
  };
}

export type FeatureSample = { columns: string[]; rows: Array<Record<string, string>>; geometryTypes: string[]; total: number | null };

function cell(value: unknown): string {
  if (value === null || value === undefined) return '';
  if (typeof value === 'object') return JSON.stringify(value);
  return String(value);
}

/** WFS GetFeature GeoJSON 에서 속성 표를 만든다(열은 처음 나온 차례, id 는 맨 앞). */
export function parseFeatureSample(value: unknown): FeatureSample {
  const collection = value as { features?: unknown; numberMatched?: unknown; totalFeatures?: unknown } | null;
  const features = Array.isArray(collection?.features) ? collection.features as Array<{ id?: unknown; properties?: Record<string, unknown> | null; geometry?: { type?: unknown } | null }> : [];
  const columns: string[] = [];
  const geometryTypes = new Set<string>();
  const rows = features.map((feature) => {
    const row: Record<string, string> = {};
    if (feature.id !== undefined) { row.id = cell(feature.id); if (!columns.includes('id')) columns.unshift('id'); }
    for (const [key, inner] of Object.entries(feature.properties ?? {})) {
      if (!columns.includes(key)) columns.push(key);
      row[key] = cell(inner);
    }
    const geometry = feature.geometry?.type;
    if (typeof geometry === 'string') geometryTypes.add(geometry);
    return row;
  });
  const totalRaw = collection?.numberMatched ?? collection?.totalFeatures;
  const total = typeof totalRaw === 'number' ? totalRaw : typeof totalRaw === 'string' && /^\d+$/.test(totalRaw) ? Number(totalRaw) : null;
  return { columns, rows, geometryTypes: [...geometryTypes], total };
}

export type CapabilitiesLayer = {
  name: string;
  title: string | null;
  abstract: string | null;
  keywords: string[];
  crs: string[];
  /** 경위도 범위 [서, 남, 동, 북]. */
  bbox: [number, number, number, number] | null;
  styles: Array<{ name: string; title: string | null }>;
  queryable: boolean;
  /** WMS 차원(시간 · 높이 …) — 값 목록과 기본값. 없으면 빈 목록. */
  dimensions: LayerDimension[];
};

export type LayerDimension = { name: string; units: string; defaultValue: string; values: string[] };

/** WMS 1.3.0 GetCapabilities 에서 레이어 하나를 찾는다(이름은 ws:이름 또는 이름). DOMParser 가 있는 곳(브라우저)에서 부른다. */
export function findCapabilitiesLayer(xml: string, workspace: string, name: string, parser: { parseFromString(source: string, type: 'application/xml'): Document }): CapabilitiesLayer | null {
  const document = parser.parseFromString(xml, 'application/xml');
  if (document.getElementsByTagName('parsererror').length) return null;
  const wanted = new Set([`${workspace}:${name}`, name]);
  const layers = [...document.getElementsByTagNameNS('*', 'Layer')];
  const own = (element: Element, tag: string) => [...element.children].filter((child) => child.localName === tag);
  const target = layers.find((element) => wanted.has(own(element, 'Name')[0]?.textContent?.trim() ?? ''));
  if (!target) return null;
  const first = (tag: string) => text(own(target, tag)[0]?.textContent);
  const box = own(target, 'EX_GeographicBoundingBox')[0];
  const number = (tag: string) => Number(box ? own(box, tag)[0]?.textContent : NaN);
  const bbox = box ? [number('westBoundLongitude'), number('southBoundLatitude'), number('eastBoundLongitude'), number('northBoundLatitude')] as [number, number, number, number] : null;
  return {
    name: first('Name') ?? name,
    title: first('Title'),
    abstract: first('Abstract'),
    keywords: [...(own(target, 'KeywordList')[0]?.children ?? [])].map((one) => one.textContent?.trim() ?? '').filter(Boolean),
    crs: own(target, 'CRS').map((one) => one.textContent?.trim() ?? '').filter(Boolean),
    bbox: bbox && bbox.every(Number.isFinite) ? bbox : null,
    styles: own(target, 'Style').map((style) => ({ name: text(own(style, 'Name')[0]?.textContent) ?? '', title: text(own(style, 'Title')[0]?.textContent) })).filter((one) => one.name),
    queryable: target.getAttribute('queryable') === '1' || target.getAttribute('queryable') === 'true',
    dimensions: own(target, 'Dimension').map((element) => ({
      name: element.getAttribute('name')?.trim().toLowerCase() ?? '',
      units: element.getAttribute('units') ?? '',
      defaultValue: element.getAttribute('default') ?? '',
      values: (element.textContent ?? '').split(',').map((one) => one.trim()).filter(Boolean).slice(0, 10_000),
    })).filter((one) => one.name && one.values.length),
  };
}

/** 레이어 상세 화면 주소. */
export function layerViewHref(workspace: string, name: string): string {
  return `/admin/catalog/layers/view?${new URLSearchParams({ workspace, name })}`;
}
