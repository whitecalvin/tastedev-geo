import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { readFile, readlink, stat } from 'node:fs/promises';
import { pathToFileURL } from 'node:url';

const exec = promisify(execFile);
export async function command(file, args) {
  try { const result = await exec(file, args, { timeout: 30_000, maxBuffer: 256 * 1024 }); return { code: 0, stdout: result.stdout }; }
  catch (error) { return { code: typeof error.code === 'number' ? error.code : 1, stdout: '' }; }
}
export const properties = (text) => Object.fromEntries(text.trim().split('\n').filter((line) => line.includes('=')).map((line) => { const at = line.indexOf('='); return [line.slice(0, at), line.slice(at + 1)]; }));
const fail = (code) => { throw new Error(code); };

// Process metadata only: never read environment variables or credentials.
export async function ownedProcess(pid, unit, uid, executables, allowDeleted = false) {
  if (!/^[1-9]\d*$/.test(String(pid))) return false;
  try {
    const [link, cgroup, info] = await Promise.all([readlink(`/proc/${pid}/exe`), readFile(`/proc/${pid}/cgroup`, 'utf8'), stat(`/proc/${pid}`)]);
    return (allowDeleted || !link.endsWith(' (deleted)')) && info.uid === uid && executables.includes(link.replace(/ \(deleted\)$/, '')) && cgroup.split('\n').some((line) => line.split(':').slice(2).join(':').endsWith(`/system.slice/${unit}`));
  } catch { return false; }
}

// The CLI has fixed product targets. Tests use independent units and injected boundaries.
export async function transition({ run = command, owns = ownedProcess, uid, port, legacy = 'tastegeo.service', server = 'tastegeo-server.service', admin = 'tastegeo-admin.service', executables = ['/usr/bin/tastegeo-server', '/usr/local/bin/tastegeo-server', '/opt/tastegeo/bin/tastegeo-server'], wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms)) }) {
  if (!Number.isInteger(port) || port < 1 || port > 65535 || !Number.isInteger(uid)) fail('CONFIG_INVALID');
  const show = async (unit) => {
    const result = await run('systemctl', ['show', unit, '--property=LoadState,ActiveState,SubState,MainPID']);
    if (result.code !== 0) fail('SERVICE_STATUS_UNAVAILABLE');
    const value = properties(result.stdout);
    if (!value.ActiveState || !/^\d+$/.test(value.MainPID ?? '')) fail('SERVICE_STATUS_INVALID');
    return value;
  };
  const checked = async (args, code) => { if ((await run('systemctl', args)).code !== 0) fail(code); };
  const old = await show(legacy);
  if (old.MainPID !== '0' || !['inactive', 'failed'].includes(old.ActiveState)) {
    if (!await owns(old.MainPID, legacy, uid, executables, true)) fail('LEGACY_OWNERSHIP_UNVERIFIED');
    await checked(['stop', legacy], 'LEGACY_STOP_FAILED');
    const stopped = await show(legacy);
    if (stopped.MainPID !== '0' || !['inactive', 'failed'].includes(stopped.ActiveState)) fail('LEGACY_STILL_RUNNING');
  }
  if (old.LoadState === 'loaded') {
    const definition = await run('systemctl', ['show', legacy, '--property=ExecStart,User']);
    const values = properties(definition.stdout);
    const path = /(?:^|\s)path=([^ ;]+)\s*;/.exec(values.ExecStart ?? '')?.[1];
    if (definition.code !== 0 || values.User !== 'tastegeo' || !executables.includes(path)) fail('LEGACY_DEFINITION_UNVERIFIED');
    await checked(['disable', legacy], 'LEGACY_DISABLE_FAILED');
  }
  const rowsForPort = (text) => text.split('\n').filter((line) => new RegExp(`:${port}\\s`).test(line));
  const ownedRows = async (rows, state, allowDeleted = false) => {
    if (!await owns(state.MainPID, server, uid, executables, allowDeleted)) return false;
    return rows.every((row) => { const pids = [...row.matchAll(/pid=(\d+),/g)]; return pids.length && pids.every((match) => match[1] === state.MainPID); });
  };
  const listeners = await run('ss', ['-H', '-ltnp']);
  if (listeners.code !== 0) fail('PORT_STATUS_UNAVAILABLE');
  const rows = rowsForPort(listeners.stdout);
  if (rows.length && !await ownedRows(rows, await show(server), true)) fail('PORT_IN_USE');
  await checked(['daemon-reload'], 'SERVICE_RELOAD_FAILED');
  await checked(['enable', server, admin], 'SERVICE_ENABLE_FAILED');
  await checked(['restart', server], 'SERVER_START_FAILED');
  let running, ready = false;
  for (let attempt = 0; attempt < 20; attempt++) {
    running = await show(server);
    if (running.ActiveState === 'failed') fail('SERVER_START_FAILED');
    const listeners = await run('ss', ['-H', '-ltnp']);
    if (listeners.code !== 0) fail('PORT_STATUS_UNAVAILABLE');
    const rows = rowsForPort(listeners.stdout);
    if (running.ActiveState === 'active' && running.SubState === 'running' && rows.length && await ownedRows(rows, running)) { ready = true; break; }
    await wait(500);
  }
  if (!ready) fail('SERVER_NOT_READY');
  await wait(1000);
  const stable = await show(server);
  const listening = await run('ss', ['-H', '-ltnp']);
  const bound = rowsForPort(listening.stdout);
  if (stable.MainPID !== running.MainPID || stable.ActiveState !== 'active' || stable.SubState !== 'running' || listening.code !== 0 || !bound.length || !await ownedRows(bound, stable)) fail('SERVER_PORT_NOT_READY');
  await checked(['restart', admin], 'ADMIN_START_FAILED');
  const adminState = await show(admin);
  if (adminState.ActiveState !== 'active' || adminState.SubState !== 'running' || adminState.MainPID === '0') fail('ADMIN_NOT_READY');
  return { code: 'SERVICE_TRANSITION_READY' };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const config = JSON.parse(await readFile('/etc/tastegeo/native.json', 'utf8'));
    const match = /:(\d+)$/.exec(config.listen_address ?? '');
    const user = await command('id', ['-u', 'tastegeo']);
    if (user.code !== 0 || !/^\d+\s*$/.test(user.stdout)) fail('SERVICE_USER_UNAVAILABLE');
    console.log(JSON.stringify(await transition({ uid: Number(user.stdout.trim()), port: match ? Number(match[1]) : 0 })));
  } catch (error) {
    const code = /^[A-Z_]+$/.test(error.message) ? error.message : 'SERVICE_TRANSITION_FAILED';
    console.error(`TASTEGEO ${code}: service transition blocked; inspect tastegeo-server.service and port ownership. Existing data is preserved.`);
    process.exitCode = 1;
  }
}
