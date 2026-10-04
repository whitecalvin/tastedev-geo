import { k } from '@/lib/i18n/format';

// 타일 격자(gridset) — TASTEGEO 의 GET · PUT · DELETE /gwc/rest/gridsets/<이름>(ADR 0596)을 화면
// (components/gridsets.tsx)에 맞게 읽고 쓴다. 기본 격자 넷(EPSG:900913 · 4326 · 5179 · 5186)은 읽기만. node 모듈 없음.

export type GridSet = {
  name: string;
  epsg: number;
  originX: number;
  originY: number;
  tilesWide: number;
  tilesHigh: number;
  /** 0단계 한 화소의 크기(좌표계 단위). 단계마다 반으로. */
  resolution: number;
  maxLevel: number;
  builtin: boolean;
};

/** 화면 입력 — 모두 글(입력 칸 그대로). */
export type GridSetInput = { name: string; epsg: string; originX: string; originY: string; tilesWide: string; tilesHigh: string; resolution: string; maxLevel: string };

/** 서버가 변환할 수 있는 좌표계(tastegeo-crs) — 고르기 칸에 보인다. */
export const GRID_CRS = [4326, 3857, 5179, 5186, 32633, 32615, 26713] as const;

const NAME = /^[A-Za-z0-9_.:-]{1,64}$/;
const BUILTIN = ['EPSG:900913', 'EPSG:4326', 'EPSG:5179', 'EPSG:5186'];

export function parseGridSetNames(value: unknown): string[] {
  return Array.isArray(value) ? value.filter((one): one is string => typeof one === 'string') : [];
}

/** {"gridSet":{…}} — 꼴이 다르면(GeoServer 의 XML 등) null. */
export function parseGridSet(value: unknown): GridSet | null {
  const grid = (value as { gridSet?: Record<string, unknown> } | null)?.gridSet;
  if (!grid || typeof grid.name !== 'string') return null;
  const number = (key: string) => (typeof grid[key] === 'number' && Number.isFinite(grid[key]) ? grid[key] as number : null);
  const fields = ['epsg', 'originX', 'originY', 'tilesWide', 'tilesHigh', 'resolution', 'maxLevel'].map(number);
  if (fields.some((one) => one === null)) return null;
  const [epsg, originX, originY, tilesWide, tilesHigh, resolution, maxLevel] = fields as number[];
  return { name: grid.name, epsg, originX, originY, tilesWide, tilesHigh, resolution, maxLevel, builtin: grid.builtin === true };
}

export const EMPTY_GRID_INPUT: GridSetInput = { name: '', epsg: '5186', originX: '', originY: '', tilesWide: '1', tilesHigh: '1', resolution: '', maxLevel: '18' };

export function gridInputOf(grid: GridSet): GridSetInput {
  return { name: grid.name, epsg: String(grid.epsg), originX: String(grid.originX), originY: String(grid.originY), tilesWide: String(grid.tilesWide), tilesHigh: String(grid.tilesHigh), resolution: String(grid.resolution), maxLevel: String(grid.maxLevel) };
}

/** 저장 전 검사 — 서버 규칙(MatrixSet::custom)과 같게. 좌표계 지원 여부는 서버가 마지막으로 본다. */
export function gridSetProblem(input: GridSetInput): string | null {
  const name = input.name.trim();
  if (!NAME.test(name)) return k('격자 이름은 영문 · 숫자 · _ . : - 로 64자까지입니다.');
  if (BUILTIN.some((one) => one.toLowerCase() === name.toLowerCase())) return k('기본 격자 이름은 쓸 수 없습니다.');
  const number = (value: string) => (value.trim() === '' ? Number.NaN : Number(value));
  if (!Number.isInteger(number(input.epsg)) || number(input.epsg) <= 0) return k('좌표계(EPSG 번호)를 고르세요.');
  if (!Number.isFinite(number(input.originX)) || !Number.isFinite(number(input.originY))) return k('원점 X · Y 를 숫자로 넣으세요.');
  for (const value of [input.tilesWide, input.tilesHigh]) {
    const tiles = number(value);
    if (!Number.isInteger(tiles) || tiles < 1 || tiles > 1024) return k('0단계 타일 수는 1~1024 로 넣으세요.');
  }
  if (!(number(input.resolution) > 0)) return k('0단계 해상도는 0보다 큰 숫자로 넣으세요.');
  const level = number(input.maxLevel);
  if (!Number.isInteger(level) || level < 0 || level > 30) return k('최대 단계는 0~30 으로 넣으세요.');
  if (Math.max(Number(input.tilesWide), Number(input.tilesHigh)) * 2 ** level > 2 ** 32 - 1) return k('최대 단계에서 타일 수가 너무 큽니다. 단계를 줄이세요.');
  return null;
}

export function gridSetBody(input: GridSetInput): Record<string, unknown> {
  return {
    gridSet: {
      name: input.name.trim(), epsg: Number(input.epsg), originX: Number(input.originX), originY: Number(input.originY),
      tilesWide: Number(input.tilesWide), tilesHigh: Number(input.tilesHigh), resolution: Number(input.resolution), maxLevel: Number(input.maxLevel),
    },
  };
}

/** 최대 단계에서 한 화소의 크기. */
export function finestResolution(grid: Pick<GridSet, 'resolution' | 'maxLevel'>): number {
  return grid.resolution / 2 ** grid.maxLevel;
}
