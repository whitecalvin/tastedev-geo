import type { ServerConnection } from '@/lib/servers/connections';
import { tasteGeoRequest } from './client';
import { parseFeatureSchema, type FeatureSchema } from './feature-edit';

export const LAYER_NAME = /^[A-Za-z_][\w.-]{0,159}:[A-Za-z_][\w.-]{0,159}$/;

/** 레이어의 편집 스키마 — 고른 연결의 DescribeFeatureType(WFS 2.0.0, XSD)을 읽는다. 못 읽으면 서버의 까닭. */
export async function fetchFeatureSchema(layer: string, connection?: ServerConnection): Promise<{ schema: FeatureSchema } | { status: number; message: string }> {
  const query = new URLSearchParams({ SERVICE: 'WFS', VERSION: '2.0.0', REQUEST: 'DescribeFeatureType', TYPENAMES: layer });
  const response = await tasteGeoRequest('/wfs', { headers: { accept: 'application/xml' } }, query, connection);
  const text = await response.text();
  const schema = response.ok ? parseFeatureSchema(text, layer) : null;
  if (schema) return { schema };
  const exception = text.match(/<(?:\w+:)?ExceptionText[^>]*>([\s\S]*?)<\//)?.[1];
  return { status: response.ok ? 502 : response.status, message: (exception ?? text).replace(/\s+/g, ' ').trim().slice(0, 300) || `HTTP ${response.status}` };
}
