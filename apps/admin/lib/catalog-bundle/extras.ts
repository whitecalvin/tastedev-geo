// 카탈로그 밖의 설정 — 서비스 설정 · 사용자 정의 타일 격자 · 레이어별 타일 캐시 정책 · 데이터 접근 규칙을
// GeoServer · TASTEGEO 의 REST 꼴과 중립 꼴(model.ts) 사이에서 바꾼다. 브라우저 · 서버 모두에서 쓴다(순수 함수).
//
//   서비스      /rest/services/<wms|wfs|wmts|wcs>/settings.json — GeoServer 는 abstract 를 abstrct 로 적는다
//   타일 격자   TASTEGEO /gwc/rest/gridsets/<이름>.json(원점 · 0단 해상도 · 단마다 반) ↔ GeoServer(GWC) XML(범위 · 해상도 목록)
//   타일 정책   /gwc/rest/layers/<ws:이름> — 만료(expireCache)는 둘 다, 용량 한도(quotaBytes)는 TASTEGEO 만
//   접근 규칙   /rest/security/acl/layers.json {"ws.layer.r": "ROLE_A,ROLE_B"} — GeoServer · TASTEGEO 같은 꼴

export type ServiceId = 'wms' | 'wfs' | 'wmts' | 'wcs';
export const SERVICES: ServiceId[] = ['wms', 'wfs', 'wmts', 'wcs'];
export type BundleService = { service: ServiceId; enabled: boolean | null; title: string | null; abstract: string | null; serviceLevel: string | null; maxFeatures: number | null; featureBounding?: boolean };
export type BundleGridSet = { name: string; epsg: number; originX: number; originY: number; tilesWide: number; tilesHigh: number; resolution: number; maxLevel: number };
export type BundleTileLayer = { layer: string; expireSeconds: number | null; quotaBytes: number | null };
export type BundleDataRule = { rule: string; roles: string[] };

const text = (value: unknown): string | null => (typeof value === 'string' && value.trim() ? value.trim() : null);
const numberOf = (value: unknown): number | null => {
  const parsed = typeof value === 'number' ? value : typeof value === 'string' && value.trim() ? Number(value) : NaN;
  return Number.isFinite(parsed) ? parsed : null;
};

// ── 서비스 설정 ───────────────────────────────────────────────────────────

export function serviceFromRest(service: ServiceId, document: unknown): BundleService | null {
  const body = (document as Record<string, unknown> | null)?.[service] as Record<string, unknown> | undefined;
  if (!body || typeof body !== 'object') return null;
  return {
    service,
    enabled: typeof body.enabled === 'boolean' ? body.enabled : null,
    title: text(body.title),
    abstract: text(body.abstract) ?? text(body.abstrct),
    serviceLevel: service === 'wfs' ? text(body.serviceLevel) : null,
    maxFeatures: service === 'wfs' ? numberOf(body.maxFeatures) : null,
    ...(service === 'wfs' && typeof body.featureBounding === 'boolean' ? { featureBounding: body.featureBounding } : {}),
  };
}

/** PUT 본문 — 아는 칸만(모르는 칸은 대상의 것을 그대로 둔다). */
export function serviceDocument(one: BundleService, target: 'geoserver' | 'tastegeo'): Record<string, unknown> {
  const body: Record<string, unknown> = {};
  if (one.enabled !== null) body.enabled = one.enabled;
  if (one.title !== null) body.title = one.title;
  if (one.abstract !== null) body[target === 'geoserver' ? 'abstrct' : 'abstract'] = one.abstract;
  if (one.service === 'wfs' && one.serviceLevel !== null) body.serviceLevel = one.serviceLevel;
  if (one.service === 'wfs' && one.maxFeatures !== null) body.maxFeatures = one.maxFeatures;
  if (one.service === 'wfs' && one.featureBounding !== undefined) body.featureBounding = one.featureBounding;
  return { [one.service]: body };
}

// ── 담당자 정보 ───────────────────────────────────────────────────────────

const CONTACT_NAMES = [
  'contactOrganization', 'contactPerson', 'contactPosition', 'contactEmail', 'contactVoice', 'contactFacsimile',
  'addressCountry', 'addressState', 'addressCity', 'addressDeliveryPoint', 'addressPostalCode',
];
/** 서버 하나의 담당자 정보 — 이름은 GeoServer · TASTEGEO 의 /rest/settings/contact 와 같다. */
export type BundleContact = Record<string, string>;

/** 적힌 값만. 하나도 없으면 빈 객체. */
export function contactFromRest(document: unknown): BundleContact {
  const body = (document as { contact?: Record<string, unknown> } | null)?.contact;
  return Object.fromEntries(CONTACT_NAMES.map((name) => [name, text(body?.[name])]).filter((one): one is [string, string] => one[1] !== null));
}

