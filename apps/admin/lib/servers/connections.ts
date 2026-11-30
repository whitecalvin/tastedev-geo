import { createCipheriv, createDecipheriv, createHash, createHmac, randomBytes, randomUUID } from 'node:crypto';
import { mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, isAbsolute } from 'node:path';
import { z } from 'zod';
import {
  AUTH_MODES, DEFAULT_SERVER_ID, SERVER_KINDS,
  type ServerConnection, type ServerConnectionView, type ServerKind,
} from './kinds';
import { k, kf } from '@/lib/i18n/format';

// 서버 연결 목록 — DB 관리 도구(DBeaver · pgAdmin)의 "접속" 처럼 관리자 하나가 여러 공간정보 서버를 등록해 두고 골라 쓴다.
//   - 종류: TASTEGEO(이 제품) · GeoServer(Java 원본). REST(/rest/…) · OGC(/wms · /wfs · /wcs · /gwc/service/wmts) 경로는 같고,
//     상태 점검만 다르다(TASTEGEO 는 /health/live · /health/ready, GeoServer 는 /rest/about/version.json).
//   - 주소에 경로 앞부분을 둘 수 있다(GeoServer 의 `http://host:8080/geoserver`). 요청 경로는 그 아래로만 간다.
//   - "기본 서버" 하나는 admin.env 의 TASTEGEO_BASE_URL · TASTEGEO_AUTH_MODE … 에서 오고(설치본이 만든 이 PC 의 서버) 화면에서 고치지 않는다.
//   - 화면에서 더한 연결은 TASTEGEO_ADMIN_SERVERS_FILE(JSON)에 둔다. 비밀번호 · 토큰은 세션 비밀에서 만든 열쇠로 AES-256-GCM 암호화.
//     파일이 설정되지 않았으면 기본 서버만 쓰고 연결 더하기는 꺼진다.


export * from './kinds';
export const MAX_SERVERS = 50;

export function executionConnection(connection: ServerConnection) {
  const { targetVersion: _target, revision: _revision, ...identity } = connection;
  void _target; void _revision;
  if (connection.generation) { const { name: _name, timeoutMs: _timeout, ...target } = identity; void _name; void _timeout; return target; }
  return identity;
}
function targetFields(connection: Pick<ServerConnection, 'kind' | 'baseUrl' | 'authMode' | 'username' | 'secret'>) {
  return [connection.kind, connection.baseUrl, connection.authMode, connection.authMode === 'basic' ? connection.username : '', connection.authMode === 'none' ? '' : connection.secret];
}
function versioned(connection: ServerConnection, secret: string): ServerConnection {
  const sign = (value: unknown) => createHmac('sha256', secret).update(JSON.stringify(value)).digest('hex');
  const targetVersion = sign([connection.id, connection.generation ?? 'legacy', targetFields(connection)]);
  return { ...connection, targetVersion, revision: sign([targetVersion, connection.name, connection.timeoutMs]) };
}
export class ConnectionConflict extends Error {
  constructor(public status: number, public code: string, message: string) { super(message); }
}

/** A blank field may retain a hidden credential only for its original destination. */
export function connectionInputSecret(input: z.infer<typeof connectionInputSchema>, saved?: ServerConnection): string {
  if (input.authMode === 'none') return '';
  if (input.secret !== '' || !saved || input.authMode !== saved.authMode) return input.secret;
  if (saved.secret && (
    normalizeBaseUrl(input.baseUrl) !== normalizeBaseUrl(saved.baseUrl)
    || input.kind !== saved.kind
    || (input.authMode === 'basic' && input.username !== saved.username)
  )) {
    throw new ConnectionConflict(400, 'CONNECTION_CREDENTIAL_REENTRY_REQUIRED', k('연결 대상이 바뀌었습니다. 비밀번호 또는 토큰을 다시 입력하세요.'));
  }
  return saved.secret;
}

