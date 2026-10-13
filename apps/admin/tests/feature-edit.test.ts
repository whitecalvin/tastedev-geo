import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import {
  EMPTY_EDIT_STATE, applyChanges, changesProblem, conflictingIds, fieldProblem, fieldValue, geometryGml, newFeatureId, parseEditFeatures,
  parseFeatureSchema, parseTransactionResponse, revertChange, transactionXml, undoChange, withChange, type EditFeature, type FeatureSchema,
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
    assert.throws(() => transactionXml(schema, [{ kind: 'delete', id: 'roads.1"/><x', original: road('x', '') }]));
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