/** PUT 본문 — 없는 값은 비워, 덮어쓰거나 되돌릴 때 대상의 옛 값과 섞이지 않게 한다. */
export const contactDocument = (contact: BundleContact) => ({ contact: Object.fromEntries(CONTACT_NAMES.map((name) => [name, contact[name] ?? ''])) });

// ── 타일 격자 ─────────────────────────────────────────────────────────────

const TILE = 256;
/** GeoServer · GWC 에 처음부터 있는 격자 — 옮기지 않는다. */
export const BUILTIN_GRIDSETS = new Set(['EPSG:4326', 'EPSG:900913', 'EPSG:3857', 'GoogleCRS84Quad', 'GlobalCRS84Pixel', 'GlobalCRS84Scale', 'GoogleMapsCompatible']);

/** GeoServer 3(GWC 2)이 처음부터 갖고 있는 격자 — 레이어가 쓸 때만 담는다. */
export const GEOSERVER_STOCK_GRIDSET = /^(?:EPSG:(?:4326|900913)x2|CanadianNAD83_LCC(?:x2)?|(?:UTM\d\dWGS84|UPS(?:Arctic|Antarctic)WGS84|WorldCRS84|WorldMercatorWGS84|WebMercator|EuropeanETRS89_LAEA)Quad(?:x2)?)$/;

/** GWC 레이어 XML 이 쓰는 격자 이름들. */
export const gridSetsOfTileLayer = (xml: string): string[] => [...xml.matchAll(/<gridSetName>([^<]+)<\/gridSetName>/g)].map((one) => one[1].trim());

export function gridSetFromTasteGeo(document: unknown): BundleGridSet | null {
  const grid = (document as { gridSet?: Record<string, unknown> } | null)?.gridSet;
  if (!grid || grid.builtin === true) return null;
  const values = ['epsg', 'originX', 'originY', 'tilesWide', 'tilesHigh', 'resolution', 'maxLevel'].map((key) => numberOf(grid[key]));
  const name = text(grid.name);
  if (!name || values.some((one) => one === null)) return null;
  const [epsg, originX, originY, tilesWide, tilesHigh, resolution, maxLevel] = values as number[];
  return { name, epsg, originX, originY, tilesWide, tilesHigh, resolution, maxLevel };
}

export const gridSetTasteGeoDocument = (one: BundleGridSet) => ({ gridSet: { ...one } });

const tag = (xml: string, name: string): string | null => {
  const match = new RegExp(`<${name}>([\\s\\S]*?)</${name}>`).exec(xml);
  return match ? match[1].trim() : null;
};
const doubles = (xml: string | null): number[] => [...(xml ?? '').matchAll(/<double>([^<]+)<\/double>/g)].map((one) => Number(one[1]));

/**
 * GWC 격자 XML → 중립 꼴. TASTEGEO 격자는 256 픽셀 타일, 단마다 해상도가 반이므로 그 꼴이 아니면 이유를 돌려준다.
 * 원점은 범위의 왼쪽 아래(alignTopLeft 면 위쪽 끝에서 타일 수만큼 내려온 곳).
 */
export function gridSetFromGeoServerXml(xml: string): BundleGridSet | { name: string | null; problem: string } {
  const name = tag(xml, 'name');
  const epsg = numberOf(tag(tag(xml, 'srs') ?? '', 'number'));
  const extent = doubles(tag(xml, 'coords'));
  const resolutions = doubles(tag(xml, 'resolutions'));
  const width = numberOf(tag(xml, 'tileWidth')) ?? TILE;
  const height = numberOf(tag(xml, 'tileHeight')) ?? TILE;
  if (!name || epsg === null || extent.length !== 4) return { name, problem: 'unreadable' };
  if (width !== TILE || height !== TILE) return { name, problem: 'tile-size' };
  if (!resolutions.length) return { name, problem: 'scales-only' };
  for (let index = 1; index < resolutions.length; index += 1) {
    if (Math.abs(resolutions[index - 1] / resolutions[index] - 2) > 1e-6) return { name, problem: 'not-halving' };
  }
  const [minX, minY, maxX, maxY] = extent;
  const span = resolutions[0] * TILE;
  const tilesWide = Math.max(1, Math.ceil((maxX - minX) / span - 1e-9));
  const tilesHigh = Math.max(1, Math.ceil((maxY - minY) / span - 1e-9));
  const topLeft = tag(xml, 'alignTopLeft') === 'true';
  return { name, epsg, originX: minX, originY: topLeft ? maxY - tilesHigh * span : minY, tilesWide, tilesHigh, resolution: resolutions[0], maxLevel: resolutions.length - 1 };
}