export function toView(connection: ServerConnection): ServerConnectionView {
  let baseUrl = '—';
  try {
    const url = new URL(connection.baseUrl);
    if (url.protocol === 'http:' || url.protocol === 'https:') baseUrl = `${url.origin}${url.pathname.replace(/\/+$/, '')}`;
  } catch { /* Never echo a malformed credential-bearing address. */ }
  return { id: connection.id, name: connection.name, kind: connection.kind, baseUrl,
    authMode: connection.authMode, username: connection.username, timeoutMs: connection.timeoutMs,
    targetVersion: connection.targetVersion, revision: connection.revision,
    builtin: connection.builtin, ...(connection.overridden ? { overridden: true } : {}), hasSecret: connection.secret.length > 0 };
}

const baseUrlSchema = z.string().trim().max(2_048).superRefine((value, context) => {
  let url: URL;
  try { url = new URL(value); } catch { context.addIssue({ code: 'custom', message: k('주소가 올바르지 않습니다(예: http://127.0.0.1:8081, http://host:8080/geoserver).') }); return; }
  if (url.protocol !== 'http:' && url.protocol !== 'https:') context.addIssue({ code: 'custom', message: k('http 또는 https 주소만 쓸 수 있습니다.') });
  if (url.username || url.password) context.addIssue({ code: 'custom', message: k('주소에 계정을 넣지 마세요. 인증 칸을 쓰세요.') });
  if (url.search || url.hash) context.addIssue({ code: 'custom', message: k('주소에 ? · # 를 넣지 마세요.') });
});

/** 화면 서식(더하기 · 수정). secret 이 빈 값이면 수정할 때 앞의 값을 그대로 둔다. */
export const connectionInputSchema = z.object({
  name: z.string().trim().min(1, k('이름이 필요합니다.')).max(80),
  kind: z.enum(SERVER_KINDS),
  baseUrl: baseUrlSchema,
  authMode: z.enum(AUTH_MODES),
  username: z.string().trim().max(160).default(''),
  secret: z.string().max(4_096).default(''),
  timeoutMs: z.coerce.number().int().min(500).max(120_000).default(10_000),
});
export type ConnectionInput = z.infer<typeof connectionInputSchema>;

/** 끝의 `/` 를 뗀 주소(경로 앞부분은 둔다). */
export function normalizeBaseUrl(value: string): string {
  const url = new URL(value.trim());
  const path = url.pathname.replace(/\/+$/, '');
  return `${url.origin}${path}`;
}

/** 연결 아래의 주소 — 요청 경로는 루트 상대(`/rest/…`)여야 하고, 결과가 연결의 경로 앞부분 밖으로 나가면 안 된다. */
export function buildServerUrl(connection: Pick<ServerConnection, 'baseUrl'>, path: string, query?: URLSearchParams): URL {
  if (!path.startsWith('/') || path.startsWith('//') || /(^|\/)\.\.?(\/|$)/.test(path) || path.includes('\\')) {
    throw new Error('Server path must be a clean root-relative path');
  }
  const base = new URL(connection.baseUrl);
  const prefix = base.pathname.replace(/\/+$/, '');
  const url = new URL(`${base.origin}${prefix}${path}`);
  if (url.origin !== base.origin || !url.pathname.startsWith(`${prefix}/`)) throw new Error('Server URL escaped the connection');
  if (query) url.search = query.toString();
  return url;
}

/** 종류별 상태 점검 경로. 살아 있음 · 준비됨. */
export function healthPaths(kind: ServerKind): { live: string; ready: string } {
  return kind === 'geoserver'
    ? { live: '/rest/about/version.json', ready: '/rest/about/version.json' }
    : { live: '/health/live', ready: '/health/ready' };
}

/** Prometheus 지표를 내는지(TASTEGEO 만). */
export function hasMetrics(kind: ServerKind): boolean {
  return kind === 'tastegeo';
}

// ───────────────────────────── 기본 서버(admin.env) ─────────────────────────────

const defaultEnvironmentSchema = z.object({
  TASTEGEO_BASE_URL: z.string().url().default('http://127.0.0.1:8080'),
  TASTEGEO_SERVER_KIND: z.enum(SERVER_KINDS).default('tastegeo'),
  TASTEGEO_SERVER_NAME: z.string().trim().min(1).max(80).default(k('기본 서버')),
  TASTEGEO_AUTH_MODE: z.enum(AUTH_MODES).default('basic'),
  TASTEGEO_USERNAME: z.string().default('admin'),
  TASTEGEO_PASSWORD: z.string().default(''),
  TASTEGEO_BEARER_TOKEN: z.string().default(''),
  TASTEGEO_REQUEST_TIMEOUT_MS: z.coerce.number().int().min(500).max(120_000).default(10_000),
});

