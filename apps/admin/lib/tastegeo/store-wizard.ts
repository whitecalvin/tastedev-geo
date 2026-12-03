import { CATALOG_NAME, nameText } from '@/lib/tastegeo/names';
import type { ServerKind } from '@/lib/servers/kinds';
import type { ResourceId } from './resources';
import { k, kf } from '@/lib/i18n/format';

// 저장소 마법사의 규칙 — 화면(components/store-wizard.tsx)과 시험이 함께 쓴다. 브라우저에서도 쓰므로 node 모듈을 가져오지 않는다.
//
// 연결의 종류에 따라 보내는 문서 꼴이 다르다.
//   TASTEGEO : PostGIS 는 환경 변수 이름만(secretReference, 대문자 · 숫자 · _), 파일은 connectionParameters.url = file:<데이터 폴더 기준 경로>
//              (crates/tastegeo-server 의 rest_create_data_store · canonical_file_store_root · SecretReference::environment)
//   GeoServer: connectionParameters.entry 목록(@key/$) — PostGIS 는 host · port · database · user · passwd 를 그대로 넣는다.
// 게시(피처 타입 · 커버리지)는 둘 다 name · nativeName · srs.

export type StoreChoice = 'postgis' | 'geopackage' | 'shapefile' | 'geotiff';

export const STORE_CHOICES: Array<{ id: StoreChoice; label: string; description: string; raster: boolean; extensions: string[] }> = [
  { id: 'postgis', label: 'PostGIS', description: k('공간 데이터베이스의 표를 레이어로'), raster: false, extensions: [] },
  { id: 'geopackage', label: 'GeoPackage', description: k('.gpkg 파일 하나'), raster: false, extensions: ['.gpkg'] },
  { id: 'shapefile', label: 'Shapefile', description: k('.shp 파일이 든 폴더'), raster: false, extensions: ['.shp'] },
  { id: 'geotiff', label: 'GeoTIFF · COG', description: k('래스터 .tif · .tiff 파일'), raster: true, extensions: ['.tif', '.tiff'] },
];

export type PostgisInput = {
  /** TASTEGEO: server.env 의 환경 변수 이름. */
  variable: string;
  schema: string;
  exposePrimaryKeys?: boolean;
  /** GeoServer 연결일 때만. */
  host: string;
  port: string;
  database: string;
  user: string;
  password: string;
};

export type WizardInput = {
  serverKind: ServerKind;
  choice: StoreChoice;
  workspace: string;
  storeName: string;
  /** 파일 저장소 · GeoTIFF: 데이터 폴더 기준 경로(Shapefile 은 폴더, 나머지는 파일). */
  path: string;
  /** Shapefile only; empty/absent values inherit the source charset and server timezone. */
  shapefileCharset?: string;
  shapefileTimezone?: string;
  cogCredentialReference?: string;
  postgis: PostgisInput;
};

export type PublishItem = { name: string; nativeName: string; srs: string };

export const EMPTY_POSTGIS: PostgisInput = { variable: 'POSTGIS_URL', schema: 'public', host: '', port: '5432', database: '', user: '', password: '' };

const ENV_NAME = /^[A-Z_][A-Z0-9_]{0,127}$/;
const SRS = /^EPSG:\d{1,6}$/i;

/** 저장소 · 레이어 이름 — 글자 · 숫자 · _ · . · -(첫 글자는 글자나 _). GeoServer 와 TASTEGEO 모두 받는 꼴. */
export function nameProblem(value: string, what = k('이름')): string | null {
  if (!value.trim()) return kf('{0}을(를) 넣으세요.', what);
  if (!CATALOG_NAME.test(value.trim())) return kf('{0}은(는) 한글 · 영문 · 숫자 · _ · . · - 만, 첫 글자는 한글 · 영문이나 _ 로(160자까지).', what);
  return null;
}

export function srsProblem(value: string): string | null {
  return SRS.test(value.trim()) ? null : k('좌표계는 EPSG:4326 꼴로 넣으세요.');
}

/** 데이터 폴더 기준의 상대 경로만(절대 경로 · .. · 드라이브 문자 · 빈 칸 안 됨). 경로 칸은 / 로 잇는다. */
export function normalizeDataPath(value: string): string | null {
  const parts = value.trim().replace(/\\/g, '/').split('/').filter((part) => part !== '' && part !== '.');
  if (parts.length === 0 || parts.some((part) => part === '..' || /^[A-Za-z]:$/.test(part) || /[\u0000-\u001f]/.test(part))) return null;
  if (/^[A-Za-z]:/.test(value.trim()) || value.trim().startsWith('/') || value.trim().startsWith('\\')) return null;
  return parts.join('/');
}

export function fileUrl(path: string): string {
  const normalized = normalizeDataPath(path);
  if (!normalized) throw new Error(k('데이터 폴더 안의 경로가 아닙니다.'));
  return `file:${normalized}`;
}

