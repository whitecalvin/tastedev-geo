import { pbkdf2Sync, randomBytes } from 'node:crypto';
import { spawn } from 'node:child_process';
import { resolve } from 'node:path';

const mode = process.argv[2];
if (!['dev', 'start', 'standalone'].includes(mode)) {
  throw new Error('Usage: node scripts/verify-auth-smoke.mjs <dev|start|standalone>');
}

const projectRoot = resolve(import.meta.dirname, '..');
const port = { dev: 3199, start: 3200, standalone: 3201 }[mode];
const origin = `http://127.0.0.1:${port}`;
const password = randomBytes(24).toString('base64url');
const salt = randomBytes(16);
const passwordHash = [
  'pbkdf2-sha256',
  '100000',
  salt.toString('base64url'),
  pbkdf2Sync(password, salt, 100_000, 32, 'sha256').toString('base64url'),
].join('$');
const environment = {
  ...process.env,
  HOSTNAME: '127.0.0.1',
  PORT: String(port),
  TASTEGEO_ADMIN_USERNAME: 'smoke-admin',
  TASTEGEO_ADMIN_PASSWORD_HASH: passwordHash,
  TASTEGEO_ADMIN_SESSION_SECRET: randomBytes(48).toString('base64url'),
  TASTEGEO_ADMIN_DISPLAY_NAME: 'Smoke Operator',
  TASTEGEO_BASE_URL: 'http://127.0.0.1:1',
  TASTEGEO_AUTH_MODE: 'none',
  TASTEGEO_REQUEST_TIMEOUT_MS: '500',
};

const command = process.execPath;
const nextBinary = resolve(projectRoot, 'node_modules', 'next', 'dist', 'bin', 'next');
const args = mode === 'dev'
  ? [nextBinary, 'dev', '-p', String(port), '-H', '127.0.0.1']
  : mode === 'start'
    ? [nextBinary, 'start', '-p', String(port), '-H', '127.0.0.1']
    : [resolve(projectRoot, '.next', 'standalone', 'server.js')];
if (mode !== 'dev') environment.NODE_ENV = 'production';

const child = spawn(command, args, {
  cwd: projectRoot,
  env: environment,
  windowsHide: true,
  stdio: ['ignore', 'pipe', 'pipe'],
});
let output = '';
child.stdout.on('data', (chunk) => { output = `${output}${chunk}`.slice(-20_000); });
child.stderr.on('data', (chunk) => { output = `${output}${chunk}`.slice(-20_000); });

try {
  await waitUntilReady(child, `${origin}/api/health`);

  const unauthenticated = await fetch(`${origin}/admin/dashboard`, { redirect: 'manual' });
  assertStatus(unauthenticated, 307, 'unauthenticated dashboard');
  await unauthenticated.arrayBuffer();

  const invalidOrigin = await fetch(`${origin}/api/auth/login`, {
    method: 'POST',
    headers: { origin: 'https://invalid.example', 'content-type': 'application/x-www-form-urlencoded' },
    body: new URLSearchParams({ username: 'smoke-admin', password }),
    redirect: 'manual',
  });
  assertStatus(invalidOrigin, 403, 'cross-origin login');
  await invalidOrigin.arrayBuffer();

  const login = await fetch(`${origin}/api/auth/login`, {
    method: 'POST',
    headers: { origin, 'content-type': 'application/x-www-form-urlencoded' },
    body: new URLSearchParams({ username: 'smoke-admin', password, returnTo: '/admin/dashboard' }),
    redirect: 'manual',
  });
  assertStatus(login, 303, 'login');
  const setCookie = login.headers.get('set-cookie') ?? '';
  const normalizedSetCookie = setCookie.toLowerCase();
  if (!normalizedSetCookie.includes('httponly') || !normalizedSetCookie.includes('samesite=strict')) {
    throw new Error('Login session cookie is missing HttpOnly or SameSite=Strict.');
  }
  if (mode !== 'dev' && !normalizedSetCookie.includes('secure')) {
    throw new Error('Production session cookie is missing Secure.');
  }
  const cookie = setCookie.split(';', 1)[0];
  await login.arrayBuffer();

  const dashboard = await fetch(`${origin}/admin/dashboard`, { headers: { cookie }, redirect: 'manual' });
  assertStatus(dashboard, 200, 'authenticated dashboard');
  await dashboard.arrayBuffer();
  const api = await fetch(`${origin}/api/tastegeo/status`, { headers: { cookie }, redirect: 'manual' });
  if (api.status === 401) throw new Error('Authenticated API request was rejected as unauthenticated.');
  await api.arrayBuffer();

  const logout = await fetch(`${origin}/api/auth/logout`, {
    method: 'POST',
    headers: { origin, cookie },
    redirect: 'manual',
  });
  assertStatus(logout, 303, 'logout');
  const clearCookie = logout.headers.get('set-cookie') ?? '';
  if (!clearCookie.includes('Max-Age=0')) throw new Error('Logout did not expire the session cookie.');
  await logout.arrayBuffer();

  console.log(`${mode} auth smoke: PASS (health=200, unauth=307, cross-origin=403, login=303, dashboard=200, API=${api.status}, logout=303)`);
} catch (error) {
  if (output) console.error(output);
  throw error;
} finally {
  if (child.exitCode === null) {
    child.kill();
    await new Promise((resolveExit) => {
      const timer = setTimeout(resolveExit, 5_000);
      child.once('exit', () => {
        clearTimeout(timer);
        resolveExit();
      });
    });
  }
  if (child.exitCode === null) child.kill('SIGKILL');
}

async function waitUntilReady(processHandle, url) {
  for (let attempt = 0; attempt < 120; attempt += 1) {
    if (processHandle.exitCode !== null) {
      throw new Error(`Server exited before readiness with code ${processHandle.exitCode}.`);
    }
    try {
      const response = await fetch(url);
      if (response.ok) return;
    } catch {
      // Expected while the server starts.
    }
    await new Promise((resolveWait) => setTimeout(resolveWait, 250));
  }
  throw new Error('Server did not become ready within 30 seconds.');
}

function assertStatus(response, expected, label) {
  if (response.status !== expected) {
    throw new Error(`${label}: expected ${expected}, received ${response.status}.`);
  }
}