const escapeXml = (value: string) => value.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

/** 중립 꼴 → GWC 격자 XML(GeoServer 에 PUT). */
export function gridSetGeoServerXml(one: BundleGridSet): string {
  const span = one.resolution * TILE;
  const resolutions = Array.from({ length: one.maxLevel + 1 }, (_, level) => `<double>${one.resolution / 2 ** level}</double>`).join('');
  return [
    `<gridSet><name>${escapeXml(one.name)}</name><srs><number>${one.epsg}</number></srs>`,
    `<extent><coords><double>${one.originX}</double><double>${one.originY}</double><double>${one.originX + one.tilesWide * span}</double><double>${one.originY + one.tilesHigh * span}</double></coords></extent>`,
    `<alignTopLeft>false</alignTopLeft><resolutions>${resolutions}</resolutions>`,
    `<metersPerUnit>${one.epsg === 4326 ? 111319.49079327358 : 1}</metersPerUnit><pixelSize>2.8E-4</pixelSize>`,
    `<tileHeight>${TILE}</tileHeight><tileWidth>${TILE}</tileWidth><yCoordinateFirst>false</yCoordinateFirst></gridSet>`,
  ].join('');
}

/** GWC 격자 목록(XML · JSON 배열) → 이름들. */
export function gridSetNames(document: unknown): string[] {
  if (Array.isArray(document)) return document.filter((one): one is string => typeof one === 'string');
  if (typeof document === 'string') return [...document.matchAll(/<name>([^<]+)<\/name>/g)].map((one) => one[1].trim());
  return [];
}

// ── 레이어별 타일 캐시 정책 ───────────────────────────────────────────────

/** 기본값(만료 0 · 한도 0)이 아니면 담는다. */
export function tileLayerFromTasteGeo(layer: string, document: unknown): BundleTileLayer | null {
  const config = (document as { GeoServerLayer?: Record<string, unknown> } | null)?.GeoServerLayer;
  if (!config) return null;
  const expire = numberOf(config.expireCache);
  const quota = numberOf((config.tastegeo as Record<string, unknown> | undefined)?.quotaBytes);
  return expire || quota ? { layer, expireSeconds: expire, quotaBytes: quota } : null;
}

export function tileLayerFromGeoServerXml(layer: string, xml: string): BundleTileLayer | null {
  const expire = numberOf(tag(xml, 'expireCache'));
  return expire ? { layer, expireSeconds: expire, quotaBytes: null } : null;
}

export const tileLayerTasteGeoDocument = (one: BundleTileLayer) => ({
  GeoServerLayer: { name: one.layer, ...(one.expireSeconds !== null ? { expireCache: one.expireSeconds } : {}), ...(one.quotaBytes !== null ? { tastegeo: { quotaBytes: one.quotaBytes } } : {}) },
});

/** GWC 레이어 XML 의 만료만 바꾼다(나머지 설정은 그대로 — GWC PUT 은 문서를 통째로 바꾼다). */
export function withGeoServerExpiry(xml: string, seconds: number): string {
  if (/<expireCache>[^<]*<\/expireCache>/.test(xml)) return xml.replace(/<expireCache>[^<]*<\/expireCache>/, `<expireCache>${seconds}</expireCache>`);
  return xml.replace(/<\/(GeoServerLayer|wmsLayer)>\s*$/, `<expireCache>${seconds}</expireCache></$1>`);
}

// ── 데이터 접근 규칙 ──────────────────────────────────────────────────────

/** GeoServer 규칙 map → 목록. workspace 를 주면 그 워크스페이스 규칙만, layers 를 주면 그 레이어 규칙만. */
export function dataRulesFromRest(document: unknown, filter: { workspace?: string; layers?: string[] } = {}): BundleDataRule[] {
  if (!document || typeof document !== 'object' || Array.isArray(document)) return [];
  const rules: BundleDataRule[] = [];
  for (const [rule, value] of Object.entries(document as Record<string, unknown>)) {
    const parts = rule.split('.');
    if (parts.length !== 3 || typeof value !== 'string') continue;
    if (filter.workspace && parts[0] !== filter.workspace) continue;
    if (filter.layers && !filter.layers.includes(`${parts[0]}:${parts[1]}`)) continue;
    rules.push({ rule, roles: value.split(',').map((one) => one.trim()).filter(Boolean).sort() });
  }
  return rules.sort((a, b) => a.rule.localeCompare(b.rule));
}

export const dataRuleDocument = (rules: BundleDataRule[]) => Object.fromEntries(rules.map((one) => [one.rule, one.roles.join(',')]));
