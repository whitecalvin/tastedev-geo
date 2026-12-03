// 타일 패키지 — 레이어의 타일을 MBTiles · PMTiles 파일로 내보내고(백그라운드), 내려받고, 서버에서 XYZ 타일로 제공한다.
// 서버 REST: /rest/tilepackages(TASTEGEO). 브라우저에서도 쓰므로 node 모듈을 가져오지 않는다.

import { k } from '@/lib/i18n/format';

export type PackageKind = 'mbtiles' | 'pmtiles';
export type PackageFormat = 'image/png' | 'image/jpeg' | 'application/vnd.mapbox-vector-tile';

export type PackageRequest = { name: string; layer: string; package: PackageKind; format: PackageFormat; zoomStart: number; zoomStop: number };

export type PackageExport = { id: number; file: string; layer: string; status: 'waiting' | 'rendering' | 'writing' | 'done' | 'failed' | 'stopped'; message: string | null; total: number; done: number; failed: number; created: string };
export type PackageFile = { file: string; name: string; package: PackageKind; size: number; modified: string | null; layer: string | null; format: string | null; minZoom: number | null; maxZoom: number | null };

const NAME = /^[\p{L}\p{N}_-]{1,64}$/u;
export const PACKAGE_FORMATS: PackageFormat[] = ['image/png', 'image/jpeg', 'application/vnd.mapbox-vector-tile'];

/** 레이어 이름에서 패키지 이름을 제안한다(로컬 이름, 쓸 수 없는 글자는 _). */
export function suggestPackageName(layer: string): string {
  return (layer.split(':').pop() ?? '').replace(/[^\p{L}\p{N}_-]+/gu, '_').replace(/^_+|_+$/g, '').slice(0, 64) || 'tiles';
}

/** 요청 검사 — 틀리면 까닭(한국어 원문), 맞으면 null. */
export function packageRequestProblem(request: PackageRequest): string | null {
  if (!NAME.test(request.name)) return k('패키지 이름은 한글 · 영문 · 숫자 · _ · - 만, 64자까지입니다.');
  if (!request.layer || request.layer.length > 320) return k('레이어를 고르세요.');
  if (request.package !== 'mbtiles' && request.package !== 'pmtiles') return k('패키지 종류를 고르세요.');
  if (!PACKAGE_FORMATS.includes(request.format)) return k('타일 형식을 고르세요.');
  if (!Number.isInteger(request.zoomStart) || !Number.isInteger(request.zoomStop) || request.zoomStart < 0 || request.zoomStop > 24 || request.zoomStart > request.zoomStop) return k('줌 범위가 올바르지 않습니다(0~24, 시작 ≤ 끝).');
  return null;
}

/** 줌 범위가 덮는 웹 메르카토르 타일 수의 위 한계(범위를 좁히지 않았을 때). */
export function worldTileCount(zoomStart: number, zoomStop: number): number {
  let total = 0;
  for (let zoom = zoomStart; zoom <= zoomStop; zoom += 1) total += 4 ** zoom;
  return total;
}

/** 패키지 파일 이름 꼴(`이름.mbtiles` · `이름.pmtiles`). */
export function validPackageFile(file: string): boolean {
  return /^[\p{L}\p{N}_-]{1,64}\.(mbtiles|pmtiles)$/u.test(file);
}

/** 서버 목록 문서를 화면 값으로. 모르는 값은 버린다. */
export function parsePackages(value: unknown): { exports: PackageExport[]; packages: PackageFile[] } {
  const body = value as { exports?: unknown; packages?: unknown } | null;
  const exports = Array.isArray(body?.exports) ? (body.exports as PackageExport[]).filter((one) => typeof one?.id === 'number' && typeof one.file === 'string') : [];
  const packages = Array.isArray(body?.packages) ? (body.packages as PackageFile[]).filter((one) => typeof one?.file === 'string' && validPackageFile(one.file)) : [];
  return { exports, packages };
}

/** 서버의 XYZ 타일 주소 꼴(서버 주소 뒤에 붙는다). */
export function xyzPath(file: PackageFile): string {
  const extension = file.format === 'image/jpeg' ? 'jpg' : file.format === 'image/png' ? 'png' : 'pbf';
  return `/tiles/${encodeURIComponent(file.name)}/{z}/{x}/{y}.${extension}`;
}

export function readableSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 ** 3) return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  return `${(bytes / 1024 ** 3).toFixed(2)} GB`;
}
