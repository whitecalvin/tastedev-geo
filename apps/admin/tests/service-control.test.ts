import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { actionAllowed, actionCommand, isServiceAction, parseScQuery, parseSystemdShow, serviceConfig, settledState, statusCommand } from '@/lib/system/service';

describe('service control', () => {
  it('is off unless the package turns it on, and checks the service name', () => {
    assert.equal(serviceConfig({}).config, null);
    assert.equal(serviceConfig({ TASTEGEO_SERVICE_CONTROL: 'off' }).config, null);
    assert.ok(serviceConfig({ TASTEGEO_SERVICE_CONTROL: 'launchd' }).reason);
    assert.deepEqual(serviceConfig({ TASTEGEO_SERVICE_CONTROL: 'systemd' }).config, { manager: 'systemd', name: 'tastegeo-server.service' });
    assert.deepEqual(serviceConfig({ TASTEGEO_SERVICE_CONTROL: 'systemd', TASTEGEO_SERVICE_NAME: 'tastegeo-server' }).config, { manager: 'systemd', name: 'tastegeo-server.service' });
    assert.deepEqual(serviceConfig({ TASTEGEO_SERVICE_CONTROL: 'Windows', TASTEGEO_SERVICE_NAME: 'tastegeo-server' }).config, { manager: 'windows', name: 'tastegeo-server' });
    assert.equal(serviceConfig({ TASTEGEO_SERVICE_CONTROL: 'systemd', TASTEGEO_SERVICE_NAME: 'x; rm -rf /' }).config, null);
    assert.equal(serviceConfig({ TASTEGEO_SERVICE_CONTROL: 'systemd', TASTEGEO_SERVICE_NAME: '-H evil' }).config, null);
  });

  it('builds fixed commands without a shell', () => {
    const systemd = { manager: 'systemd', name: 'tastegeo-server.service' } as const;
    assert.deepEqual(actionCommand(systemd, 'restart'), { file: 'systemctl', args: ['--no-ask-password', '--no-block', 'restart', 'tastegeo-server.service'] });
    assert.equal(statusCommand(systemd).args[1], 'tastegeo-server.service');
    const windows = { manager: 'windows', name: 'tastegeo-server' } as const;
    assert.deepEqual(actionCommand(windows, 'stop'), { file: 'sc.exe', args: ['stop', 'tastegeo-server'] });
    assert.throws(() => actionCommand(windows, 'restart'));
    assert.ok(isServiceAction('start') && !isServiceAction('enable'));
  });

  it('reads systemctl show and sc queryex', () => {
    const running = parseSystemdShow('LoadState=loaded\nActiveState=active\nSubState=running\nMainPID=4242\nStateChangeTimestamp=Sun 2026-10-04 10:20:30 KST\n');
    assert.equal(running.state, 'running');
    assert.equal(running.pid, 4242);
    assert.equal(running.detail, 'active (running)');
    assert.equal(running.missing, false);
    assert.equal(parseSystemdShow('LoadState=loaded\nActiveState=failed\nSubState=failed\nMainPID=0\n').state, 'failed');
    assert.equal(parseSystemdShow('LoadState=not-found\nActiveState=inactive\n').missing, true);

    const sc = parseScQuery('SERVICE_NAME: tastegeo-server\n        TYPE               : 10  WIN32_OWN_PROCESS\n        STATE              : 4  RUNNING\n        PID                : 9120\n');
    assert.deepEqual({ state: sc.state, pid: sc.pid }, { state: 'running', pid: 9120 });
    assert.equal(parseScQuery('        STATE              : 3  STOP_PENDING\n').state, 'stopping');
    assert.equal(parseScQuery('[SC] EnumQueryServicesStatus:OpenService FAILED 1060:').missing, true);
  });

  it('enables only actions that make sense now', () => {
    assert.ok(actionAllowed('stopped', 'start'));
    assert.ok(!actionAllowed('running', 'start'));
    assert.ok(actionAllowed('running', 'stop') && actionAllowed('running', 'restart'));
    assert.ok(!actionAllowed('starting', 'stop'));
    assert.ok(actionAllowed('failed', 'restart'));
    assert.equal(settledState('stop'), 'stopped');
    assert.equal(settledState('restart'), 'running');
  });
});
