import { k } from '@/lib/i18n/format';
import { storeKeyOf, type StoreSettings } from '@/lib/catalog-bundle/import';
import type { BundleCoverageStore, BundleDataStore } from '@/lib/catalog-bundle/model';
import type { CompareSide } from './compare';
import type { TransferKind } from './data-upload';
import { insideDataDir } from './migration';
import type { DirectoryEntry } from './store-wizard';

// GeoServer 전환 마법사의 판정 — 저장소의 데이터 파일을 REST 로 옮길 수 있는지, PostGIS 비밀 참조 제안, 옮긴 레이어 확인.
// 브라우저에서도 쓰므로 node 모듈을 가져오지 않는다.

export type TransferFile = { kind: TransferKind; path: string };

/** 저장소의 파일을 GeoServer 의 /rest/resource 에서 받아 올릴 수 있으면 종류와 data_dir 기준 경로, 아니면 이유. */
export function transferFile(store: BundleDataStore | BundleCoverageStore): TransferFile | { reason: string } {
  const url = 'params' in store ? store.params.url ?? (store.kind === 'geopackage' ? store.params.database : undefined) : store.url;
  const kind: TransferKind | null = 'params' in store
    ? store.kind === 'shapefile' ? 'shapefile' : store.kind === 'geopackage' ? 'geopackage' : null
    : (['geotiff', 'arcgrid', 'worldimage', 'imagemosaic'] as const).find((one) => one === store.type.toLowerCase()) ?? null;
  if (!kind) return { reason: k('이 종류는 파일을 자동으로 옮기지 않습니다.') };
  if (!url || !insideDataDir(url)) return { reason: k('파일이 GeoServer 의 data_dir 밖에 있어 REST 로 받을 수 없습니다. 직접 복사하세요.') };
  const path = url.replace(/^file:/i, '').split(/[\\/]/).filter((part) => part && part !== '.').join('/');
  return path ? { kind, path } : { reason: k('파일 경로가 없습니다.') };
}

/** 여러 파일로 된 저장소 — 꼭 있어야 하는 파일과 함께 받을 파일의 확장자. 나머지 종류는 파일 하나다. */
const PARTS: Partial<Record<TransferKind, { main: string[]; extra: string[] }>> = {
  shapefile: { main: ['shp'], extra: ['shx', 'dbf', 'prj', 'cpg'] },
  arcgrid: { main: ['asc', 'arc', 'grd'], extra: ['prj'] },
  worldimage: { main: ['png', 'jpg', 'jpeg', 'tif', 'tiff'], extra: ['prj', 'wld', 'pgw', 'pngw', 'jgw', 'jpgw', 'jpegw', 'tfw', 'tifw', 'tiffw', 'meta'] },
  imagemosaic: { main: ['tif', 'tiff'], extra: ['dbf', 'properties'] },
};

/**
 * 저장소의 폴더 목록에서 받을 파일. 파일 하나로 된 종류면 null.
 * Shapefile · ImageMosaic 의 경로가 폴더면 그 안의 모든 파일, 파일이면 이름이 같은 짝만(ImageMosaic 는 색인 파일이므로 폴더 전체).
 * 색인 DB 의 비밀번호가 든 datastore.properties 는 받지 않는다.
 */
