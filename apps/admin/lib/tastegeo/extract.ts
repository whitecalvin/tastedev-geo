// 데이터 추출 — 서버의 WPS gs:Download 로 레이어의 피처를 영역 · 조건으로 골라 좌표계를 바꿔 파일로 받는다.
// 백그라운드 실행(storeExecuteResponse)으로 보내고, 끝나면 GetExecutionResult 로 파일을 받는다.
// 브라우저에서도 쓰므로 node 모듈을 가져오지 않는다.

import { k } from '@/lib/i18n/format';

export const EXTRACT_FORMATS = [
  { key: 'shape-zip', label: 'Shapefile (ZIP)', outputFormat: 'application/zip' },
  { key: 'geopackage', label: 'GeoPackage', outputFormat: 'application/geopackage+sqlite3' },
  { key: 'geojson', label: 'GeoJSON', outputFormat: 'application/json' },
  { key: 'excel', label: 'Excel (xlsx)', outputFormat: 'excel2007' },
  { key: 'dxf', label: 'DXF', outputFormat: 'application/dxf' },
  { key: 'flatgeobuf', label: 'FlatGeobuf', outputFormat: 'application/flatgeobuf' },
  { key: 'geoparquet', label: 'GeoParquet', outputFormat: 'application/vnd.apache.parquet' },
  { key: 'kml', label: 'KML', outputFormat: 'application/vnd.google-earth.kml+xml' },
  { key: 'csv', label: 'CSV', outputFormat: 'text/csv' },
] as const;

export type ExtractFormatKey = (typeof EXTRACT_FORMATS)[number]['key'];

/** 받을 파일의 좌표계 — 빈 값은 레이어의 좌표계 그대로. */
export const EXTRACT_CRS = ['', 'EPSG:4326', 'EPSG:3857', 'EPSG:5179', 'EPSG:5186'] as const;

export type ExtractRequest = {
  layer: string;
  format: ExtractFormatKey;
  filter?: string;
  targetCRS?: string;
  /** 지도에서 그린 영역(WKT). */
  roi?: string;
  roiCRS?: string;
};

const LAYER = /^[A-Za-z_][\w.-]{0,159}:[A-Za-z_][\w.-]{0,159}$/;
const CRS = /^EPSG:\d{4,6}$/;

/** 요청 검사 — 틀리면 까닭(한국어 원문), 맞으면 null. */
export function extractProblem(request: ExtractRequest): string | null {
  if (!LAYER.test(request.layer)) return k('레이어를 고르세요.');
  if (!EXTRACT_FORMATS.some((one) => one.key === request.format)) return k('파일 형식을 고르세요.');
  if ((request.filter ?? '').length > 4000) return k('조건이 너무 깁니다.');
  if (request.targetCRS && !CRS.test(request.targetCRS)) return k('좌표계는 EPSG:번호 꼴입니다.');
  if (request.roi && (request.roi.length > 200_000 || !/^(POLYGON|MULTIPOLYGON)\s*\(/i.test(request.roi.trim()))) return k('영역은 다각형이어야 합니다.');
  if (request.roiCRS && !CRS.test(request.roiCRS)) return k('좌표계는 EPSG:번호 꼴입니다.');
  return null;
}

const escape = (text: string) => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const literal = (id: string, value: string) => `<wps:Input><ows:Identifier>${id}</ows:Identifier><wps:Data><wps:LiteralData>${escape(value)}</wps:LiteralData></wps:Data></wps:Input>`;

/** 백그라운드로 도는 gs:Download Execute XML. */
export function extractExecuteXml(request: ExtractRequest): string {
  const format = EXTRACT_FORMATS.find((one) => one.key === request.format)!;
  let inputs = literal('layerName', request.layer) + literal('outputFormat', format.outputFormat);
  if (request.filter?.trim()) inputs += literal('filter', request.filter.trim());
  if (request.targetCRS) inputs += literal('targetCRS', request.targetCRS);
  if (request.roi?.trim()) {
    inputs += `<wps:Input><ows:Identifier>ROI</ows:Identifier><wps:Data><wps:ComplexData mimeType="application/wkt">${escape(request.roi.trim())}</wps:ComplexData></wps:Data></wps:Input>`;
    inputs += literal('roiCRS', request.roiCRS ?? 'EPSG:3857');
  }
  return '<?xml version="1.0" encoding="UTF-8"?>'
    + '<wps:Execute version="1.0.0" service="WPS" xmlns:wps="http://www.opengis.net/wps/1.0.0" xmlns:ows="http://www.opengis.net/ows/1.1" xmlns:xlink="http://www.w3.org/1999/xlink">'
    + `<ows:Identifier>gs:Download</ows:Identifier><wps:DataInputs>${inputs}</wps:DataInputs>`
    + `<wps:ResponseForm><wps:ResponseDocument storeExecuteResponse="true" status="true"><wps:Output mimeType="${escape(format.outputFormat)}"><ows:Identifier>result</ows:Identifier></wps:Output></wps:ResponseDocument></wps:ResponseForm></wps:Execute>`;
}

/** 지도 범위(웹 메르카토르 [minX, minY, maxX, maxY])의 다각형 WKT. */
export function extentWkt([minX, minY, maxX, maxY]: number[]): string {
  const round = (value: number) => Math.round(value * 100) / 100;
  const [a, b, c, d] = [minX, minY, maxX, maxY].map(round);
  return `POLYGON((${a} ${b},${c} ${b},${c} ${d},${a} ${d},${a} ${b}))`;
}