export function defaultConnection(environment: NodeJS.ProcessEnv = process.env): ServerConnection {
  const value = defaultEnvironmentSchema.parse(environment);
  return {
    id: DEFAULT_SERVER_ID,
    name: value.TASTEGEO_SERVER_NAME,
    kind: value.TASTEGEO_SERVER_KIND,
    baseUrl: normalizeBaseUrl(value.TASTEGEO_BASE_URL),
    authMode: value.TASTEGEO_AUTH_MODE,
    username: value.TASTEGEO_AUTH_MODE === 'basic' ? value.TASTEGEO_USERNAME : '',
    secret: value.TASTEGEO_AUTH_MODE === 'bearer' ? value.TASTEGEO_BEARER_TOKEN : value.TASTEGEO_AUTH_MODE === 'basic' ? value.TASTEGEO_PASSWORD : '',
    timeoutMs: value.TASTEGEO_REQUEST_TIMEOUT_MS,
    builtin: true,
  };
}

// ───────────────────────────── 저장 파일 ─────────────────────────────

const storedServerSchema = z.object({
  id: z.string().regex(/^[0-9a-f-]{36}$/),
  name: z.string(),
  kind: z.enum(SERVER_KINDS),
  baseUrl: z.string(),
  authMode: z.enum(AUTH_MODES),
  username: z.string(),
  secret: z.string(),
  timeoutMs: z.number().int(),
  generation: z.string().uuid().optional(),
});

const storedSchema = z.object({
  version: z.literal(1),
  servers: z.array(storedServerSchema).max(MAX_SERVERS),
  /** 화면에서 수정한 기본 서버 — 있으면 admin.env 값 대신 쓴다(되돌리면 지운다). */
  defaultOverride: storedServerSchema.omit({ id: true }).optional(),
});
type StoredFile = z.infer<typeof storedSchema>;

function keyFrom(sessionSecret: string): Buffer {
  return createHash('sha256').update(`tastegeo-admin-servers\u0000${sessionSecret}`, 'utf8').digest();
}

export function sealSecret(value: string, sessionSecret: string): string {
  if (!value) return '';
  const iv = randomBytes(12);
  const cipher = createCipheriv('aes-256-gcm', keyFrom(sessionSecret), iv);
  const data = Buffer.concat([cipher.update(value, 'utf8'), cipher.final()]);
  return ['v1', iv.toString('base64url'), data.toString('base64url'), cipher.getAuthTag().toString('base64url')].join('.');
}

/** An unreadable credential must never downgrade an authenticated connection to anonymous. */
export function openSecret(sealed: string, sessionSecret: string): string {
  if (!sealed) return '';
  const unavailable = () => new ConnectionConflict(503, 'CONNECTION_SECRET_UNAVAILABLE', k('연결 인증 정보를 확인할 수 없습니다. 요청을 중단했습니다. 운영자가 세션 비밀 설정과 연결 파일을 확인하세요.'));
  const [version, rawIv, rawData, rawTag, ...rest] = sealed.split('.');
  if (version !== 'v1' || rest.length || !rawIv || !rawData || !rawTag) throw unavailable();
  try {
    const decipher = createDecipheriv('aes-256-gcm', keyFrom(sessionSecret), Buffer.from(rawIv, 'base64url'));
    decipher.setAuthTag(Buffer.from(rawTag, 'base64url'));
    return Buffer.concat([decipher.update(Buffer.from(rawData, 'base64url')), decipher.final()]).toString('utf8');
  } catch {
    throw unavailable();
  }
}

function readStored(path: string | undefined): StoredFile {
  if (!path) return { version: 1, servers: [] };
  try {
    return storedSchema.parse(JSON.parse(readFileSync(path, 'utf8')));
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'ENOENT') return { version: 1, servers: [] };
    throw new ConnectionConflict(503, 'CONNECTION_STORE_INVALID', k('연결 설정 파일을 확인할 수 없습니다. 기존 파일을 보존했습니다. 운영자가 확인해야 합니다.'));
  }
}

