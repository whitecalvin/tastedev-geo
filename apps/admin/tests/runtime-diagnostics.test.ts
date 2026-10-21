import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { diagnose, versionOf, type DiagnosticInput } from '@/lib/system/diagnostics';
import { parseSystemdShow } from '@/lib/system/service';
import { requiredRole } from '@/lib/auth/roles';
const base: DiagnosticInput = { installedVersion: '0.2.19', runningVersion: '0.2.19', serverState: 'running', legacyRunning: false, executableReplaced: false, sampleFilesPresent: true, sampleStatus: 200, samples: { available: true, workspaces: ['topp'], installed: ['topp'] } };
describe('runtime diagnostics', () => {
  it('detects a running legacy unit even when its unit file is missing', () => {
    const state = parseSystemdShow('LoadState=not-found\nActiveState=active\nSubState=running\nMainPID=5749');
    assert.equal(state.missing, false); assert.equal(state.state, 'running');
    const result = diagnose({ ...base, legacyRunning: true, serverState: 'starting', runningVersion: '0.1.15', executableReplaced: true, portOwner: 'other' });
    for (const code of ['LEGACY_RUNNING', 'SERVICE_NOT_RUNNING', 'VERSION_MISMATCH', 'EXECUTABLE_REPLACED', 'PORT_OWNER_MISMATCH']) assert.ok(result.issues.some((issue) => issue.code === code));
  });
  it('distinguishes missing files, missing configuration, registration and malformed responses', () => {
    assert.equal(diagnose(base).issues.length, 0);
    assert.equal(diagnose({ ...base, samples: { available: false } }).sampleState, 'unconfigured');
    assert.equal(diagnose({ ...base, samples: { available: false }, sampleFilesPresent: false }).sampleState, 'missing');
    assert.equal(diagnose({ ...base, samples: { available: true, workspaces: ['topp'], installed: [] } }).sampleState, 'unregistered');
    for (const samples of [null, {}, { available: true, workspaces: ['topp'], installed: null }, { available: true, workspaces: [], installed: [] }]) assert.equal(diagnose({ ...base, samples }).sampleState, 'unknown');
    for (const status of [401, 403, 404, 503]) assert.equal(diagnose({ ...base, sampleStatus: status }).sampleState, 'unknown');
  });
  it('returns fixed messages and sanitized versions, never raw server messages or secrets', () => {
    const result = diagnose({ ...base, installedVersion: 'password=private', runningVersion: 'token=private', sampleStatus: 500, samples: { message: 'secret=private' } });
    assert.ok(!JSON.stringify(result).includes('private')); assert.equal(versionOf({ about: { resource: [{ Version: '0.2.19' }] } }), '0.2.19');
    assert.equal(requiredRole('GET', '/api/system/diagnostics'), 'admin');
    assert.equal(requiredRole('GET', '/api/system/service'), 'viewer');
  });
});
