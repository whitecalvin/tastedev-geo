import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdtemp, readdir, rmdir, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
const root = await mkdtemp(join(import.meta.dirname, 'crash-root-'));
const child = spawn(process.execPath, ['--import', pathToFileURL(resolve('apps/admin/node_modules/tsx/dist/loader.mjs')).href, join(import.meta.dirname, 'spool-crash-child.mjs'), root], { windowsHide: true, stdio: ['ignore','pipe','pipe'] });
let output = '', error = '';
child.stdout.on('data', bytes => output += bytes.toString());
child.stderr.on('data', bytes => error += bytes.toString());
try {
  for (let i = 0; i < 100 && !output.includes('ready'); i++) {
    if (child.exitCode !== null) throw Error('Owned probe exited before ready: ' + error.slice(0, 200));
    await new Promise(r => setTimeout(r, 50));
  }
  assert.ok(output.includes('ready'));
  assert.deepEqual(await readdir(root), []);
  child.kill(); await once(child, 'exit');
  assert.deepEqual(await readdir(root), []);
  await writeFile(join(import.meta.dirname, 'spool-crash-result.json'), JSON.stringify({ pass: true, ownedPid: child.pid, dataFileNamesBeforeKill: 0, dataFileNamesAfterKill: 0, ownedProcessExited: true, platform: process.platform }) + '\n');
} finally {
  if (child.exitCode === null && child.signalCode === null) { child.kill(); await once(child,'exit'); }
  await rmdir(root);
}