function writeStored(path: string, value: StoredFile): void {
  if (!isAbsolute(path)) throw new Error('TASTEGEO_ADMIN_SERVERS_FILE must be an absolute path.');
  mkdirSync(dirname(path), { recursive: true, mode: 0o700 });
  const temporary = `${path}.${process.pid}.${Date.now()}.tmp`;
  try {
    writeFileSync(temporary, `${JSON.stringify(value, null, 2)}\n`, { encoding: 'utf8', mode: 0o600, flag: 'wx' });
    renameSync(temporary, path);
  } catch (error) {
    rmSync(temporary, { force: true });
    throw error;
  }
}

export type ServerStore = {
  /** 연결을 더할 수 있는지(TASTEGEO_ADMIN_SERVERS_FILE 이 있는지). */
  editable: boolean;
  list(): ServerConnection[];
  get(id: string): ServerConnection | undefined;
  add(input: ConnectionInput): ServerConnection;
  update(id: string, input: ConnectionInput, expected?: string): ServerConnection;
  /** Compatibility entry point; built-in mutations are refused. */
  resetDefault(): ServerConnection;
  /** 붙여넣기 — 같은 설정(비밀 값 포함)으로 새 연결을 만든다. 이름은 「<이름> 사본」(겹치면 사본 2 …). */
  copy(id: string): ServerConnection;
  remove(id: string, expected?: string): void;
};

