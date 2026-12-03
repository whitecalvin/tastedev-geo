import { Readable } from 'node:stream';
import { getAdminSession } from '@/lib/auth/session';
import { apiErrorResponse, auditRequest, bounded, requireApiUser } from '@/lib/tastegeo/auth';
import { coverageStoreFromRest, dataStoreFromRest } from '@/lib/catalog-bundle/model';
import { charsetFor } from '@/lib/catalog-bundle/import';
import { storedZip } from '@/lib/http/stored-zip';
import { translatorFor } from '@/lib/i18n/server';
import { connectionById } from '@/lib/servers/compare-server';
import { normalizeClientError, tasteGeoJson, tasteGeoRequest } from '@/lib/tastegeo/client';
import { uploadPath } from '@/lib/tastegeo/data-upload';
import { transferFile, transferParts } from '@/lib/tastegeo/migration-files';
import { parseResourceDirectory } from '@/lib/tastegeo/store-wizard';

export const dynamic = 'force-dynamic';

const resource = (path: string) => `/rest/resource/${path.split('/').map(encodeURIComponent).join('/')}`;

// GeoServer 전환 — 저장소의 데이터 파일을 GeoServer 의 /rest/resource 에서 받는 대로 TASTEGEO 올리기(configure=none)로 보내 저장소를 만든다.
// 본문 {server, target, targetVersion, category, workspace, store}. 경로는 받지 않고 저장소 문서에서 정한다. 편집자 이상(POST).
// 답은 줄마다 JSON 하나 — 진행({bytes}, 1초마다)과 마지막 결과({done: true} 나 {error}). 오래 걸려도 연결이 끊기지 않고 진행량을 보일 수 있다.
export const POST = bounded(async (request: Request) => {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  const problem = (status: number, code: string, message: string) => Response.json({ status, code, message, details: [] }, { status });
  const body = await request.json().catch(() => null) as { server?: unknown; target?: unknown; targetVersion?: unknown; category?: unknown; workspace?: unknown; store?: unknown } | null;
  const connection = connectionById(typeof body?.server === 'string' ? body.server : null);
  const target = connectionById(typeof body?.target === 'string' ? body.target : null);
  if (!connection || !target) return problem(404, 'NO_SERVER', t('연결을 찾지 못했습니다.'));
  if (connection.kind !== 'geoserver') return problem(400, 'NOT_GEOSERVER', t('GeoServer 연결만 점검합니다.'));
  if (target.kind !== 'tastegeo') return problem(400, 'NOT_TASTEGEO', t('대상은 TASTEGEO 연결이어야 합니다.'));
  const version = typeof body?.targetVersion === 'string' ? body.targetVersion : '';
  const { category, workspace, store } = body ?? {};
  const invalid = () => problem(400, 'INVALID_STORE', t('TASTEGEO 로 파일을 옮길 저장소 이름에는 한글 · 영문 · 숫자 · _ · - · . 만 쓸 수 있습니다.'));
  if ((category !== 'datastore' && category !== 'coveragestore') || typeof workspace !== 'string' || typeof store !== 'string') return invalid();

  const cancel = new AbortController();
  const signal = AbortSignal.any([request.signal, cancel.signal]);
  let sent = 0;
  async function* download(path: string): AsyncGenerator<Uint8Array> {
    const response = await tasteGeoRequest(resource(path), { signal, headers: { accept: '*/*' } }, undefined, connection!, 'stream', {});
    for await (const chunk of (response.body ?? []) as unknown as AsyncIterable<Uint8Array>) { sent += chunk.byteLength; yield chunk; }
  }

  let upload: string;
  let source: AsyncIterable<Uint8Array>;
  let charset: string | undefined;
  try {
    const document = await tasteGeoJson<unknown>(`/rest/workspaces/${encodeURIComponent(workspace)}/${category}s/${encodeURIComponent(store)}.json`, undefined, undefined, connection);
    const found = category === 'datastore' ? dataStoreFromRest(workspace, document) : coverageStoreFromRest(workspace, document);
    if (!found) return problem(502, 'INVALID_STORE_DOCUMENT', t('저장소 정보를 읽지 못했습니다.'));
    const file = transferFile(found);
    if ('reason' in file) return problem(409, 'NOT_TRANSFERABLE', t(file.reason));
    const path = uploadPath(workspace, store, file.kind);
    if (!path) return invalid();
    upload = path;
    charset = 'params' in found ? charsetFor(found, 'tastegeo') : undefined;
    const directory = transferParts(file, [])?.directory;
    if (directory === undefined) source = download(file.path);
    else {
      const listing = await tasteGeoJson<unknown>(directory ? resource(directory) : '/rest/resource', undefined, new URLSearchParams({ format: 'json' }), connection);
      const names = transferParts(file, parseResourceDirectory(listing))?.names ?? [];
      if (!names.length) return problem(404, 'NO_FILE', t('저장소 폴더에서 데이터 파일을 찾지 못했습니다.'));
      source = storedZip(names.map((name) => ({ name, data: download(directory ? `${directory}/${name}` : name) })));
    }
  } catch (error) { return apiErrorResponse(error); }

  const user = await getAdminSession().catch(() => null);
  const run = async (): Promise<{ done: true } | { error: string }> => {
    let failure: unknown;
    const bytes = async function* () { try { yield* source; } catch (error) { failure = error; throw error; } };
    try {
      await tasteGeoRequest(upload, {
        method: 'PUT', signal, headers: { 'content-type': 'application/octet-stream', accept: 'application/json' },
        body: Readable.toWeb(Readable.from(bytes())),
        // 본문을 흘려보내는 요청(Node fetch 가 요구한다).
        duplex: 'half',
        // GeoServer 에서 저장소에 정해 둔 문자 집합은 파일에 없으므로 함께 보낸다.
      } as unknown as RequestInit, new URLSearchParams({ configure: 'none', ...(charset ? { charset } : {}) }), target, 'document', { version });
      auditRequest(request, user, 201, `transfer ${workspace}:${store} ${sent} bytes`);
      return { done: true };
    } catch (caught) {
      // 원본에서 받다 실패하면 올리기도 끊긴다 — 먼저 생긴 원인을 알린다.
      const error = failure ?? caught;
      const { status, message } = error instanceof RangeError ? { status: 413, message: t('묶어 보낼 파일이 4 GiB 를 넘습니다. data_dir 를 서버에 직접 복사해 옮기세요.') } : normalizeClientError(error);
      auditRequest(request, user, status, `transfer ${workspace}:${store} ${sent} bytes`);
      return { error: message };
    }
  };
  const encoder = new TextEncoder();
  let timer: ReturnType<typeof setInterval> | undefined;
  const stream = new ReadableStream<Uint8Array>({
    async start(controller) {
      const line = (value: unknown) => { try { controller.enqueue(encoder.encode(`${JSON.stringify(value)}\n`)); } catch { /* 받는 쪽이 닫았다 */ } };
      timer = setInterval(() => line({ bytes: sent }), 1_000);
      const result = await run();
      clearInterval(timer);
      line(result);
      try { controller.close(); } catch { /* 이미 닫혔다 */ }
    },
    cancel() { clearInterval(timer); cancel.abort(); },
  });
  return new Response(stream, { headers: { 'content-type': 'application/x-ndjson', 'cache-control': 'no-store', 'x-accel-buffering': 'no' } });
});
