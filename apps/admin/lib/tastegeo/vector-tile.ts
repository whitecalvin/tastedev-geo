// 벡터 타일(Mapbox Vector Tile) — 레이어 상세의 미리보기(components/vector-tile-preview.tsx)와 대리 API
// (app/api/tastegeo/vector-tile)가 함께 쓴다. 서버의 WMTS GetTile(EPSG:900913 격자)을 MVT 형식으로 부른다. node 모듈 없음.

export const MVT_FORMAT = 'application/vnd.mapbox-vector-tile';

const LAYER = /^[\p{L}\p{N}_.:@-]{1,200}$/u;

/** 레이어 캐시 설정의 형식 목록에 MVT 가 있는가(TASTEGEO 는 벡터 레이어마다 준다). */
export function hasVectorTiles(formats: string[]): boolean {
  return formats.some((format) => format.toLowerCase() === MVT_FORMAT);
}

/** 미리보기가 부를 주소 틀 — OpenLayers 가 {z} · {x} · {y} 를 채운다. */
export function vectorTileTemplate(layer: string): string {
  return `/api/tastegeo/vector-tile?layer=${encodeURIComponent(layer)}&z={z}&x={x}&y={y}`;
}

/** 대리 API 의 질의를 검사해 서버 WMTS GetTile 질의로 바꾼다. 잘못이면 null. */
export function vectorTileQuery(params: URLSearchParams): URLSearchParams | null {
  const layer = params.get('layer') ?? '';
  const [z, x, y] = ['z', 'x', 'y'].map((name) => Number(params.get(name)));
  if (!LAYER.test(layer) || ![z, x, y].every(Number.isInteger) || z < 0 || z > 30 || x < 0 || y < 0 || x >= 2 ** z || y >= 2 ** z) return null;
  return new URLSearchParams({
    SERVICE: 'WMTS', REQUEST: 'GetTile', VERSION: '1.0.0', LAYER: layer, STYLE: '', FORMAT: MVT_FORMAT,
    TILEMATRIXSET: 'EPSG:900913', TILEMATRIX: `EPSG:900913:${z}`, TILEROW: String(y), TILECOL: String(x),
  });
}
