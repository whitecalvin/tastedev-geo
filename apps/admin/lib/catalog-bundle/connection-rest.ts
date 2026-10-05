import 'server-only';
import type { ServerConnection } from '@/lib/servers/connections';
import { TasteGeoClientError, tasteGeoRequest } from '@/lib/tastegeo/client';
import type { RestReader } from './export';
import type { UndoTarget } from './snapshot';

// 고른 연결(GeoServer · TASTEGEO)에 묶음 읽기 · 쓰기를 보내는 길 — 내보내기 · 가져오기 · 되돌리기 API 가 함께 쓴다.

export function readerFor(connection: ServerConnection): RestReader {
  return {
    json: async (path) => { const text = await (await tasteGeoRequest(path, { headers: { accept: 'application/json' } }, undefined, connection)).text(); return text.trim() ? JSON.parse(text) : null; },
    text: async (path) => (await tasteGeoRequest(path, { headers: { accept: 'application/vnd.ogc.sld+xml, application/xml' } }, undefined, connection)).text(),
  };
}

async function send(connection: ServerConnection, method: string, path: string, body?: string, contentType?: string) {
  try {
    const response = await tasteGeoRequest(path, { method, body, headers: { ...(contentType ? { 'content-type': contentType } : {}), accept: 'application/json' } }, undefined, connection);
    return { ok: true, status: response.status, message: '' };
  } catch (error) {
    if (error instanceof TasteGeoClientError) return { ok: false, status: error.body.status, message: error.body.message };
    throw error;
  }
}

export function targetFor(connection: ServerConnection): UndoTarget {
  return {
    exists: async (path) => {
      try { await tasteGeoRequest(path, { headers: { accept: 'application/json' } }, undefined, connection); return true; }
      catch (error) { if (error instanceof TasteGeoClientError && error.body.status === 404) return false; throw error; }
    },
    read: async (path) => {
      try { return await (await tasteGeoRequest(path, { headers: { accept: 'application/json, application/xml' } }, undefined, connection)).text(); }
      catch (error) { if (error instanceof TasteGeoClientError && error.body.status === 404) return null; throw error; }
    },
    send: (method, path, body, contentType) => send(connection, method, path, body, contentType),
    remove: (path) => send(connection, 'DELETE', path),
  };
}
