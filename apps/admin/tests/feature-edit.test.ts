import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import {
  EMPTY_EDIT_STATE, applyChanges, changesProblem, conflictingIds, fieldProblem, fieldValue, geometryGml, newFeatureId, parseEditFeatures,
  parseFeatureJson, parseFeatureSchema, parseTransactionResponse, revertChange, transactionXml, undoChange, withChange, type EditFeature, type FeatureSchema,
} from '@/lib/tastegeo/feature-edit';

const XSD = `<?xml version="1.0"?><xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:demo="urn:demo" targetNamespace="urn:demo" elementFormDefault="qualified">
<xsd:import namespace="http://www.opengis.net/gml/3.2"/>
<xsd:complexType name="roadsType"><xsd:complexContent><xsd:extension base="gml:AbstractFeatureType"><xsd:sequence>
<xsd:element name="geom" type="gml:MultiCurvePropertyType" maxOccurs="1" minOccurs="0" nillable="true"/>
<xsd:element name="name" type="xsd:string" maxOccurs="1" minOccurs="1" nillable="false"/>
<xsd:element name="lanes" type="xsd:int" maxOccurs="1" minOccurs="0" nillable="true"/>
<xsd:element name="paved" type="xsd:boolean" minOccurs="0" nillable="true"/>
<xsd:element name="opened" type="xsd:date" minOccurs="0" nillable="true"/>
</xsd:sequence></xsd:extension></xsd:complexContent></xsd:complexType>
<xsd:element name="roads" substitutionGroup="gml:AbstractFeature" type="demo:roadsType"/></xsd:schema>`;

const road = (id: string, name: string): EditFeature => ({ id, geometry: { type: 'MultiLineString', coordinates: [[[0, 0], [1, 1]]] }, properties: { name, lanes: 2 } });

