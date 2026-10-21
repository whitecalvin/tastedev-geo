import assert from 'node:assert/strict';
import { test } from 'node:test';
import { transition } from '../packaging/linux/transition-services.mjs';

function fixture(options = {}) {
  const calls = []; let old = options.legacy === false ? false : true; let started = !!options.deletedCurrent; let delayed = false; let restarted = false;
  const state = (active, pid, load = 'loaded') => ({ code: 0, stdout: `LoadState=${load}\nActiveState=${active ? 'active' : 'inactive'}\nSubState=${active ? 'running' : 'dead'}\nMainPID=${active ? pid : 0}` });
  const run = async (file, args) => {
    calls.push([file, ...args].join(' '));
    if (file === 'ss') { if (started && options.delayPort && !delayed) { delayed = true; return { code: 0, stdout: '' }; } return { code: 0, stdout: options.foreignPort ? 'LISTEN 0 1 127.0.0.1:18081 *:* users:(("other",pid=999,fd=3))' : started ? 'LISTEN 0 1 127.0.0.1:18081 *:* users:(("server",pid=222,fd=3))' : '' }; }
    if (args[0] === 'show') {
      if (args[2] === '--property=ExecStart,User') return { code: 0, stdout: `User=${options.foreignDefinition ? 'other' : 'tastegeo'}\nExecStart={ path=/usr/bin/tastegeo-server ; argv[]=/usr/bin/tastegeo-server ; }` };
      return args[1] === 'tastegeo.service' ? state(old, 111, options.loaded ? 'loaded' : 'not-found') : args[1] === 'tastegeo-server.service' ? state(started, 222) : state(started, 333);
    }
    if (args[0] === 'stop') { if (options.stopFails) return { code: 1, stdout: 'private secret' }; if (!options.staysAlive) old = false; }
    if (args[0] === 'restart' && args[1] === 'tastegeo-server.service') { if (options.startFails) return { code: 1, stdout: '' }; started = true; restarted = true; }
    return { code: 0, stdout: '' };
  };
  return { calls, args: { run, owns: async (_pid, _unit, _uid, _paths, allowDeleted) => !options.foreignOwner && (!options.deletedCurrent || restarted || allowDeleted), uid: 1000, port: 18081, wait: async () => {} } };
}
test('lost unit file is stopped independently, verified, then new server starts; repeat is safe', async () => {
  const f = fixture(); assert.deepEqual(await transition(f.args), { code: 'SERVICE_TRANSITION_READY' });
  assert.ok(f.calls.indexOf('systemctl stop tastegeo.service') < f.calls.indexOf('systemctl restart tastegeo-server.service'));
  assert.ok(!f.calls.some((call) => call.includes('disable --now')));
  await transition(f.args);
});
for (const [name, options, code] of [
  ['stop failure', { stopFails: true }, 'LEGACY_STOP_FAILED'],
  ['stop acknowledged but process remains', { staysAlive: true }, 'LEGACY_STILL_RUNNING'],
  ['unverified process owner', { foreignOwner: true }, 'LEGACY_OWNERSHIP_UNVERIFIED'],
  ['unrelated port owner', { legacy: false, foreignPort: true }, 'PORT_IN_USE'],
  ['unrelated loaded legacy definition', { legacy: false, loaded: true, foreignDefinition: true }, 'LEGACY_DEFINITION_UNVERIFIED'],
  ['start failure', { legacy: false, startFails: true }, 'SERVER_START_FAILED'],
]) test(name, async () => {
  const f = fixture(options); await assert.rejects(transition(f.args), new RegExp(code));
  assert.ok(!f.calls.includes('systemctl restart tastegeo-admin.service'));
  if (code !== 'SERVER_START_FAILED') assert.ok(!f.calls.includes('systemctl restart tastegeo-server.service'));
});
test('loaded owned definition is disabled only after a successful stop', async () => {
  const f = fixture({ loaded: true }); await transition(f.args);
  assert.ok(f.calls.indexOf('systemctl stop tastegeo.service') < f.calls.indexOf('systemctl disable tastegeo.service'));
});
test('waits for a slow port bind without restarting the server again', async () => {
  const f = fixture({ delayPort: true }); await transition(f.args);
  assert.equal(f.calls.filter((call) => call === 'systemctl restart tastegeo-server.service').length, 1);
});
test('allows the owned current service with a replaced executable to restart, but verifies the new process', async () => {
  const f = fixture({ legacy: false, deletedCurrent: true }); await transition(f.args);
  assert.equal(f.calls.filter((call) => call === 'systemctl restart tastegeo-server.service').length, 1);
});
