import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { putRule, ruleLine, type FlowForm } from '@/lib/tastegeo/control-flow';

const form = (change: Partial<FlowForm>): FlowForm => ({ target: 'service', service: '', request: '', name: '', value: '8', unit: 's', delay: '', ...change });

describe('control flow rules', () => {
  it('writes the lines of the GeoServer format', () => {
    assert.equal(ruleLine(form({})), 'ows.global=8');
    assert.equal(ruleLine(form({ service: 'wms', request: 'GetMap' })), 'ows.wms.getmap=8');
    assert.equal(ruleLine(form({ target: 'user-rate', service: 'wfs', unit: 'm', delay: '3' })), 'user.ows.wfs=8/m;3s');
    assert.equal(ruleLine(form({ target: 'ip-rate' })), 'ip.ows=8/s');
    assert.equal(ruleLine(form({ target: 'address', name: '10.0.0.1' })), 'ip.10.0.0.1=8');
    assert.equal(ruleLine(form({ target: 'blacklist', value: '10.0.0.0/8' })), 'ip.blacklist=10.0.0.0/8');
    assert.equal(ruleLine(form({ target: 'role' })), null);
    assert.equal(ruleLine(form({ value: ' ' })), null);
  });

  it('replaces the line of the same rule and keeps the rest', () => {
    assert.equal(putRule('', 'user=3'), 'user=3\n');
    assert.equal(putRule('# user=1\nuser = 2\r\nip=4\n', 'user=3'), '# user=1\nuser=3\nip=4\n');
    assert.equal(putRule('ip=4\n\n', 'user=3'), 'ip=4\nuser=3\n');
  });
});
