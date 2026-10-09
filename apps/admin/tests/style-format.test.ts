import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { STYLE_CONTENT_TYPE, isMbStyle, styleFormatOf } from '@/lib/tastegeo/style-format';
import { validateResourcePayload } from '@/lib/tastegeo/schemas';

const mbstyle = JSON.stringify({ version: 8, layers: [{ id: 'parks', type: 'fill', paint: { 'fill-color': '#00aa00' } }] });
const sld = '<?xml version="1.0"?><StyledLayerDescriptor version="1.0.0"><NamedLayer/></StyledLayerDescriptor>';

describe('style formats', () => {
  it('tells MBStyle JSON from SLD', () => {
    assert.equal(isMbStyle(mbstyle), true);
    assert.equal(styleFormatOf(mbstyle), 'mbstyle');
    assert.equal(styleFormatOf(sld), 'sld');
    assert.equal(isMbStyle('{"version":8}'), false, 'layers are required');
    assert.equal(isMbStyle('{ not json'), false);
    assert.equal(STYLE_CONTENT_TYPE[styleFormatOf(mbstyle)], 'application/vnd.geoserver.mbstyle+json');
  });

  it('accepts SLD or MBStyle as a style payload', () => {
    assert.equal(validateResourcePayload('styles', mbstyle), mbstyle);
    assert.equal(validateResourcePayload('global-styles', sld), sld);
    assert.throws(() => validateResourcePayload('styles', '{"version":8,"sources":{}}'));
  });
});