describe('feature editing', () => {
  it('retains a real inherited name field and its identity restrictions from native XSD appinfo', () => {
    const localName = '<xsd:element name="name" type="xsd:string" maxOccurs="1" minOccurs="1" nillable="false"/>';
    const descriptor = '<xsd:annotation><xsd:appinfo source="urn:tastegeo:inherited-attributes"><tg:attribute xmlns:tg="urn:tastegeo:attribute-schema" name="name" type="xsd:string" nillable="false" minOccurs="1" writeMode="Required" identity="None"/></xsd:appinfo></xsd:annotation>';
    const inherited = XSD.replace(localName, '').replace('<xsd:complexContent>', descriptor + '<xsd:complexContent>');
    const schema = parseFeatureSchema(inherited, 'demo:roads'); assert.ok(schema);
    assert.deepEqual(schema.fields.find((field) => field.name === 'name'), { name: 'name', type: 'string', nillable: false, required: true });
    const update = { kind: 'update' as const, id: 'roads.1', original: road('roads.1', 'old'), properties: { name: 'new' } };
    assert.equal(changesProblem(schema, [update]), null);
    assert.match(transactionXml(schema, [update]), /<wfs:ValueReference>name<\/wfs:ValueReference>/);

    const identity = parseFeatureSchema(inherited.replace('minOccurs="1" writeMode="Required" identity="None"', 'minOccurs="0" writeMode="GeneratedOnInsert" identity="PrimaryKey"'), 'roads'); assert.ok(identity);
    assert.deepEqual(identity.fields.find((field) => field.name === 'name'), { name: 'name', type: 'string', nillable: false, required: false, generated: true, immutable: true });
    assert.ok(changesProblem(identity, [update]));
    assert.equal(parseFeatureSchema(inherited.replace('urn:tastegeo:attribute-schema', 'urn:other'), 'roads'), null);
    assert.equal(parseFeatureSchema(inherited.replace('identity="None"', 'identity="PrimaryKey"'), 'roads'), null);
    assert.equal(parseFeatureSchema(inherited.replace('</xsd:sequence>', localName + '</xsd:sequence>'), 'roads'), null);
    assert.equal(parseFeatureSchema(inherited.replace('urn:tastegeo:inherited-attributes', 'urn:other'), 'roads')?.fields.some((field) => field.name === 'name'), false);
    assert.equal(parseFeatureSchema(XSD.replace(localName, ''), 'roads')?.fields.some((field) => field.name === 'name'), false);
  });

  it('allows generated nonnullable IDs to be omitted and rejects explicit generated edits', () => {
    const xsd = XSD.replace('<xsd:element name="lanes" type="xsd:int" maxOccurs="1" minOccurs="0" nillable="true"/>', '<xsd:element name="id" type="xsd:long" maxOccurs="1" minOccurs="0" nillable="false"><xsd:annotation><xsd:appinfo source="urn:tastegeo:attribute-write-mode">GeneratedAlways</xsd:appinfo></xsd:annotation></xsd:element>');
    const schema = parseFeatureSchema(xsd, 'demo:roads'); assert.ok(schema);
    assert.deepEqual(schema.fields.find((field) => field.name === 'id'), { name: 'id', type: 'integer', nillable: false, required: false, generated: true });
    const insert = { kind: 'insert' as const, id: 'new-1', geometry: road('x', '').geometry, properties: { name: 'new' } };
    assert.equal(changesProblem(schema, [insert]), null);
    assert.ok(changesProblem(schema, [{ ...insert, properties: { name: 'new', id: 1 } }]));
    assert.doesNotMatch(transactionXml(schema, [insert]), /<f:id>/);
  });
  it('reads the editable schema from DescribeFeatureType', () => {
    const schema = parseFeatureSchema(XSD, 'demo:roads');
    assert.ok(schema);
    assert.equal(schema.namespace, 'urn:demo');
    assert.equal(schema.typeName, 'roads');
    assert.deepEqual(schema.geometry, { name: 'geom', kind: 'MultiLineString' });
    assert.deepEqual(schema.fields.map((one) => [one.name, one.type, one.required]), [['name', 'string', true], ['lanes', 'integer', false], ['paved', 'boolean', false], ['opened', 'date', false]]);
    // GeoServer 꼴(xs: 접두사 · 속성 순서가 다름)
    const geoserver = parseFeatureSchema('<xs:schema targetNamespace="http://topp"><xs:complexType name="statesType"><xs:complexContent><xs:extension base="gml:AbstractFeatureType"><xs:sequence><xs:element maxOccurs="1" minOccurs="0" name="the_geom" nillable="true" type="gml:MultiSurfacePropertyType"/><xs:element maxOccurs="1" minOccurs="0" name="PERSONS" nillable="true" type="xs:double"/></xs:sequence></xs:extension></xs:complexContent></xs:complexType><xs:element name="states" substitutionGroup="gml:AbstractFeature" type="topp:statesType"/></xs:schema>', 'topp:states');
    assert.deepEqual(geoserver?.geometry, { name: 'the_geom', kind: 'MultiPolygon' });
    assert.equal(geoserver?.fields[0].type, 'number');
    assert.equal(parseFeatureSchema(XSD, 'demo:lakes'), null);
  });

  it('merges pending changes per feature and undoes them', () => {
    let state = withChange(EMPTY_EDIT_STATE, { kind: 'update', id: 'roads.1', properties: { name: 'A' }, original: road('roads.1', 'old') });
    state = withChange(state, { kind: 'update', id: 'roads.1', geometry: { type: 'MultiLineString', coordinates: [[[5, 5], [6, 6]]] }, original: road('roads.1', 'x') });
    assert.equal(state.changes.length, 1);
    const merged = state.changes[0];
    assert.ok(merged.kind === 'update' && merged.properties?.name === 'A' && merged.geometry && merged.original.properties.name === 'old');

    const fresh = newFeatureId(state);
    assert.equal(fresh.id, 'new-1');
    state = withChange(fresh.state, { kind: 'insert', id: fresh.id, geometry: { type: 'LineString', coordinates: [[0, 0], [1, 0]] }, properties: {} });
    state = withChange(state, { kind: 'update', id: 'new-1', properties: { name: 'New' }, original: road('new-1', '') });
    assert.equal(state.changes.length, 2);
    assert.deepEqual(state.changes[1].kind === 'insert' && state.changes[1].properties, { name: 'New' });
    // 새 피처를 지우면 목록에서 빠지고, 고친 피처를 지우면 삭제로 바뀐다.
    state = withChange(state, { kind: 'delete', id: 'new-1', original: road('new-1', '') });
    state = withChange(state, { kind: 'delete', id: 'roads.1', original: road('roads.1', 'ignored') });
    assert.deepEqual(state.changes.map((one) => [one.kind, one.id]), [['delete', 'roads.1']]);
    assert.equal(state.changes[0].kind === 'delete' && state.changes[0].original.properties.name, 'old');

    const undone = undoChange(state);
    assert.deepEqual(undone.changes.map((one) => one.kind), ['update']);
    assert.equal(undoChange(EMPTY_EDIT_STATE), EMPTY_EDIT_STATE);
    assert.deepEqual(revertChange(state, 'roads.1').changes, []);
  });

  it('shows loaded features with the pending changes applied', () => {
    const loaded = [road('roads.1', 'one'), road('roads.2', 'two')];
    let state = withChange(EMPTY_EDIT_STATE, { kind: 'update', id: 'roads.1', properties: { name: 'uno' }, original: loaded[0] });
    state = withChange(state, { kind: 'delete', id: 'roads.2', original: loaded[1] });
    state = withChange(state, { kind: 'insert', id: 'new-1', geometry: null, properties: { name: 'tres' } });
    state = withChange(state, { kind: 'update', id: 'roads.9', properties: { name: 'far' }, original: road('roads.9', 'nine') });
    assert.deepEqual(applyChanges(loaded, state.changes).map((one) => [one.id, one.properties.name]), [['roads.1', 'uno'], ['new-1', 'tres'], ['roads.9', 'far']]);
    assert.deepEqual(parseEditFeatures({ features: [{ id: 'roads.1', geometry: null, properties: { a: 1 } }, { geometry: null }, { id: 7, properties: null }] }).map((one) => one.id), ['roads.1', '7']);
  });

  it('checks values against the schema', () => {
    const schema = parseFeatureSchema(XSD, 'demo:roads') as FeatureSchema;
    const [name, lanes, paved, opened] = schema.fields;
    assert.equal(fieldValue(lanes, ' 3 '), 3);
    assert.equal(fieldValue(lanes, ''), null);
    assert.equal(fieldValue(paved, 'true'), true);
    assert.ok(fieldProblem(name, null));
    assert.equal(fieldProblem(lanes, null), null);
    assert.ok(fieldProblem(lanes, 2.5));
    assert.ok(fieldProblem(opened, '2026/10/12'));
    assert.equal(fieldProblem(opened, '2026-10-12'), null);
    assert.ok(changesProblem(schema, [{ kind: 'insert', id: 'new-1', geometry: null, properties: { name: 'x' } }]));
    assert.ok(changesProblem(schema, [{ kind: 'insert', id: 'new-1', geometry: { type: 'LineString', coordinates: [[0, 0], [1, 1]] }, properties: {} }]));
    assert.equal(changesProblem(schema, [{ kind: 'update', id: 'roads.1', properties: { lanes: 4 }, original: road('roads.1', 'a') }]), null);
  });

  it('writes one WFS 2.0 Transaction with GML 3.2 geometries', () => {
    const schema = parseFeatureSchema(XSD, 'demo:roads') as FeatureSchema;
    const xml = transactionXml(schema, [
      { kind: 'delete', id: 'roads.2', original: road('roads.2', 'b') },
      { kind: 'update', id: 'roads.1', properties: { name: 'A & B', lanes: null, paved: true }, geometry: { type: 'LineString', coordinates: [[1, 2], [3, 4]] }, original: road('roads.1', 'a') },
      { kind: 'insert', id: 'new-1', geometry: { type: 'LineString', coordinates: [[10, 20], [30, 40]] }, properties: { name: '새 도로', lanes: 2 } },
    ]);
    assert.match(xml, /xmlns:f="urn:demo"/);
    assert.match(xml, /<wfs:Delete typeName="f:roads"><fes:Filter><fes:ResourceId rid="roads\.2"\/><\/fes:Filter><\/wfs:Delete>/);
    assert.match(xml, /<wfs:ValueReference>geom<\/wfs:ValueReference><wfs:Value><gml:MultiCurve srsName="EPSG:3857"><gml:curveMember><gml:LineString><gml:posList>1 2 3 4<\/gml:posList>/);
    assert.match(xml, /<wfs:ValueReference>name<\/wfs:ValueReference><wfs:Value>A &amp; B<\/wfs:Value>/);
    assert.match(xml, /<wfs:ValueReference>lanes<\/wfs:ValueReference><wfs:Value xsi:nil="true"\/>/);
    assert.match(xml, /<wfs:Insert><f:roads><f:geom><gml:MultiCurve srsName="EPSG:3857">.*<\/f:geom><f:name>새 도로<\/f:name><f:lanes>2<\/f:lanes><\/f:roads><\/wfs:Insert>/);
    assert.ok(xml.indexOf('<wfs:Delete') < xml.indexOf('<wfs:Update') && xml.indexOf('<wfs:Update') < xml.indexOf('<wfs:Insert'));
    assert.throws(() => transactionXml(schema, [{ kind: 'delete', id: 'roads.a%20b', original: road('x', '') }]));
    assert.match(geometryGml({ type: 'Polygon', coordinates: [[[0, 0], [1, 0], [1, 1], [0, 0]], [[0.2, 0.2], [0.3, 0.2], [0.3, 0.3], [0.2, 0.2]]] }), /^<gml:Polygon srsName="EPSG:3857"><gml:exterior><gml:LinearRing><gml:posList>0 0 1 0 1 1 0 0<\/gml:posList><\/gml:LinearRing><\/gml:exterior><gml:interior>/);
    assert.match(geometryGml({ type: 'Point', coordinates: [5, 6] }), /<gml:pos>5 6<\/gml:pos>/);
    assert.throws(() => geometryGml({ type: 'Point', coordinates: ['x', 1] }));
  });

  it('reads the transaction response and server errors', () => {
    assert.deepEqual(parseTransactionResponse('<wfs:TransactionResponse><wfs:TransactionSummary><wfs:totalInserted>1</wfs:totalInserted><wfs:totalUpdated>2</wfs:totalUpdated><wfs:totalReplaced>0</wfs:totalReplaced><wfs:totalDeleted>1</wfs:totalDeleted></wfs:TransactionSummary><wfs:InsertResults><wfs:Feature><fes:ResourceId rid="roads.9"/></wfs:Feature></wfs:InsertResults></wfs:TransactionResponse>'),
      { inserted: 1, updated: 2, deleted: 1, insertedIds: ['roads.9'] });
    assert.deepEqual(parseTransactionResponse('<ows:ExceptionReport><ows:Exception exceptionCode="InvalidValue"><ows:ExceptionText>bad  value</ows:ExceptionText></ows:Exception></ows:ExceptionReport>'), { error: 'bad value' });
    assert.deepEqual(parseTransactionResponse('<ows:ExceptionReport><ows:Exception exceptionCode="OperationNotSupported" locator="REQUEST"/></ows:ExceptionReport>'), { error: 'OperationNotSupported' });
  });

  it('reads identity annotations without treating manual primary keys as generated', () => {
    const annotated = XSD.replace('name="name" type="xsd:string" maxOccurs="1" minOccurs="1" nillable="false"/>',
      'name="name" type="xsd:string" maxOccurs="1" minOccurs="1" nillable="false"><xsd:annotation><xsd:appinfo source="urn:tastegeo:attribute-identity">PrimaryKey</xsd:appinfo></xsd:annotation></xsd:element>');
    const parsed = parseFeatureSchema(annotated, 'roads')!;
    assert.equal(parsed.fields[0].immutable, true);
    assert.equal(parsed.fields[0].generated, undefined);
    assert.equal(parsed.fields[1].immutable, undefined);
    const foreign = parseFeatureSchema(annotated.replace('urn:tastegeo:attribute-identity', 'urn:other'), 'roads')!;
    assert.equal(foreign.fields[0].immutable, undefined);
  });

  it('permits composite keys on insertion and rejects restored or forged key updates', () => {
    const keyed: FeatureSchema = { namespace: 'urn:assets', typeName: 'assets', geometry: null, fields: [
      { name: 'tenant', type: 'string', required: true, nillable: false, immutable: true },
      { name: 'part', type: 'integer', required: true, nillable: false, immutable: true },
      { name: 'label', type: 'string', required: false, nillable: true },
    ] };
    const insert = { kind: 'insert' as const, id: 'new-1', geometry: null, properties: { tenant: 'north', part: 7 } };
    assert.equal(changesProblem(keyed, [insert]), null);
    assert.match(transactionXml(keyed, [insert]), /<f:tenant>north<\/f:tenant><f:part>7<\/f:part>/);
    for (const properties of [{ tenant: 'south' }, { part: 8 }]) {
      const update = { kind: 'update' as const, id: 'assets.north.7', properties, original: { id: 'assets.north.7', geometry: null, properties: { tenant: 'north', part: 7, label: 'old' } } };
      assert.ok(changesProblem(keyed, [update]));
      assert.throws(() => transactionXml(keyed, [update]), /기본키/);
    }
    const update = { kind: 'update' as const, id: 'assets.north.7', properties: { label: 'changed' }, original: { id: 'assets.north.7', geometry: null, properties: { tenant: 'north', part: 7, label: 'old' } } };
    assert.equal(changesProblem(keyed, [update]), null);
    assert.match(transactionXml(keyed, [update]), /rid="assets.north.7"/);
  });

  it('keeps 64-bit integer keys exact in drafts and transaction XML', () => {
    const field = { name: 'part', type: 'integer' as const, required: true, nillable: false, immutable: true };
    for (const text of ['9007199254740993', '9223372036854775807', '-9223372036854775808']) {
      const value = fieldValue(field, text);
      assert.equal(value, text);
      assert.equal(fieldProblem(field, value), null);
      const keyed: FeatureSchema = { namespace: 'urn:assets', typeName: 'assets', geometry: null, fields: [field] };
      const xml = transactionXml(keyed, [{ kind: 'insert', id: 'new-1', geometry: null, properties: { part: value } }]);
      assert.ok(xml.includes(`<f:part>${text}</f:part>`));
    }
    assert.ok(fieldProblem(field, '9223372036854775808'));
    assert.ok(fieldProblem(field, '-9223372036854775809'));
    assert.ok(fieldProblem(field, Number('9007199254740993')));
    assert.equal(fieldValue(field, '7'), 7);
  });

  it('uses generated composite identities without rewriting old draft key values', () => {
    const xsd = XSD.replace('name="lanes" type="xsd:int" maxOccurs="1" minOccurs="0" nillable="true"/>', 'name="lanes" type="xsd:int" maxOccurs="1" minOccurs="0" nillable="false"><xsd:annotation><xsd:appinfo source="urn:tastegeo:attribute-identity">PrimaryKey</xsd:appinfo><xsd:appinfo source="urn:tastegeo:attribute-write-mode">GeneratedOnInsert</xsd:appinfo></xsd:annotation></xsd:element>');
    const schema = parseFeatureSchema(xsd, 'roads')!;
    const field = schema.fields.find((one) => one.name === 'lanes')!;
    assert.equal(field.generated, true);
    assert.equal(field.immutable, true);
    const insert = { kind: 'insert' as const, id: 'new-1', geometry: { type: 'Point', coordinates: [0, 0] }, properties: { name: 'created' } };
    assert.equal(changesProblem(schema, [insert]), null);
    assert.ok(!transactionXml(schema, [insert]).includes('<f:lanes>'));
    assert.ok(changesProblem(schema, [{ ...insert, properties: { ...insert.properties, lanes: 7 } }]));
  });

  it('preserves unsafe integer properties before browser or server JSON parsing', () => {
    const rows = parseEditFeatures('{"features":[{"id":"assets.north.9007199254740993","geometry":null,"properties":{"part":9007199254740993,"negative":-9223372036854775808,"name":"9007199254740993 \\\"quoted\\\"","small":7,"decimal":1.25}}]}');
    assert.equal(rows[0].properties.part, '9007199254740993');
    assert.equal(rows[0].properties.negative, '-9223372036854775808');
    assert.equal(rows[0].properties.name, '9007199254740993 "quoted"');
    assert.equal(rows[0].properties.small, 7);
    assert.equal(rows[0].properties.decimal, 1.25);
    assert.throws(() => parseEditFeatures('{"features":['));
  });

  it('preserves decimal lexemes through schema, read, draft and transaction XML', () => {
    const xsd = XSD.replace('name="lanes" type="xsd:int"', 'name="lanes" type="xsd:decimal"');
    const schema = parseFeatureSchema(xsd, 'roads')!;
    const field = schema.fields.find((one) => one.name === 'lanes')!;
    assert.equal(field.type, 'decimal');
    for (const text of ['9007199254740993', '123456789012345678901234567890.1234567890123456789', '-0.0000000000000000000000000001']) {
      const raw = `{"features":[{"id":"roads.1","geometry":{"type":"Point","coordinates":[127.1,37.2]},"properties":{"lanes":${text},"name":"quoted \\\"lanes\\\": 1.25"}}]}`;
      const feature = parseEditFeatures(raw, schema)[0];
      assert.equal(feature.properties.lanes, text);
      assert.deepEqual(feature.geometry?.coordinates, [127.1, 37.2]);
      assert.equal(feature.properties.name, 'quoted "lanes": 1.25');
      assert.equal(fieldValue(field, text), text);
      assert.equal(fieldProblem(field, text), null);
      assert.match(transactionXml(schema, [{kind:'update',id:feature.id,original:feature,properties:{lanes:text}}]), new RegExp(`<wfs:Value>${text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}</wfs:Value>`));
      assert.equal(JSON.parse(JSON.stringify(feature)).properties.lanes, text);
    }
    assert.ok(fieldProblem(field, 'NaN'));
    assert.ok(fieldProblem(field, '1e999999999'));
    assert.ok(fieldProblem(field, Number('9007199254740993')));
    assert.throws(() => parseEditFeatures({features:[{id:'roads.1',properties:{lanes:1.25}}]}, schema));
    assert.equal(parseEditFeatures('{"features":[{"id":"roads.1","properties":{"lanes":1.25}}]}', schema)[0].properties.lanes, '1.25');
  });

  it('preserves exact attribute values in tables and feature info without a schema', () => {
    const raw = '{"features":[{"id":"assets.north.9007199254740993","properties":{"amount":9007199254740993,"fraction":0.123456789012345678901,"underflow":1e-9999,"overflow":1e9999,"small":7,"normal":1.25,"scaled":1.2500e0,"label":"\\\"amount\\\":9007199254740993"}}]}';
    const value = parseFeatureJson(raw) as { features: { properties: Record<string, unknown> }[] };
    assert.deepEqual(value.features[0].properties, {
      amount: '9007199254740993', fraction: '0.123456789012345678901',
      underflow: '1e-9999', overflow: '1e9999', small: 7, normal: 1.25, scaled: 1.25,
      label: '"amount":9007199254740993',
    });
    assert.throws(() => parseFeatureJson('{"amount":01}'));
  });

  it('keeps coordinate arrays numeric when attributes need exact strings', () => {
    const raw = '{"features":[{"id":"assets.1","geometry":{"type":"Point","coordinates":[9007199254740993,0.123456789012345678901]},"properties":{"part":9007199254740993}}]}';
    const feature = parseEditFeatures(raw)[0];
    assert.equal(feature.properties.part, '9007199254740993');
    assert.deepEqual(feature.geometry?.coordinates, [Number('9007199254740993'), Number('0.123456789012345678901')]);
  });

  it('finds features changed on the server since they were read', () => {
    const one = road('roads.1', 'one');
    const changes = [
      { kind: 'update' as const, id: 'roads.1', properties: { name: 'x' }, original: one },
      { kind: 'delete' as const, id: 'roads.2', original: road('roads.2', 'two') },
      { kind: 'delete' as const, id: 'roads.3', original: road('roads.3', 'three') },
      { kind: 'insert' as const, id: 'new-1', geometry: null, properties: {} },
    ];
    const current = [{ ...one, geometry: { type: 'MultiLineString', coordinates: [[[0.0001, 0], [1, 1]]] } }, road('roads.2', 'changed')];
    assert.deepEqual(conflictingIds(changes, current), ['roads.2', 'roads.3']);
  });
});