/** 파일 이름에서 확장자를 뗀 것(게시 이름 · 저장소 이름 기본값). */
export function stem(fileName: string): string {
  const base = fileName.split('/').at(-1) ?? fileName;
  const dot = base.lastIndexOf('.');
  return dot > 0 ? base.slice(0, dot) : base;
}

/** 이름으로 쓸 수 있게 다듬는다(글자 · 숫자 외에는 _). */
export function suggestName(value: string): string {
  const cleaned = nameText(value.trim()).replace(/^[^\p{L}]+/u, '');
  return (cleaned || 'store').slice(0, 160);
}

/** 입력 단계의 문제(없으면 빈 목록). */
/** Only public target URLs enter tab drafts; authentication belongs in a server reference. */
export function publicCogUrl(value: string): string | null {
  if (!/^(?:cog:\/\/)?https:\/\//.test(value)) return null;
  try {
    const url=new URL(value.replace(/^cog:\/\//,''));
    return url.protocol==='https:' && !url.username && !url.password && !url.search && !url.hash ? value : null;
  } catch { return null; }
}

export function storeProblems(input: WizardInput): string[] {
  const problems: string[] = [];
  if (!input.workspace) problems.push(k('워크스페이스를 고르세요.'));
  const name = nameProblem(input.storeName, k('저장소 이름'));
  if (name) problems.push(name);
  if (input.choice === 'postgis') {
    if (!input.postgis.schema.trim()) problems.push(k('스키마를 넣으세요(보통 public).'));
    if (input.serverKind === 'tastegeo') {
      if (!ENV_NAME.test(input.postgis.variable.trim())) problems.push(k('환경 변수 이름은 대문자 · 숫자 · _ 로(예: POSTGIS_URL).'));
    } else {
      if (!input.postgis.host.trim()) problems.push(k('호스트를 넣으세요.'));
      if (!/^\d{1,5}$/.test(input.postgis.port.trim())) problems.push(k('포트는 숫자로(보통 5432).'));
      if (!input.postgis.database.trim()) problems.push(k('데이터베이스 이름을 넣으세요.'));
      if (!input.postgis.user.trim()) problems.push(k('계정을 넣으세요.'));
    }
  } else if (input.choice === 'geotiff' && /^(?:cog:\/\/)?https:\/\//.test(input.path)) {
    try {
      const url=new URL(input.path.replace(/^cog:\/\//,''));
      if (input.serverKind!=='tastegeo' || url.protocol!=='https:' || url.username || url.password || url.search || url.hash) problems.push(k('요청이 올바르지 않습니다.'));
    } catch { problems.push(k('요청이 올바르지 않습니다.')); }
    if (input.cogCredentialReference && !ENV_NAME.test(input.cogCredentialReference)) problems.push(k('환경 변수 이름은 대문자 · 숫자 · _ 로(예: POSTGIS_URL).'));
  } else if (!normalizeDataPath(input.path)) {
    problems.push(input.choice === 'shapefile' ? k('데이터 폴더 안의 폴더를 고르세요.') : k('데이터 폴더 안의 파일을 고르세요.'));
  }
  if (input.choice === 'shapefile') {
    const zone = input.shapefileTimezone ?? '';
    if (zone.trim().length > 128 || /[\u0000-\u001f\u007f-\u009f]/.test(zone)) problems.push(k('시간대는 제어 문자 없이 128자 이내로 넣으세요.'));
  }
  return problems;
}

export function publishProblems(items: PublishItem[]): string[] {
  const problems: string[] = [];
  const seen = new Set<string>();
  items.forEach((item, index) => {
    const label = kf('{0}번째 레이어', index + 1);
    const name = nameProblem(item.name, kf('{0} 이름', label));
    if (name) problems.push(name);
    if (!item.nativeName.trim()) problems.push(kf('{0}의 원본 이름(표 · 파일)을 넣으세요.', label));
    const srs = srsProblem(item.srs);
    if (srs) problems.push(`${label}: ${srs}`);
    if (seen.has(item.name.trim())) problems.push(kf('{0}: 이름 {1} 이(가) 겹칩니다.', label, item.name));
    seen.add(item.name.trim());
  });
  return problems;
}

type Entry = { '@key': string; $: string };
const entry = (key: string, value: string): Entry => ({ '@key': key, $: value });

/** 저장소를 만드는 요청 — 카탈로그 API(/api/tastegeo/catalog/<resource>?workspace=)에 보낼 자원과 문서. */
export function storeRequest(input: WizardInput): { resource: ResourceId; payload: Record<string, unknown> } {
  const name = input.storeName.trim();
  const workspace = { name: input.workspace };
  const decoding = input.choice === 'shapefile' ? Object.fromEntries([
    ['charset', input.shapefileCharset?.trim()], ['timezone', input.shapefileTimezone?.trim()],
  ].filter((entry): entry is [string, string] => Boolean(entry[1]))) : {};
  if (input.choice === 'geotiff') {
    if (input.serverKind==='tastegeo' && /^(?:cog:\/\/)?https:\/\//.test(input.path)) {
      return {resource:'coverage-stores',payload:{coverageStore:{name,workspace,type:'COG',url:input.path,credentialReference:input.cogCredentialReference?.trim()||undefined,cogSettings:{rangeReaderSettings:'HTTP',useCachingStream:false}}}};
    }
    return { resource: 'coverage-stores', payload: { coverageStore: { name, workspace, type: 'GeoTIFF', enabled: true, url: fileUrl(input.path) } } };
  }
  if (input.serverKind === 'tastegeo') {
    if (input.choice === 'postgis') {
      return {
        resource: 'datastores',
        payload: { dataStore: { name, workspace, type: 'PostGIS', connectionParameters: { secretReference: { string: input.postgis.variable.trim() }, schema: { string: input.postgis.schema.trim() }, exposePrimaryKeys: input.postgis.exposePrimaryKeys === true } } },
      };
    }
    return {
      resource: 'datastores',
      payload: { dataStore: { name, workspace, type: input.choice === 'shapefile' ? 'Shapefile' : 'GeoPackage', connectionParameters: { url: { string: fileUrl(input.path) }, ...Object.fromEntries(Object.entries(decoding).map(([key, string]) => [key, { string }])) } } },
    };
  }
  // GeoServer — connectionParameters.entry 꼴.
  const entries: Entry[] = input.choice === 'postgis'
    ? [
      entry('dbtype', 'postgis'), entry('host', input.postgis.host.trim()), entry('port', input.postgis.port.trim()),
      entry('database', input.postgis.database.trim()), entry('schema', input.postgis.schema.trim()),
      entry('user', input.postgis.user.trim()), entry('passwd', input.postgis.password),
      entry('Expose primary keys', String(input.postgis.exposePrimaryKeys === true)),
    ]
    : input.choice === 'geopackage'
      ? [entry('dbtype', 'geopkg'), entry('database', fileUrl(input.path))]
      : [entry('url', fileUrl(input.path))];
  for (const [key, value] of Object.entries(decoding)) entries.push(entry(key, value));
  const type = input.choice === 'postgis' ? 'PostGIS' : input.choice === 'geopackage' ? 'GeoPackage' : 'Shapefile';
  return { resource: 'datastores', payload: { dataStore: { name, workspace, type, enabled: true, connectionParameters: { entry: entries } } } };
}

/** 레이어 하나를 게시하는 요청(피처 타입 · 커버리지). */
export function publishRequest(choice: StoreChoice, item: PublishItem): { resource: ResourceId; payload: Record<string, unknown> } {
  const body = { name: item.name.trim(), nativeName: item.nativeName.trim(), srs: item.srs.trim().toUpperCase() };
  return choice === 'geotiff'
    ? { resource: 'coverages', payload: { coverage: body } }
    : { resource: 'feature-types', payload: { featureType: body } };
}

/** 게시할 레이어의 처음 목록 — Shapefile 은 폴더의 .shp 마다, GeoTIFF 는 파일 하나, 나머지는 빈 줄 하나(표 이름을 넣는다). */
export function initialPublishItems(choice: StoreChoice, path: string, shapefiles: string[]): PublishItem[] {
  if (choice === 'shapefile') return shapefiles.map((file) => ({ name: suggestName(stem(file)), nativeName: stem(file), srs: 'EPSG:4326' }));
  if (choice === 'geotiff') return [{ name: suggestName(stem(path)), nativeName: stem(path), srs: 'EPSG:4326' }];
  return [{ name: '', nativeName: '', srs: 'EPSG:4326' }];
}

export type DirectoryEntry = { name: string; directory: boolean };

/** /rest/resource/<경로>?format=json 응답에서 목록을 뽑는다(TASTEGEO 는 type, GeoServer 는 link.type 으로 폴더를 알린다). */
export function parseResourceDirectory(value: unknown): DirectoryEntry[] {
  const root = (value as { ResourceDirectory?: { children?: { child?: unknown } } } | null)?.ResourceDirectory;
  const raw = root?.children?.child;
  const children = Array.isArray(raw) ? raw : raw ? [raw] : [];
  return children
    .map((child) => child as { name?: unknown; type?: unknown; link?: { type?: unknown } })
    .filter((child): child is { name: string; type?: unknown; link?: { type?: unknown } } => typeof child.name === 'string' && child.name.length > 0)
    .map((child) => ({
      name: child.name,
      directory: child.type === 'directory' || (child.type === undefined && child.link?.type === 'application/json' && !/\.json$/i.test(child.name)),
    }))
    .sort((a, b) => Number(b.directory) - Number(a.directory) || a.name.localeCompare(b.name));
}
