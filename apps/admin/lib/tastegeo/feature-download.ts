// 피처 내려받기 — 레이어의 피처 전체를 WFS GetFeature 로 받아 파일로 저장한다(레이어 상세 화면).
// 형식 이름은 GeoServer 와 TASTEGEO 가 함께 받는 OUTPUTFORMAT 값을 쓴다.

import { nameText } from '@/lib/tastegeo/names';

export const FEATURE_FORMATS = [
  { key: 'geojson', label: 'GeoJSON', outputFormat: 'application/json', extension: 'geojson' },
  { key: 'csv', label: 'CSV', outputFormat: 'csv', extension: 'csv' },
  { key: 'gml', label: 'GML 3.2', outputFormat: 'application/gml+xml; version=3.2', extension: 'gml' },
  { key: 'kml', label: 'KML', outputFormat: 'application/vnd.google-earth.kml+xml', extension: 'kml' },
  { key: 'shape-zip', label: 'Shapefile (ZIP)', outputFormat: 'SHAPE-ZIP', extension: 'zip' },
  { key: 'geopackage', label: 'GeoPackage', outputFormat: 'geopackage', extension: 'gpkg' },
  { key: 'excel', label: 'Excel (xlsx)', outputFormat: 'excel2007', extension: 'xlsx' },
  { key: 'dxf', label: 'DXF', outputFormat: 'dxf', extension: 'dxf' },
  { key: 'flatgeobuf', label: 'FlatGeobuf', outputFormat: 'application/flatgeobuf', extension: 'fgb' },
  { key: 'geoparquet', label: 'GeoParquet', outputFormat: 'geoparquet', extension: 'parquet' },
] as const;

export type FeatureFormatKey = (typeof FEATURE_FORMATS)[number]['key'];

/** 고른 형식의 GetFeature 질의와, 서버가 이름을 주지 않을 때 쓸 파일 이름. 모르는 형식이면 null. */
export function featureDownload(layer: string, format: string): { query: URLSearchParams; filename: string } | null {
  const found = FEATURE_FORMATS.find((one) => one.key === format);
  if (!found) return null;
  const query = new URLSearchParams({ SERVICE: 'WFS', VERSION: '2.0.0', REQUEST: 'GetFeature', TYPENAMES: layer, OUTPUTFORMAT: found.outputFormat });
  const local = layer.split(':').pop() || 'features';
  return { query, filename: `${nameText(local)}.${found.extension}` };
}

/** 레이어 상세의 내려받기 링크 주소. */
export function featureDownloadHref(layer: string, format: FeatureFormatKey): string {
  return `/api/tastegeo/features/download?${new URLSearchParams({ layer, format })}`;
}
