import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { applyForm, formProblems, formValues, hasForm, sqlViewOf } from '@/lib/tastegeo/resource-forms';

describe('catalog forms', () => {
  it('reads form values from REST documents', () => {
    const doc = { featureType: { name: 'roads', nativeName: 'road_table', title: '도로', srs: 'EPSG:5186', keywords: { string: ['roads', '도로'] }, enabled: true, attributes: { attribute: [{ name: 'geom' }] } } };
    const noView = { viewName: '', viewSql: '', viewKey: '', viewGeometry: '', viewGeometryType: '', viewSrid: '', viewParameters: '', timeAttribute: '', timeEndAttribute: '', elevationAttribute: '' };
    assert.deepEqual(formValues('feature-types', doc), { name: 'roads', nativeName: 'road_table', title: '도로', abstract: '', srs: 'EPSG:5186', keywords: 'roads, 도로', enabled: true, ...noView });
    assert.deepEqual(formValues('layers', { layer: { defaultStyle: { name: 'topp:line' }, queryable: true } }), { defaultStyle: 'topp:line', queryable: true, opaque: false, enabled: false });
    assert.ok(hasForm('workspaces') && !hasForm('styles'));
  });

  it('reads and writes time and elevation next to a SQL view', () => {
    const doc = { featureType: { name: 'quakes', metadata: { entry: [{ '@key': 'JDBC_VIRTUAL_TABLE', virtualTable: { name: 'v', sql: 'select 1' } }, { '@key': 'time', dimensionInfo: { enabled: true, attribute: 'obs', presentation: 'LIST' } }] } } };
    const values = formValues('feature-types', doc);
    assert.equal(values.timeAttribute, 'obs');
    assert.equal(values.viewSql, 'select 1');
    const added = applyForm('feature-types', doc, { ...values, elevationAttribute: 'depth' }) as { featureType: { metadata: { entry: Array<Record<string, unknown>> } } };
    assert.deepEqual(added.featureType.metadata.entry.map((one) => one['@key']), ['JDBC_VIRTUAL_TABLE', 'time', 'elevation']);
    assert.deepEqual(added.featureType.metadata.entry[2].dimensionInfo, { presentation: 'LIST', attribute: 'depth', enabled: true });
    // 컬럼을 비우면 끈 상태로 보내 서버가 지운다. SQL 뷰를 비우면 그 항목만 빠진다.
    const cleared = applyForm('feature-types', doc, { ...values, timeAttribute: '', viewSql: '' }) as { featureType: { metadata: { entry: unknown } } };
    assert.deepEqual(cleared.featureType.metadata.entry, [{ '@key': 'time', dimensionInfo: { enabled: false } }]);
    // 새 문서 — 항목 하나는 객체로 붙는다.
    const fresh = applyForm('feature-types', { featureType: { name: 'q' } }, { timeAttribute: 'obs' }) as { featureType: { metadata: { entry: unknown } } };
    assert.deepEqual(fresh.featureType.metadata.entry, { '@key': 'time', dimensionInfo: { presentation: 'LIST', attribute: 'obs', enabled: true } });
    assert.deepEqual(formProblems('feature-types', { name: 'q', timeEndAttribute: 'until', elevationAttribute: 'bad name' }, 'create').map((one) => one.field), ['elevationAttribute', 'timeAttribute']);
  });

  it('writes only its own paths and keeps the rest of the document', () => {
    const doc = { featureType: { name: 'roads', title: 'old', attributes: { attribute: [{ name: 'geom' }] }, keywords: { string: ['a'] } } };
    const next = applyForm('feature-types', doc, { title: '새 제목', abstract: '', keywords: 'x, y ,', enabled: true, srs: 'EPSG:4326' }) as { featureType: Record<string, unknown> };
    assert.equal(next.featureType.title, '새 제목');
    assert.deepEqual(next.featureType.keywords, { string: ['x', 'y'] });
    assert.deepEqual(next.featureType.attributes, { attribute: [{ name: 'geom' }] });
    assert.equal(next.featureType.enabled, true);
    assert.ok(!('abstract' in next.featureType));
    assert.equal(doc.featureType.title, 'old');
    const layer = applyForm('layers', {}, { defaultStyle: 'point', queryable: false }) as { layer: { defaultStyle: { name: string }; queryable: boolean } };
    assert.deepEqual(layer, { layer: { defaultStyle: { name: 'point' }, queryable: false } });
  });

  it('reads and writes SQL views (GeoServer virtual tables) in feature type metadata', () => {
    const doc = { featureType: { name: 'big', srs: 'EPSG:4326', metadata: { entry: [{ '@key': 'cachingEnabled', '$': 'false' }, { '@key': 'JDBC_VIRTUAL_TABLE', virtualTable: { name: 'big_view', sql: 'select * from c where p > %low%', keyColumn: 'id', geometry: { name: 'geom', type: 'Point', srid: 4326 }, parameter: [{ name: 'low', defaultValue: '1000', regexpValidator: '^\\d+$' }, { name: 'state' }] } }] } } };
    const values = formValues('feature-types', doc);
    assert.equal(values.viewName, 'big_view');
    assert.equal(values.viewSrid, '4326');
    assert.equal(values.viewParameters, 'low | 1000 | ^\\d+$\nstate');
    const next = applyForm('feature-types', doc, { ...values, viewSql: 'select * from c where p > %low% and s = %state%', viewParameters: 'low | 5\nstate | | ^[A-Z]+$' }) as { featureType: { metadata: { entry: Array<Record<string, unknown>> } } };
    const entries = next.featureType.metadata.entry;
    assert.equal(entries[0]['@key'], 'cachingEnabled', 'other metadata stays');
    assert.deepEqual(entries[1], { '@key': 'JDBC_VIRTUAL_TABLE', virtualTable: { name: 'big_view', sql: 'select * from c where p > %low% and s = %state%', keyColumn: 'id', geometry: { name: 'geom', type: 'Point', srid: 4326 }, parameter: [{ name: 'low', defaultValue: '5' }, { name: 'state', regexpValidator: '^[A-Z]+$' }] } });
    // Emptying the SQL removes the view entry only.
    const cleared = applyForm('feature-types', doc, { ...values, viewSql: '' }) as { featureType: { metadata: { entry: unknown[] } } };
    assert.equal(cleared.featureType.metadata.entry.length, 1);
    // A new feature type gets one entry object with its key.
    const created = applyForm('feature-types', {}, { name: 'v', srs: 'EPSG:4326', viewName: 'v_view', viewSql: 'select 1', viewSrid: '5186', viewGeometry: 'geom' }) as { featureType: { metadata: { entry: Record<string, unknown> } } };
    assert.deepEqual(created.featureType.metadata.entry, { '@key': 'JDBC_VIRTUAL_TABLE', virtualTable: { name: 'v_view', sql: 'select 1', geometry: { name: 'geom', srid: 5186 } } });
    assert.deepEqual(formProblems('feature-types', { name: 'v', srs: 'EPSG:4326', viewSql: 'select 1', viewParameters: 'bad name' }, 'create').map((one) => one.field), ['viewParameters', 'viewName']);
  });

  it('takes the SQL view out of the form for a preview run', () => {
    assert.equal(sqlViewOf({ name: 'v', viewSql: '' }), null);
    assert.deepEqual(sqlViewOf({ name: 'v', viewName: 'v_view', viewSql: 'select 1', viewParameters: 'low | 5' }), { name: 'v_view', sql: 'select 1', parameter: [{ name: 'low', defaultValue: '5' }] });
  });

  it('checks names, addresses, coordinate systems and choices', () => {
    assert.deepEqual(formProblems('workspaces', { name: '1bad', isolated: false }, 'create').map((one) => one.field), ['name']);
    assert.deepEqual(formProblems('workspaces', { name: '', isolated: false }, 'edit'), []);
    assert.deepEqual(formProblems('namespaces', { prefix: 'ok', uri: 'not a uri' }, 'create').map((one) => one.field), ['uri']);
    assert.deepEqual(formProblems('feature-types', { name: 'roads', srs: '5186' }, 'create').map((one) => one.field), ['srs']);
    assert.deepEqual(formProblems('coverage-stores', { name: 'dem', type: 'NetCDF', url: 'file:data/a.nc' }, 'create').map((one) => one.field), ['type']);
    assert.deepEqual(formProblems('layers', { defaultStyle: '' }, 'edit').map((one) => one.field), ['defaultStyle']);
  });
});
