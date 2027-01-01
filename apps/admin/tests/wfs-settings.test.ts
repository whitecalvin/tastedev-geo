import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { readWfsSettings, validMaxFeatures, writeWfsSetting } from '@/lib/tastegeo/wfs-settings';

const source = JSON.stringify({ wfs: { enabled: true, title: 'WFS', maxFeatures: 1000, serviceLevel: 'COMPLETE', featureBounding: false } });

describe('WFS settings fields', () => {
  it('edits one key of the same JSON and keeps the others', () => {
    assert.deepEqual(readWfsSettings(source), { maxFeatures: '1000', serviceLevel: 'COMPLETE', featureBounding: false });
    const limited = JSON.parse(writeWfsSetting(source, 'maxFeatures', '250'));
    assert.deepEqual(limited.wfs, { enabled: true, title: 'WFS', maxFeatures: 250, serviceLevel: 'COMPLETE', featureBounding: false });
    assert.equal(JSON.parse(writeWfsSetting(source, 'featureBounding', true)).wfs.featureBounding, true);
    assert.equal('maxFeatures' in JSON.parse(writeWfsSetting(source, 'maxFeatures', '')).wfs, false);
  });
  it('leaves broken JSON alone', () => {
    for (const text of ['{', '[]', 'null', '{"wms":{}}']) {
      assert.equal(readWfsSettings(text), null);
      assert.equal(writeWfsSetting(text, 'serviceLevel', 'BASIC'), text);
    }
  });
  it('accepts only the range the server takes', () => {
    for (const value of ['', '1', '2147483647']) assert.equal(validMaxFeatures(value), true);
    for (const value of ['0', '-1', '1.5', '2147483648']) assert.equal(validMaxFeatures(value), false);
  });
});
