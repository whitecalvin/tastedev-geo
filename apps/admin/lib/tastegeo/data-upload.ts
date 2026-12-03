// 데이터 올리기 — Shapefile(zip) · GeoPackage · GeoParquet · GeoTIFF 파일을 서버에 올려 저장소와 레이어를 만든다.
// 서버의 GeoServer 호환 REST(PUT …/datastores/{저장소}/file.shp · file.gpkg · file.parquet, …/coveragestores/{저장소}/file.geotiff)로 보낸다. node 모듈 없음.

import { nameText } from '@/lib/tastegeo/names';

export type UploadKind = 'shapefile' | 'geopackage' | 'geoparquet' | 'geotiff';
/** 전환 마법사가 여러 파일을 zip 으로 묶어 보내는 래스터 저장소까지. */
export type TransferKind = UploadKind | 'arcgrid' | 'worldimage' | 'imagemosaic';

const REST_FILE: Record<TransferKind, string> = {
  shapefile: 'datastores/*/file.shp', geopackage: 'datastores/*/file.gpkg', geoparquet: 'datastores/*/file.parquet',
  geotiff: 'coveragestores/*/file.geotiff', arcgrid: 'coveragestores/*/file.arcgrid', worldimage: 'coveragestores/*/file.worldimage', imagemosaic: 'coveragestores/*/file.imagemosaic',
};

const NAME = /^[\p{L}\p{N}_][\p{L}\p{N}_.-]{0,159}$/u;

/** 파일 이름에서 종류를 정한다 — .zip 은 Shapefile 묶음, .gpkg 는 GeoPackage, .parquet 은 GeoParquet, .tif · .tiff 는 GeoTIFF. */
export function uploadKindOf(fileName: string): UploadKind | null {
  const lower = fileName.toLowerCase();
  if (lower.endsWith('.zip')) return 'shapefile';
  if (lower.endsWith('.gpkg')) return 'geopackage';
  if (lower.endsWith('.parquet') || lower.endsWith('.geoparquet')) return 'geoparquet';
  if (lower.endsWith('.tif') || lower.endsWith('.tiff')) return 'geotiff';
  return null;
}

/** 파일 이름에서 저장소 이름을 제안한다(확장자를 떼고, 쓸 수 없는 글자는 _). */
export function suggestStoreName(fileName: string): string {
  const stem = nameText(fileName.replace(/\.[^.]+$/, '')).replace(/_+/g, '_').replace(/^[^\p{L}\p{N}]+|_+$/gu, '');
  return (stem || 'data').slice(0, 160);
}

export function validName(name: string): boolean {
  return NAME.test(name) && !name.includes('..');
}

/** 서버 REST 경로 — 이름이 틀리면 null. */
export function uploadPath(workspace: string, store: string, kind: TransferKind): string | null {
  if (!validName(workspace) || !validName(store)) return null;
  return `/rest/workspaces/${encodeURIComponent(workspace)}/${REST_FILE[kind].replace('*', encodeURIComponent(store))}`;
}

/** 화면이 부를 대리 API 주소. */
export function uploadApiUrl(workspace: string, store: string, kind: UploadKind, publish: boolean): string {
  return `/api/tastegeo/catalog/upload?${new URLSearchParams({ workspace, store, kind, configure: publish ? 'all' : 'none' })}`;
}
