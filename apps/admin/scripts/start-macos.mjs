// macOS 앱(TASTEGEO.app)의 시작 스크립트 — tastegeo-server 가 설정 없이 앱 안에서 열리면 동봉 Node.js 로 부른다.
//   node start-macos.mjs <tastegeo-server 실행 파일>
// 처음이면 ~/Library/Application Support/TASTEGEO 에 폴더 · 설정 · 비밀 값을 만들고(이미 있는 파일은 건드리지 않는다),
// 서버와 관리 콘솔을 함께 켠 뒤 브라우저를 연다. 내용은 packaging/linux/init-tastegeo-config.sh 와 같다.
import { spawn, spawnSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { cpSync, existsSync, linkSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseEnv } from 'node:util';

const token = (bytes) => randomBytes(bytes).toString('base64url');

// 다 쓴 임시 파일만 제 이름으로 연결한다. 중간에 끊겨도 반쪽 설정이 남지 않고, 이미 있는 파일은 덮어쓰지 않는다.
function writeOnce(path, content) {
  if (existsSync(path)) return;
  const temporary = `${path}.new.${process.pid}`;
  writeFileSync(temporary, content, { mode: 0o600 });
  try {
    linkSync(temporary, path);
  } catch (error) {
    if (error.code !== 'EEXIST') throw error;
  } finally {
    rmSync(temporary, { force: true });
  }
}

export function prepare(state, adminRoot) {
  for (const folder of ['data', 'cache', 'admin', 'setup', 'migration']) mkdirSync(join(state, folder), { recursive: true, mode: 0o700 });
  const data = join(state, 'data');
  const runtimeState = join(state, 'runtime-state.json');
  const samples = join(adminRoot, 'sample-data');
  if (existsSync(samples) && !existsSync(runtimeState) && readdirSync(data).length === 0) cpSync(samples, data, { recursive: true });

  writeOnce(
    join(state, 'native.json'),
    `${JSON.stringify(
      {
        schema_version: 1,
        data_dir: data,
        tile_cache_dir: join(state, 'cache'),
        state_path: runtimeState,
        listen_address: '127.0.0.1:8081',
        online_resource: 'http://127.0.0.1:8081/ows',
        watch_data_dir: false,
      },
      null,
      2,
    )}\n`,
  );
  writeOnce(join(state, 'server.env'), `GEOSERVER_RS_BEARER_TOKEN=${token(32)}\nGEOSERVER_RS_ADMIN_BEARER_TOKEN=${token(32)}\n`);

  if (!existsSync(join(state, 'web.env'))) {
    const bearer = parseEnv(readFileSync(join(state, 'server.env'), 'utf8')).GEOSERVER_RS_ADMIN_BEARER_TOKEN;
    if (!bearer) throw new Error(`${join(state, 'server.env')} has no GEOSERVER_RS_ADMIN_BEARER_TOKEN.`);
    const password = token(18);
    const hashed = spawnSync(process.execPath, [join(adminRoot, 'scripts', 'hash-admin-password.mjs'), '--env'], { input: password, encoding: 'utf8' });
    if (hashed.status !== 0) throw new Error(`Failed to hash the first admin password. ${hashed.stderr}`);
    writeFileSync(join(state, 'setup', 'initial-admin-password'), `${password}\n`, { mode: 0o600 });
    writeOnce(
      join(state, 'web.env'),
      [
        'HOSTNAME=127.0.0.1',
        'PORT=6740',
        'NEXT_PUBLIC_SITE_URL=http://127.0.0.1:6740',
        'TASTEGEO_BASE_URL=http://127.0.0.1:8081',
        'TASTEGEO_AUTH_MODE=bearer',
        `TASTEGEO_BEARER_TOKEN=${bearer}`,
        'TASTEGEO_REQUEST_TIMEOUT_MS=60000',
        'TASTEGEO_ADMIN_USERNAME=admin',
        hashed.stdout.trim(),
        `TASTEGEO_ADMIN_SESSION_SECRET=${token(48)}`,
        'TASTEGEO_ADMIN_DISPLAY_NAME="TASTEGEO 운영자"',
        'TASTEGEO_TRUST_PROXY=false',
        `TASTEGEO_ADMIN_CREDENTIALS_FILE="${join(state, 'admin', 'credentials')}"`,
        `TASTEGEO_ADMIN_SERVERS_FILE="${join(state, 'admin', 'servers.json')}"`,
        'TASTEGEO_SERVER_NAME="이 Mac의 TASTEGEO"',
        '',
      ].join('\n'),
    );
  }
}

const answers = (url) =>
  fetch(url, { signal: AbortSignal.timeout(2_000) }).then(
    (response) => response.ok,
    () => false,
  );

async function start(serverBinary) {
  const state = join(homedir(), 'Library', 'Application Support', 'TASTEGEO');
  const adminRoot = resolve(import.meta.dirname, '..');
  prepare(state, adminRoot);
  const settings = (name) => parseEnv(readFileSync(join(state, name), 'utf8'));
  const web = settings('web.env');
  const address = `http://127.0.0.1:${web.PORT}`;
  const openConsole = () => {
    if (process.platform === 'darwin') spawn('/usr/bin/open', [address], { stdio: 'ignore' });
  };
  if (await answers(`${address}/api/health/live`)) {
    console.log(`TASTEGEO is already running: ${address}`);
    openConsole();
    return;
  }

  const children = [
    spawn(serverBinary, [], {
      cwd: state,
      stdio: 'inherit',
      env: {
        ...process.env,
        TASTEGEO_MIGRATION_ROOT: join(state, 'migration'),
        TASTEGEO_SAMPLE_DATA_DIR: join(adminRoot, 'sample-data'),
        ...settings('server.env'),
        GEOSERVER_RS_CONFIG_FILE: join(state, 'native.json'),
      },
    }),
    spawn(process.execPath, [join(adminRoot, 'server.js')], { cwd: state, stdio: 'inherit', env: { ...process.env, ...web } }),
  ];
  let stopping = false;
  const stop = () => {
    stopping = true;
    for (const child of children) child.kill('SIGTERM');
  };
  for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) process.on(signal, stop);
  for (const child of children) {
    child.on('error', (error) => {
      console.error(error.message);
      process.exitCode = 1;
      stop();
    });
    // 하나만 남아 있으면 쓸 수 없으므로 함께 끝낸다.
    child.on('exit', () => {
      if (stopping) return;
      console.error('TASTEGEO stopped unexpectedly.');
      process.exitCode = 1;
      stop();
    });
  }

  while (!stopping && !(await answers(`${address}/api/health/live`))) await new Promise((next) => setTimeout(next, 500));
  if (stopping) return;
  console.log(`\nTASTEGEO  ${address}  (user: ${web.TASTEGEO_ADMIN_USERNAME})`);
  if (!existsSync(web.TASTEGEO_ADMIN_CREDENTIALS_FILE)) console.log(`First password: cat "${join(state, 'setup', 'initial-admin-password')}"`);
  console.log('Press Control-C or close this window to stop TASTEGEO.\n');
  openConsole();
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await start(process.argv[2]);
