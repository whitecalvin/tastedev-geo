import 'server-only';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { readFile, stat } from 'node:fs/promises';
import { join } from 'node:path';
import { activeConnection } from '@/lib/servers/active';
import { DEFAULT_SERVER_ID } from '@/lib/servers/kinds';
import { tasteGeoJson, normalizeClientError } from '@/lib/tastegeo/client';
import { readServiceStatus } from './service-runner';
import { diagnose, versionOf } from './diagnostics';

const exec = promisify(execFile);
async function installedVersion(): Promise<string | null> {
  try {
    if (process.platform === 'linux') {
      for (const [file, args] of [['dpkg-query', ['-W', '-f=${Version}', 'tastedev-geo']], ['rpm', ['-q', '--qf', '%{VERSION}', 'tastedev-geo']]] as const) {
        try { const { stdout } = await exec(file, [...args], { timeout: 3000, maxBuffer: 4096 }); const version = versionOf(stdout.trim().replace(/-\d+$/, '')); if (version) return version; } catch {}
      }
      return null;
    }
    return versionOf((await readFile(join(process.cwd(), '..', 'release-version.txt'), 'utf8')).trim());
  } catch { return null; }
}
async function sampleFilesPresent(): Promise<boolean> {
  const roots = process.platform === 'linux' ? ['/usr/share/tastegeo/sample-data', '/usr/local/share/tastegeo/sample-data'] : [join(process.cwd(), '..', 'sample-data')];
  for (const root of roots) { try { if ((await stat(join(root, 'workspaces'))).isDirectory()) return true; } catch {} }
  return false;
}
export async function readRuntimeDiagnostics() {
  const connection = await activeConnection();
  // Local installation information must never be paired with another connection's responses.
  if (!connection || connection.id !== DEFAULT_SERVER_ID || connection.kind !== 'tastegeo' || !['127.0.0.1', 'localhost', '[::1]'].includes(new URL(connection.baseUrl).hostname)) return null;
  const [installed, service, legacy, files, version, sample] = await Promise.all([
    installedVersion(), readServiceStatus(),
    process.platform === 'linux' ? readServiceStatus({ TASTEGEO_SERVICE_CONTROL: 'systemd', TASTEGEO_SERVICE_NAME: 'tastegeo.service' }) : Promise.resolve(null),
    sampleFilesPresent(),
    tasteGeoJson<unknown>('/rest/about/version.json', undefined, undefined, connection).catch(() => null),
    tasteGeoJson<unknown>('/admin/samples', undefined, undefined, connection).then((body) => ({ status: 200, body })).catch((error: unknown) => ({ status: normalizeClientError(error).status, body: null })),
  ]);
  let replaced: boolean | null = null;
  let portOwner: 'service' | 'other' | 'unknown' = 'unknown';
  if (process.platform === 'linux') {
    try {
      const port = new URL(connection.baseUrl).port || (connection.baseUrl.startsWith('https:') ? '443' : '80');
      const { stdout } = await exec('ss', ['-H', '-ltnp'], { timeout: 3000, maxBuffer: 256 * 1024 });
      const pids = stdout.split('\n').filter((line) => new RegExp(`:${port}\\s`).test(line)).flatMap((line) => [...line.matchAll(/pid=(\d+),/g)].map((match) => Number(match[1])));
      if (pids.length) portOwner = pids.every((pid) => pid === service.pid) ? 'service' : 'other';
    } catch {}
  }
  if (process.platform === 'linux' && service.pid) {
    try { const [running, disk] = await Promise.all([stat(`/proc/${service.pid}/exe`), stat('/usr/bin/tastegeo-server')]); replaced = running.dev !== disk.dev || running.ino !== disk.ino; } catch {}
  }
  return diagnose({ installedVersion: installed, runningVersion: versionOf(version), serverState: service.state, legacyRunning: legacy?.state === 'running' || legacy?.state === 'starting', executableReplaced: replaced, portOwner, sampleFilesPresent: files, sampleStatus: sample.status, samples: sample.body });
}
