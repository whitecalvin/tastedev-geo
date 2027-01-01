import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { dangerConfirmationSchema, validateResourceName, validateResourcePayload } from '@/lib/tastegeo/schemas';

describe('mutation validation', () => {
  it('accepts only the documented danger confirmations', () => {
    assert.deepEqual(dangerConfirmationSchema.parse({ confirmation: 'RELOAD' }), { confirmation: 'RELOAD' });
    assert.throws(() => dangerConfirmationSchema.parse({ confirmation: 'reload' }));
  });

  it('requires the exact resource wrapper', () => {
    assert.deepEqual(validateResourcePayload('workspaces', { workspace: { name: 'demo' } }), { workspace: { name: 'demo' } });
    assert.throws(() => validateResourcePayload('workspaces', { name: 'demo' }));
  });

  it('never sends the redacted address of an external store back', () => {
    assert.deepEqual(validateResourcePayload('wms-stores', { wmsStore: { name: 'remote', capabilitiesURL: '[redacted]' } }), { wmsStore: { name: 'remote' } });
    const changed = { wfsStore: { name: 'remote', capabilitiesURL: 'https://example.com/wfs' } };
    assert.deepEqual(validateResourcePayload('wfs-stores', changed), changed);
  });

  it('rejects non-SLD style text', () => {
    assert.throws(() => validateResourcePayload('styles', '<xml>not a style document with enough text</xml>'));
  });

  it('preserves default and prefixed GeoServer SLD roots for both style scopes', () => {
    for (const prefix of ['', 'sld:', 'se_1:']) {
      const xml = `<?xml version="1.0"?><${prefix}StyledLayerDescriptor xmlns:sld="http://www.opengis.net/sld"><${prefix}NamedLayer/></${prefix}StyledLayerDescriptor>`;
      assert.equal(validateResourcePayload('styles', xml), xml);
      assert.equal(validateResourcePayload('global-styles', xml), xml);
    }
    assert.throws(() => validateResourcePayload('styles', '<sld:StyledLayerDescriptorOther>invalid</sld:StyledLayerDescriptorOther>'));
  });

  it('rejects resource names that could alter an upstream path or query', () => {
    assert.equal(validateResourceName('roads'), 'roads');
    assert.throws(() => validateResourceName('../roads'));
    assert.throws(() => validateResourceName('roads?recurse=true'));
  });
});
