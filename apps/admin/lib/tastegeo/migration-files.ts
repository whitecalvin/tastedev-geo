import { k } from '@/lib/i18n/format';
import { storeKeyOf, type StoreSettings } from '@/lib/catalog-bundle/import';
import type { BundleCoverageStore, BundleDataStore } from '@/lib/catalog-bundle/model';
import type { CompareSide } from './compare';
import type { UploadKind } from './data-upload';
import { insideDataDir } from './migration';
import type { DirectoryEntry } from './store-wizard';

// GeoServer 전환 마법사의 판정 — 저장소의 데이터 파일을 REST 로 옮길 수 있는지, PostGIS 비밀 참조 제안, 옮긴 레이어 확인.
// 브라우저에서도 쓰므로 node 모듈을 가져오지 않는다.

export type TransferFile = { kind: UploadKind; path: string };

/** 저장소의 파일을 GeoServer 의 /rest/resource 에서 받아 올릴 수 있으면 종류와 data_dir 기준 경로, 아니면 이유. */
export function transferFile(store: BundleDataStore | BundleCoverageStore): TransferFile | { reason: string } {
  const url = 'params' in store ? store.params.url ?? (store.kind === 'geopackage' ? store.params.database : undefined) : store.url;
  const kind: UploadKind | null = 'params' in store
    ? store.kind === 'shapefile' ? 'shapefile' : store.kind === 'geopackage' ? 'geopackage' : null
    : store.type.toLowerCase() === 'geotiff' ? 'geotiff' : null;
  if (!kind) return { reason: k('이 종류는 파일을 자동으로 옮기지 않습니다.') };
  if (!url || !insideDataDir(url)) return { reason: k('파일이 GeoServer 의 data_dir 밖에 있어 REST 로 받을 수 없습니다. 직접 복사하세요.') };
  const path = url.replace(/^file:/i, '').split(/[\\/]/).filter((part) => part && part !== '.').join('/');
  return path ? { kind, path } : { reason: k('파일 경로가 없습니다.') };
}

const PARTS = new Set(['shp', 'shx', 'dbf', 'prj', 'cpg']);

/** Shapefile 저장소의 폴더 목록에서 받을 파일 — path 가 .shp 면 그 파일의 짝만, 폴더면 모든 Shapefile. */
export function shapefileParts(path: string, entries: DirectoryEntry[]): { directory: string; names: string[] } {
  const single = /\.shp$/i.test(path);
  const at = path.lastIndexOf('/');
  const directory = single ? path.slice(0, Math.max(0, at)) : path;
  const stem = single ? path.slice(at + 1).replace(/\.shp$/i, '').toLowerCase() : null;
  const names = entries.filter((one) => {
    const dot = one.name.lastIndexOf('.');
    return !one.directory && dot > 0 && PARTS.has(one.name.slice(dot + 1).toLowerCase()) && (stem === null || one.name.slice(0, dot).toLowerCase() === stem);
  }).map((one) => one.name);
  return { directory, names };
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