/** 기본 서버 + 저장된 연결. 파일은 부를 때마다 읽는다(여러 탭 · 여러 프로세스가 고쳐도 맞게). */
export function serverStore(options: { path: string | undefined; sessionSecret: string; environment?: NodeJS.ProcessEnv }): ServerStore {
  const { path, sessionSecret } = options;
  // 기본 서버 = admin.env 값, 화면에서 수정했으면 그 값(연결 파일의 defaultOverride, 비밀 값은 봉인).
  const builtin = (): ServerConnection => {
    const base = defaultConnection(options.environment);
    const override = path ? readStored(path).defaultOverride : undefined;
    if (!override) return versioned(base, sessionSecret);
    return versioned({ ...base, ...override, secret: openSecret(override.secret, sessionSecret), builtin: true, overridden: true }, sessionSecret);
  };
  const open = (stored: StoredFile['servers'][number]): ServerConnection => versioned({
    ...stored, secret: openSecret(stored.secret, sessionSecret), builtin: false,
  }, sessionSecret);
  const requireEditable = (): string => {
    if (!path) throw new ServerStoreError(k('이 설치는 서버 연결을 저장할 곳이 없습니다(TASTEGEO_ADMIN_SERVERS_FILE). 설치 스크립트를 다시 실행하세요.'));
    return path;
  };
  // 이름은 겹치지 않게(기본 서버 이름 포함, 대소문자 무시). 주소는 겹쳐도 된다 — 같은 서버에 다른 계정으로 붙는 연결(복사해 고친 것 등).
  const sameName = (servers: StoredFile['servers'], name: string, except?: string) => {
    const wanted = name.trim().toLowerCase();
    return builtin().name.trim().toLowerCase() === wanted || servers.some((one) => one.id !== except && one.name.trim().toLowerCase() === wanted);
  };
  return {
    editable: Boolean(path),
    list: () => [builtin(), ...readStored(path).servers.map(open)],
    get: (id) => (id === DEFAULT_SERVER_ID ? builtin() : readStored(path).servers.map(open).find((one) => one.id === id)),
    add(input) {
      const file = requireEditable();
      const stored = readStored(file);
      if (stored.servers.length >= MAX_SERVERS) throw new ServerStoreError(kf('연결은 {0}개까지 둘 수 있습니다.', MAX_SERVERS));
      const baseUrl = normalizeBaseUrl(input.baseUrl);
      if (sameName(stored.servers, input.name)) throw new ServerStoreError(k('같은 이름의 연결이 이미 있습니다.'));
      const next = {
        id: randomUUID(), generation: randomUUID(), name: input.name, kind: input.kind, baseUrl, authMode: input.authMode,
        username: input.authMode === 'basic' ? input.username : '',
        secret: input.authMode === 'none' ? '' : sealSecret(input.secret, sessionSecret),
        timeoutMs: input.timeoutMs,
      };
      writeStored(file, { ...stored, version: 1, servers: [...stored.servers, next] });
      return open(next);
    },
    update(id, input, expected) {
      const file = requireEditable();
      const stored = readStored(file);
      if (id === DEFAULT_SERVER_ID) throw new ServerStoreError(k('기본 연결은 화면에서 수정할 수 없습니다. 운영자 설정을 사용하세요.'));
      const index = stored.servers.findIndex((one) => one.id === id);
      if (index < 0) throw new ServerStoreError(k('그 연결이 없습니다.'));
      const before = stored.servers[index];
      if (expected !== undefined && expected !== open(before).revision) throw new ConnectionConflict(409, 'CONNECTION_EDIT_CONFLICT', k('다른 창에서 연결 설정을 변경했습니다. 입력을 보존하고 현재 설정을 다시 확인하세요.'));
      const baseUrl = normalizeBaseUrl(input.baseUrl);
      if (sameName(stored.servers, input.name, id)) throw new ServerStoreError(k('같은 이름의 연결이 이미 있습니다.'));
      const previous = open(before);
      const secret = connectionInputSecret(input, previous);
      const next = {
        ...before, name: input.name, kind: input.kind, baseUrl, authMode: input.authMode,
        username: input.authMode === 'basic' ? input.username : '',
        secret: input.authMode === 'none' ? '' : secret === previous.secret ? before.secret : sealSecret(secret, sessionSecret),
        timeoutMs: input.timeoutMs,
      };
      const servers = [...stored.servers];
      if (JSON.stringify(targetFields(open(before))) !== JSON.stringify(targetFields({ ...next, secret: openSecret(next.secret, sessionSecret) }))) next.generation = randomUUID();
      servers[index] = next;
      writeStored(file, { ...stored, version: 1, servers });
      return open(next);
    },
    resetDefault() {
      throw new ServerStoreError(k('기본 연결은 화면에서 되돌릴 수 없습니다. 운영자 설정을 사용하세요.'));
    },
    copy(id) {
      const file = requireEditable();
      const stored = readStored(file);
      if (stored.servers.length >= MAX_SERVERS) throw new ServerStoreError(kf('연결은 {0}개까지 둘 수 있습니다.', MAX_SERVERS));
      const source = id === DEFAULT_SERVER_ID ? undefined : stored.servers.find((one) => one.id === id);
      const base = id === DEFAULT_SERVER_ID ? builtin() : source ? open(source) : undefined;
      if (!base) throw new ServerStoreError(k('그 연결이 없습니다.'));
      let name = kf('{0} 사본', base.name).slice(0, 80);
      for (let index = 2; sameName(stored.servers, name); index += 1) name = kf('{0} 사본 {1}', base.name, index).slice(0, 80);
      const next = {
        id: randomUUID(), generation: randomUUID(), name, kind: base.kind, baseUrl: base.baseUrl, authMode: base.authMode, username: base.username,
        // 저장된 연결은 봉인된 값을 그대로 옮기고, 기본 서버(admin.env 원문)는 여기서 봉인한다.
        secret: source ? source.secret : base.authMode === 'none' || !base.secret ? '' : sealSecret(base.secret, sessionSecret),
        timeoutMs: base.timeoutMs,
      };
      writeStored(file, { ...stored, version: 1, servers: [...stored.servers, next] });
      return open(next);
    },
    remove(id, expected) {
      const file = requireEditable();
      if (id === DEFAULT_SERVER_ID) throw new ServerStoreError(k('기본 서버는 지울 수 없습니다.'));
      const stored = readStored(file);
      const current = stored.servers.find(one => one.id === id);
      if (!current) throw new ServerStoreError(k('그 연결이 없습니다.'));
      if (expected !== undefined && expected !== open(current).revision) throw new ConnectionConflict(409, 'CONNECTION_EDIT_CONFLICT', k('다른 창에서 연결 설정을 변경했습니다. 현재 설정을 다시 확인하세요.'));
      writeStored(file, { ...stored, version: 1, servers: stored.servers.filter((one) => one.id !== id) });
    },
  };
}

export class ServerStoreError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'ServerStoreError';
  }
}
