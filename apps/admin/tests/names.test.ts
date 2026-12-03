import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { capabilitiesVersion } from '@/lib/tastegeo/capabilities';
import { uploadPath } from '@/lib/tastegeo/data-upload';
import { featureDownload } from '@/lib/tastegeo/feature-download';
import { publicationConfig } from '@/lib/help/publication';
import { attachmentHeader, CATALOG_NAME, IDENTIFIER, LAYER_NAME, nameText } from '@/lib/tastegeo/names';
import { formProblems } from '@/lib/tastegeo/resource-forms';
import { styleNameProblem } from '@/lib/tastegeo/sld-editor';
import { gwcPathProblem } from '@/lib/tastegeo/tile-cache';
import { suggestPackageName, validPackageFile, xyzPath, type PackageFile } from '@/lib/tastegeo/tile-packages';
import { vectorTileQuery } from '@/lib/tastegeo/vector-tile';

describe('names of any script', () => {
  it('takes letters and digits of any script and refuses spaces, signs and paths', () => {
    for (const name of ['서울시', '도로_중심선', '道路', 'Straße-2', 'roads.v1']) assert.ok(CATALOG_NAME.test(name), name);
    for (const name of ['도로 1', '①구역', '1도로', '도로/1', '도로%', '']) assert.ok(!CATALOG_NAME.test(name), name);
    assert.ok(LAYER_NAME.test('서울시:도로_중심선') && !LAYER_NAME.test('도로_중심선'));
    assert.ok(IDENTIFIER.test('차로수') && !IDENTIFIER.test('차로-수'));
  });

  it('keeps them on every screen', () => {
    assert.deepEqual(formProblems('workspaces', { name: '서울시', isolated: false }, 'create'), []);
    assert.equal(styleNameProblem('도로_양식'), null);
    assert.equal(publicationConfig({ workspace: '서울시', store: '도로망', layer: '도로', schema: '지도', table: '도로', geometry: 'line' }).table, '도로');
    assert.equal(gwcPathProblem(['layers', '서울시:도로.json'], 'GET'), null);
    assert.equal(vectorTileQuery(new URLSearchParams({ layer: '서울시:도로', z: '0', x: '0', y: '0' }))?.get('LAYER'), '서울시:도로');
    assert.equal(capabilitiesVersion('<WFS_Capabilities version="2.0.0" xmlns:서울시="http://a"/>', 'wfs'), '2.0.0');
  });

  it('puts them into addresses and file names', () => {
    assert.equal(nameText('도로 1'.normalize('NFD')), '도로_1');
    assert.equal(uploadPath('서울', '도로', 'shapefile'), '/rest/workspaces/%EC%84%9C%EC%9A%B8/datastores/%EB%8F%84%EB%A1%9C/file.shp');
    assert.equal(featureDownload('서울시:도로', 'csv')?.filename, '도로.csv');
    assert.equal(attachmentHeader('도로.csv'), "attachment; filename*=UTF-8''%EB%8F%84%EB%A1%9C.csv");
    assert.equal(suggestPackageName('서울시:도로 1'), '도로_1');
    assert.ok(validPackageFile('도로.mbtiles'));
    assert.equal(xyzPath({ name: '도로', format: 'image/png' } as PackageFile), '/tiles/%EB%8F%84%EB%A1%9C/{z}/{x}/{y}.png');
  });
});
