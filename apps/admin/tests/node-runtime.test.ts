import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { assertNodeRuntime, nodeRange } from '../lib/runtime/node-policy.mjs';

test('runtime security boundary rejects old, other-major and prerelease runtimes', () => {
  for (const version of ['22.23.4', '24.11.1', '24.21.99', '24.22.0', '24.22.1', '25.0.0', '26.12.1', '24.22.2-rc.1', '24.22', '24.022.2', 'garbage']) {
    assert.throws(() => assertNodeRuntime(version), /requires Node.js/);
  }
  for (const version of ['24.22.2', 'v24.22.2', '24.22.3', '24.23.0']) assert.doesNotThrow(() => assertNodeRuntime(version));
});

test('package and lockfile require the same security baseline', () => {
  const pkg = JSON.parse(readFileSync(new URL('../package.json', import.meta.url), 'utf8'));
  const lock = JSON.parse(readFileSync(new URL('../package-lock.json', import.meta.url), 'utf8'));
  assert.equal(pkg.engines.node, nodeRange);
  assert.equal(lock.packages[''].engines.node, nodeRange);
  const result = spawnSync(process.execPath, ['scripts/check-node-runtime.mjs'], { cwd: new URL('..', import.meta.url), encoding: 'utf8' });
  assert.equal(result.status, 0, result.stderr);
});