export function transferParts({ kind, path }: TransferFile, entries: DirectoryEntry[]): { directory: string; names: string[] } | null {
  const parts = PARTS[kind];
  if (!parts) return null;
  const at = path.lastIndexOf('/');
  const dot = path.lastIndexOf('.');
  const extension = dot > at ? path.slice(dot + 1).toLowerCase() : '';
  const single = kind === 'imagemosaic' ? ['shp', 'properties', 'xml', ...PARTS.worldimage!.main].includes(extension) : parts.main.includes(extension);
  const directory = single ? path.slice(0, Math.max(0, at)) : path;
  const stem = single && kind !== 'imagemosaic' ? path.slice(at + 1, dot).toLowerCase() : null;
  const wanted = (list: string[]) => entries.filter((one) => {
    const end = one.name.lastIndexOf('.');
    return !one.directory && end > 0 && list.includes(one.name.slice(end + 1).toLowerCase())
      && (stem === null || one.name.slice(0, end).toLowerCase() === stem) && one.name.toLowerCase() !== 'datastore.properties';
  }).map((one) => one.name);
  // 이미지는 이름이 같은 다른 형식(dem.png · dem.tif)이 있을 수 있어 저장소가 가리키는 파일만 받는다.
  const main = single && kind !== 'imagemosaic' ? wanted([extension]) : wanted(parts.main);
  // TIFF 가 없는 모자이크는 PNG · JPEG 조각과 그 위치 파일로 이루어진다.
  if (kind === 'imagemosaic' && !main.length) {
    const images = wanted(PARTS.worldimage!.main);
    return { directory, names: images.length ? [...images, ...wanted([...PARTS.worldimage!.extra, ...parts.extra])] : [] };
  }
  return { directory, names: main.length ? [...main, ...wanted(parts.extra)] : [] };
}

export type SecretSuggestion = { name: string; example: string; stores: string[] };

/** PostGIS 저장소를 같은 DB · 계정끼리 묶어 환경 변수 이름을 제안한다. 비밀번호는 자리 표시만 둔다. */
export function suggestSecrets(stores: BundleDataStore[], placeholder: string): { secrets: SecretSuggestion[]; settings: Record<string, StoreSettings> } {
  const secrets = new Map<string, SecretSuggestion>();
  const settings: Record<string, StoreSettings> = {};
  const used = new Set<string>();
  for (const store of stores) {
    if (store.kind !== 'postgis') continue;
    const { host = 'localhost', port = '5432', database = 'database', user = 'user' } = store.params;
    const identity = JSON.stringify([host, port, database, user]);
    let secret = secrets.get(identity);
    if (!secret) {
      const base = `TASTEGEO_PG_${database.toUpperCase().replace(/[^A-Z0-9]+/g, '_').replace(/^_+|_+$/g, '') || 'MAIN'}`;
      let name = base;
      for (let index = 2; used.has(name); index += 1) name = `${base}_${index}`;
      used.add(name);
      const address = host.includes(':') && !host.startsWith('[') ? `[${host}]` : host;
      secret = { name, example: `${name}=postgresql://${encodeURIComponent(user)}:${placeholder}@${address}:${port}/${encodeURIComponent(database)}`, stores: [] };
      secrets.set(identity, secret);
    }
    secret.stores.push(`${store.workspace}:${store.name}`);
    settings[storeKeyOf('datastore', store.workspace, store.name)] = { secretReference: secret.name };
  }
  return { secrets: [...secrets.values()], settings };
}

export type VerifyState = 'same' | 'different' | 'missing' | 'unknown';
/** 경위도 범위가 이만큼(도)까지 달라도 같은 것으로 본다 — 두 서버의 좌표 변환 · 반올림 차이. */
const BOX_TOLERANCE = 0.001;

/** 옮긴 레이어 하나를 원본과 비교한다 — 있는지 · 피처 수 · 경위도 범위. 읽지 못한 것은 같다고 하지 않는다. */
export function verifyLayer(source: CompareSide, target: CompareSide): { state: VerifyState; detail: string[] } {
  if (!target.layer) return { state: 'missing', detail: target.errors };
  if (!source.layer) return { state: 'unknown', detail: source.errors };
  const detail: string[] = [];
  const box = target.bbox;
  if (source.hits !== null && target.hits !== null && source.hits !== target.hits) detail.push(k('피처 수가 다릅니다.'));
  if (source.bbox && box && source.bbox.some((value, index) => Math.abs(value - box[index]) > BOX_TOLERANCE)) detail.push(k('경위도 범위가 다릅니다.'));
  if (detail.length) return { state: 'different', detail };
  const unread = (source.resourceKind !== 'coverage' && (source.hits === null || target.hits === null)) || !source.bbox || !box;
  return unread ? { state: 'unknown', detail: [...source.errors, ...target.errors] } : { state: 'same', detail: [] };
}
