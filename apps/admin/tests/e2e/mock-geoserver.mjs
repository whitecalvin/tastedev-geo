// 화면 시험(Playwright, playwright.config.ts)의 가짜 GeoServer — 127.0.0.1:<E2E_MOCK_PORT, 기본 6799>/geoserver, Basic admin:geoserver 만 받는다.
// 읽기는 고정된 시험 카탈로그(topp · sf), 쓰기는 받은 것을 찍고 성공으로 답한다.
import { createServer } from 'node:http';

const json = (response, status, body) => { response.writeHead(status, { 'content-type': 'application/json' }); response.end(JSON.stringify(body)); };
const ok = 'Basic ' + Buffer.from('admin:geoserver').toString('base64');

// 전환 마법사의 원본 워크스페이스 migrate — 목록(workspaces.json)에는 없어 다른 시험에 나오지 않는다.
const migrate = {
  '.json': { workspace: { name: 'migrate' } },
  '/styles.json': { styles: '' }, '/coveragestores.json': { coverageStores: '' }, '/layergroups.json': { layerGroups: '' },
  '/datastores.json': { dataStores: { dataStore: [{ name: 'roads' }] } },
  '/datastores/roads.json': { dataStore: { name: 'roads', type: 'Shapefile', connectionParameters: { entry: [{ '@key': 'url', $: 'file:vectors/roads/roads.shp' }] } } },
  '/datastores/roads/featuretypes.json': { featureTypes: { featureType: [{ name: 'roads' }] } },
  '/layers.json': { layers: { layer: [{ name: 'roads' }] } },
  '/layers/roads.json': { layer: { name: 'roads', type: 'VECTOR', defaultStyle: { name: 'line' }, resource: { '@class': 'featureType', name: 'migrate:roads' } } },
};
migrate['/featuretypes/roads.json'] = migrate['/datastores/roads/featuretypes/roads.json'] = { featureType: { name: 'roads', nativeName: 'roads', srs: 'EPSG:4326', latLonBoundingBox: { minx: 126, maxx: 128, miny: 37, maxy: 38, crs: 'EPSG:4326' } } };
/** 편집 화면이 읽는 피처(EPSG:3857). */
const editFeatures = [
  { type: 'Feature', id: 'layers-1.1', properties: { name: '강변북로', lanes: 4 }, geometry: { type: 'MultiLineString', coordinates: [[[14126443.382, 4516049.501], [14148707.28, 4516049.501]]] } },
  { type: 'Feature', id: 'layers-1.2', properties: { name: '올림픽대로', lanes: 6, toll: false }, geometry: { type: 'MultiLineString', coordinates: [[[14132009.356, 4509031.393], [14143141.305, 4509031.393]]] } },
];
/** 빈 TASTEGEO(/target/geoserver)에 쓴 문서의 경로. */
const written = new Set(['/rest/styles/line.json']);

let flowText = 'ows.global=100\n';

let contact = { contactOrganization: '이전 기관' };

createServer((request, response) => {
  const url = new URL(request.url ?? '/', 'http://127.0.0.1');
  const target = url.pathname.startsWith('/target/geoserver/');
  if (!target && !url.pathname.startsWith('/geoserver/')) return json(response, 404, { error: 'not found' });
  // TASTEGEO 연결의 저장 기준(카탈로그 버전) — GeoServer 에는 없는 머리글이지만 같은 모의 서버를 두 종류로 쓴다.
  response.setHeader('x-tastegeo-catalog-version', 'mock:1');
  if (request.headers.authorization !== ok) { response.writeHead(401, { 'www-authenticate': 'Basic realm="GeoServer"' }); return response.end(); }
  const path = url.pathname.slice((target ? '/target/geoserver' : '/geoserver').length);
  if (target && request.method !== 'GET') {
    const chunks = []; request.on('data', (chunk) => chunks.push(chunk));
    request.on('end', () => {
      const body = Buffer.concat(chunks);
      console.log('TARGET', request.method, path, body.length);
      if (path === '/rest/workspaces.json') written.add('/rest/workspaces/migrate.json');
      if (path.endsWith('/file.shp')) { if (body.subarray(0, 2).toString() !== 'PK') return json(response, 400, { message: 'not a zip' }); written.add(path.replace('/file.shp', '.json')); }
      if (path.endsWith('/featuretypes.json')) for (const one of ['/datastores/roads/featuretypes', '/featuretypes', '/layers']) written.add(`/rest/workspaces/migrate${one}/roads.json`);
      json(response, 201, { store: 'roads', featureTypes: [] });
    });
    return;
  }
  if (target && path === '/rest/security/acl/layers.json') return json(response, 200, {});
  if (target && path.startsWith('/rest/') && !written.has(path)) return json(response, 404, { message: 'missing' });
  if (path === '/rest/namespaces/migrate.json') return json(response, 200, { namespace: { prefix: 'migrate', uri: 'http://example.com/migrate' } });
  if (path.startsWith('/rest/workspaces/migrate') && migrate[path.slice('/rest/workspaces/migrate'.length)]) return json(response, 200, migrate[path.slice('/rest/workspaces/migrate'.length)]);
  if (path === '/wfs' && url.searchParams.get('TYPENAMES') === 'migrate:roads') { response.writeHead(200, { 'content-type': 'application/xml' }); return response.end('<wfs:FeatureCollection xmlns:wfs="http://www.opengis.net/wfs/2.0" numberMatched="3" numberReturned="0"/>'); }
  if (path === '/rest/layers.json') return json(response, 200, { layers: { layer: [{ name: 'topp:layers-1' }] } });
  // 요청 제한(TASTEGEO) — fast 가 든 줄을 문제로 본다.
  if (path === '/admin/state') {
    const state = { schema_version: 1, catalog: { workspaces: { demo: {} }, stores: {}, resources: {}, styles: {}, layers: { 'demo:roads': {} }, layer_groups: {} } };
    if (request.method !== 'POST') return json(response, 200, state);
    request.resume();
    return json(response, 200, { summary: { workspaces: 1, stores: 0, resources: 0, styles: 0, layers: 1, layerGroups: 0 } });
  }
  if (path === '/rest/settings.json') return json(response, 200, { global: { settings: { charset: 'UTF-8' } } });
  if (path === '/rest/settings/contact.json') return json(response, 200, { contact });
  if (path === '/rest/settings/contact' && request.method === 'PUT') {
    const chunks = []; request.on('data', (chunk) => chunks.push(chunk));
    request.on('end', () => { contact = JSON.parse(Buffer.concat(chunks).toString()).contact; response.writeHead(200); response.end(); });
    return;
  }
  if (path === '/admin/cluster') return json(response, 200, { enabled: true, durable: true, node: 'geo-1', version: '1', intervalSeconds: 5, revision: 7, fileRevision: 7, mixedVersions: false, nodes: [{ node: 'geo-1', address: '10.0.0.11:8081', ready: true, version: '1', revision: 7, checked: 1796335327, responding: true }, { node: 'geo-2', address: '10.0.0.12:8081', ready: false, version: '1', revision: 7, checked: 1796335327, responding: true }] });
  if (path === '/admin/control-flow') {
    const answer = () => json(response, 200, {
      configurable: true, file: 'controlflow.properties', text: flowText, timeoutSeconds: null, requestTimeoutSeconds: 60, problems: [],
      rules: flowText.split('\n').filter(Boolean).map((line) => ({ key: line.split('=')[0], kind: 'concurrency', limit: Number(line.split('=')[1]), active: 2, waiting: 1, refused: 0 })),
    });
    if (request.method !== 'PUT') return answer();
    const chunks = []; request.on('data', (chunk) => chunks.push(chunk));
    request.on('end', () => {
      const sent = JSON.parse(Buffer.concat(chunks).toString());
      const at = sent.text.split('\n').findIndex((line) => line.includes('fast'));
      if (at >= 0) return json(response, 422, { problems: [{ line: at + 1, text: '', code: 'number' }] });
      if (sent.previous !== flowText) return json(response, 409, 'changed');
      flowText = sent.text; answer();
    });
    return;
  }
  if (path === '/rest/about/version.json') return json(response, 200, { about: { resource: [{ '@name': 'GeoServer', Version: '2.27.1', 'Git-Revision': 'abc123' }] } });
  // 데이터 폴더 둘러보기(GeoServer 꼴 link.type) · 저장소 만들기(받은 문서를 찍고 201)
  const tree = { '': ['vectors/', 'rasters/', 'readme.txt'], 'vectors': ['roads/', 'demo.gpkg'], 'vectors/roads': ['roads.shp', 'roads.dbf', 'rivers.shp'], 'rasters': ['dem.tif'] };
  if (path === '/rest/resource' || path.startsWith('/rest/resource/')) {
    const key = decodeURIComponent(path.slice('/rest/resource'.length).replace(/^\//, ''));
    const at = key.lastIndexOf('/');
    if (tree[key.slice(0, Math.max(0, at))]?.includes(key.slice(at + 1))) { response.writeHead(200, { 'content-type': 'application/octet-stream' }); return response.end(`mock ${key}`); }
    if (!(key in tree)) return json(response, 404, { error: 'missing' });
    return json(response, 200, { ResourceDirectory: { name: key || '/', children: { child: tree[key].map((name) => name.endsWith('/') ? { name: name.slice(0, -1), link: { type: 'application/json' } } : { name, link: { type: 'application/octet-stream' } }) } } });
  }
  // 사용자 · 그룹 · 역할(/rest/security/usergroup · roles) — 목록과 바꾸기(받은 것을 찍고 201).
  if (request.method === 'GET' && path === '/rest/security/roles.json') return json(response, 200, { roles: ['ADMIN', 'ROLE_ANALYST'] });
  if (request.method === 'GET' && path === '/rest/security/usergroup/users.json') return json(response, 200, { users: [{ userName: 'admin', enabled: true }] });
  if (request.method === 'GET' && path === '/rest/security/usergroup/groups.json') return json(response, 200, { groups: ['analysts'] });
  if (request.method === 'GET' && path === '/rest/security/roles/user/admin.json') return json(response, 200, { roles: ['ADMIN'] });
  if (request.method === 'GET' && path === '/rest/security/usergroup/user/admin/groups.json') return json(response, 200, { groups: [] });
  if (request.method === 'GET' && path === '/rest/security/roles/group/analysts.json') return json(response, 200, { roles: ['ROLE_ANALYST'] });
  if (request.method === 'POST' && (path.startsWith('/rest/security/usergroup/') || path.startsWith('/rest/security/roles/'))) {
    let body = ''; request.on('data', (chunk) => { body += chunk; });
    request.on('end', () => { console.log('SECURITY', path, body.replace(/"password":"[^"]*"/, '"password":"…"')); response.writeHead(201); response.end(); });
    return;
  }
  // 데이터 접근 규칙(/rest/security/acl/layers) — 목록과 더하기(받은 것을 찍고 200).
  if (request.method === 'GET' && path === '/rest/security/acl/layers.json') return json(response, 200, { '*.*.r': '*', 'topp.*.r': 'ROLE_AUTHENTICATED' });
  if (request.method === 'POST' && path === '/rest/security/acl/layers.json') {
    let body = ''; request.on('data', (chunk) => { body += chunk; });
    request.on('end', () => { console.log('ACL', body); response.writeHead(200); response.end(); });
    return;
  }
  // 지도 인쇄(TASTEGEO) — 받은 문서의 축척 · 해상도를 머리글로 돌려주는 빈 PDF.
  if (request.method === 'POST' && path === '/rest/print') {
    let body = ''; request.on('data', (chunk) => { body += chunk; });
    request.on('end', () => {
      const sent = JSON.parse(body);
      response.writeHead(200, { 'content-type': 'application/pdf', 'x-print-scale': String(sent.scale ?? 1000), 'x-print-dpi': String(sent.dpi) });
      response.end(Buffer.from(['%PDF-1.4', '%%EOF'].join(String.fromCharCode(10))));
    });
    return;
  }
  // OGC API(TASTEGEO) — 화면 시험용 최소 문서.
  // CSW — 검색어가 없으면 두 건, 있으면 그 말이 든 것만.
  if (path === '/csw') {
    response.writeHead(200, { 'content-type': 'application/xml' });
    if (url.searchParams.get('request') === 'GetCapabilities') return response.end('<csw:Capabilities><ows:Operation name="GetRecords"><ows:Get xlink:href="http://mock/csw"/></ows:Operation></csw:Capabilities>');
    const asked = url.searchParams.get('constraint') ?? '';
    const found = ['topp:states', 'sf:roads'].filter((id) => !asked || asked.includes(`%${id.split(':')[1]}%`));
    return response.end(`<csw:GetRecordsResponse><csw:SearchResults numberOfRecordsMatched="${found.length}">${found.map((id) => `<csw:Record><dc:identifier>${id}</dc:identifier><dc:title>제목 ${id}</dc:title><dct:references scheme="OGC:WMS">http://mock/wms</dct:references></csw:Record>`).join('')}</csw:SearchResults></csw:GetRecordsResponse>`);
  }
  if (path === '/ogc/features/v1') return json(response, 200, { links: [{ href: 'http://mock/ogc/features/v1', rel: 'self' }] });
  if (path === '/ogc/tiles/v1') return json(response, 200, { links: [{ href: 'http://mock/ogc/tiles/v1', rel: 'self' }] });
  if (path === '/ogc/styles/v1') return json(response, 200, { links: [{ href: 'http://mock/ogc/styles/v1', rel: 'self' }] });
  if (path === '/ogc/features/v1/collections') return json(response, 200, { collections: [{ id: 'topp:states', title: 'USA Population', extent: { spatial: { bbox: [[-124.7, 24.9, -66.9, 49.3]] } } }] });
  if (path === '/ogc/styles/v1/styles') return json(response, 200, { styles: [{ id: 'population' }, { id: 'polygon' }] });
  if (path === '/ogc/features/v1/collections/topp:states/items') return json(response, 200, { type: 'FeatureCollection', numberMatched: 49, features: [{ type: 'Feature', id: 'states.1', properties: { STATE_NAME: 'Illinois' }, geometry: null }] });
  // 데이터 올리기 — 올린 파일 크기와 경로를 찍고 만든 저장소 · 레이어를 돌려준다.
  if (request.method === 'PUT' && /\/file\.(shp|gpkg|geotiff)$/.test(path)) {
    let size = 0; request.on('data', (chunk) => { size += chunk.length; });
    request.on('end', () => {
      console.log('UPLOAD', path, size);
      const store = decodeURIComponent(path.split('/')[5]);
      if (path.includes('/coveragestores/')) return json(response, 201, { store, coverages: [store] });
      json(response, 201, { store, featureTypes: ['roads'] });
    });
    return;
  }
  // SQL 미리 실행(TASTEGEO 확장) — SQL 에 missing 이 들어 있으면 DB 오류처럼 400.
  // 데이터 추출(WPS gs:Download) — 백그라운드 실행을 받고, 끝난 상태와 파일을 돌려준다.
  if (request.method === 'POST' && path === '/wps') {
    let body = ''; request.on('data', (chunk) => { body += chunk; });
    request.on('end', () => {
      if (!body.includes('gs:Download')) { response.writeHead(400); response.end(); return; }
      response.writeHead(200, { 'content-type': 'application/xml' });
      response.end('<wps:ExecuteResponse xmlns:wps="http://www.opengis.net/wps/1.0.0" statusLocation="http://mock/wps?service=WPS&amp;request=GetExecutionStatus&amp;executionId=ex-1"><wps:Status><wps:ProcessAccepted>ok</wps:ProcessAccepted></wps:Status></wps:ExecuteResponse>');
    });
    return;
  }
  if (path === '/rest/wps/executions/ex-1') { response.writeHead(200, { 'content-type': 'application/xml' }); return response.end('<wps:ExecuteResponse xmlns:wps="http://www.opengis.net/wps/1.0.0" statusLocation="http://mock/wps?executionId=ex-1"><wps:Status><wps:ProcessSucceeded>ok</wps:ProcessSucceeded></wps:Status></wps:ExecuteResponse>'); }
  if (request.method === 'POST' && path.endsWith('/sqlview-preview.json')) {
    let body = ''; request.on('data', (chunk) => { body += chunk; });
    request.on('end', () => {
      if (body.includes('missing')) return json(response, 400, { message: 'column "missing" does not exist' });
      json(response, 200, { columns: [{ name: 'name', type: 'text' }, { name: 'geom', type: 'geometry' }], rows: [['Seoul', 'POINT(127 37.5)'], ['Busan', null]] });
    });
    return;
  }
  if (request.method === 'POST' && path.startsWith('/rest/workspaces/')) {
    let body = ''; request.on('data', (chunk) => { body += chunk; });
    request.on('end', () => { console.log('POST', path, body.slice(0, 160).replace(/\s+/g, ' ')); if (path.includes('/styles')) globalThis.previewMade = true; response.writeHead(201); response.end(); });
    return;
  }
  // 타일 캐시 확인용: GeoWebCache 쓰기 요청을 찍고 200
  if (request.method === 'POST' && path.startsWith('/gwc/rest/')) {
    let body = ''; request.on('data', (chunk) => { body += chunk; });
    request.on('end', () => { console.log('GWC', path, request.headers['content-type'], body.slice(0, 200)); response.writeHead(200); response.end(); });
    return;
  }
  // 스타일 편집기 확인용: SLD 원문 · 스타일 수정/지우기(받은 것을 찍는다)
  if (request.method === 'GET' && path.endsWith('.sld')) { response.writeHead(200, { 'content-type': 'application/vnd.ogc.sld+xml' }); return response.end('<?xml version="1.0" encoding="UTF-8"?>\n<StyledLayerDescriptor version="1.0.0" xmlns="http://www.opengis.net/sld"><NamedLayer><Name>point</Name><UserStyle><FeatureTypeStyle><Rule><PointSymbolizer/></Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>\n'); }
  if (request.method === 'PUT' || request.method === 'DELETE') {
    let body = ''; request.on('data', (chunk) => { body += chunk; });
    request.on('end', () => {
      console.log(request.method, path, body.slice(0, 80).replace(/\s+/g, ' '));
      const missing = request.method === 'PUT' && path.includes('tastegeo-admin-preview') && !globalThis.previewMade;
      if (request.method === 'DELETE') globalThis.previewMade = false;
      response.writeHead(missing ? 404 : 200); response.end();
    });
    return;
  }
  // 레이어 상세 확인용: 레이어 문서 · WMS Capabilities · WFS GeoJSON · 지도/범례 그림
  const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');
  const q = Object.fromEntries([...url.searchParams].map(([k, v]) => [k.toUpperCase(), v]));
  if (path === '/wps' && q.REQUEST === 'GetExecutionResult') { response.writeHead(200, { 'content-type': 'application/zip', 'content-disposition': 'attachment; filename=layers-1.zip' }); return response.end('PK-mock'); }
  if (path === '/rest/workspaces/topp/layers/layers-1.json') return json(response, 200, { layer: { name: 'layers-1', type: 'VECTOR', defaultStyle: { name: 'line' }, styles: { style: [{ name: 'topp:thick' }] }, resource: { '@class': 'featureType', name: 'topp:layers-1' }, queryable: true } });
  if (path === '/wms' && q.REQUEST === 'GetCapabilities') { response.writeHead(200, { 'content-type': 'application/xml' }); return response.end('<WMS_Capabilities version="1.3.0" xmlns="http://www.opengis.net/wms"><Capability><Layer><Title>root</Title><Layer queryable="1"><Name>topp:layers-1</Name><Title>도로망</Title><Abstract>시험용 도로 레이어</Abstract><KeywordList><Keyword>roads</Keyword><Keyword>도로</Keyword></KeywordList><CRS>EPSG:4326</CRS><CRS>EPSG:3857</CRS><CRS>EPSG:5186</CRS><EX_GeographicBoundingBox><westBoundLongitude>126.8</westBoundLongitude><eastBoundLongitude>127.2</eastBoundLongitude><southBoundLatitude>37.4</southBoundLatitude><northBoundLatitude>37.7</northBoundLatitude></EX_GeographicBoundingBox><Dimension name="time" units="ISO8601" default="2026-10-02T00:00:00.000Z">2026-10-01T00:00:00.000Z,2026-10-02T00:00:00.000Z</Dimension><Style><Name>line</Name><Title>기본 선</Title></Style></Layer></Layer></Capability></WMS_Capabilities>'); }
  if (path === '/wms' && (q.REQUEST === 'GetMap' || q.REQUEST === 'GetLegendGraphic')) { response.writeHead(200, { 'content-type': 'image/png' }); return response.end(png); }
  // 피처 편집(WFS-T) 확인용: 스키마(XSD) · 지도 좌표계 피처 · Transaction(받은 것을 찍고 개수를 센다).
  // 저장 복구(TASTEGEO) — 세대 확인과 이전 결과 없음(202)만 답하고, 실행은 아래 Transaction 과 같다.
  const operation = request.method === 'POST' && path.startsWith('/rest/feature-edit-operations/');
  if (operation && request.headers['x-tastegeo-edit-mode'] !== 'execute') {
    request.resume();
    if (request.headers['x-tastegeo-edit-mode'] === 'lookup') { response.writeHead(202); return response.end(); }
    return json(response, 200, { generation: '00000000-0000-4000-8000-000000000001', targetNamespace: '0'.repeat(64) });
  }
  if (operation || (path === '/wfs' && request.method === 'POST')) {
    let body = ''; request.on('data', (chunk) => { body += chunk; });
    request.on('end', () => {
      // 끊긴 상류 응답에서도 화면이 저장 대기 목록을 보존하는지 확인한다.
      // 실제 잠금 경쟁은 격리 PostGIS 시나리오에서 검증한다. 이 fixture는 응답 손상 UI 회귀의 lease 요청을 받는다.
      if (body.includes('<wfs:LockFeature')) {
        response.writeHead(200, { 'content-type': 'application/xml' });
        response.end('<wfs:LockFeatureResponse xmlns:wfs="http://www.opengis.net/wfs/2.0" lockId="mock-edit-lease"><wfs:FeaturesLocked/></wfs:LockFeatureResponse>');
        return;
      }
      // 저장 직전에 잠근 피처를 다시 읽는다.
      if (body.includes('<wfs:GetFeature')) return json(response, 200, { type: 'FeatureCollection', features: editFeatures.filter((one) => body.includes(`"${one.id}"`)) });
      if (body.includes('__truncated_save__')) {
        response.writeHead(200, { 'content-type': 'application/xml' });
        response.end('<wfs:TransactionResponse><wfs:TransactionSummary><wfs:totalUpdated>1</wfs:totalUpdated>');
        return;
      }
      console.log('WFST', body);
      const count = (name) => (body.match(new RegExp(`<wfs:${name}[ >]`, 'g')) ?? []).length;
      const inserted = (body.match(/<wfs:Insert>([\s\S]*?)<\/wfs:Insert>/)?.[1].match(/<f:layers-1>/g) ?? []).length;
      response.writeHead(200, { 'content-type': 'application/xml' });
      response.end(`<wfs:TransactionResponse xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" version="2.0.0"><wfs:TransactionSummary><wfs:totalInserted>${inserted}</wfs:totalInserted><wfs:totalUpdated>${count('Update')}</wfs:totalUpdated><wfs:totalReplaced>0</wfs:totalReplaced><wfs:totalDeleted>${count('Delete')}</wfs:totalDeleted></wfs:TransactionSummary></wfs:TransactionResponse>`);
    });
    return;
  }
  if (path === '/wfs' && q.REQUEST === 'DescribeFeatureType' && q.TYPENAMES === 'topp:layers-1') {
    response.writeHead(200, { 'content-type': 'application/gml+xml; version=3.2' });
    return response.end('<xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:topp="http://www.openplans.org/topp" targetNamespace="http://www.openplans.org/topp" elementFormDefault="qualified"><xsd:complexType name="layers-1Type"><xsd:complexContent><xsd:extension base="gml:AbstractFeatureType"><xsd:sequence><xsd:element maxOccurs="1" minOccurs="0" name="the_geom" nillable="true" type="gml:MultiLineStringPropertyType"/><xsd:element maxOccurs="1" minOccurs="0" name="name" nillable="true" type="xsd:string"/><xsd:element maxOccurs="1" minOccurs="0" name="lanes" nillable="true" type="xsd:int"/><xsd:element maxOccurs="1" minOccurs="0" name="toll" nillable="true" type="xsd:boolean"/></xsd:sequence></xsd:extension></xsd:complexContent></xsd:complexType><xsd:element name="layers-1" substitutionGroup="gml:AbstractFeature" type="topp:layers-1Type"/></xsd:schema>');
  }
  if (path === '/wfs' && q.REQUEST === 'GetFeature' && q.SRSNAME === 'EPSG:3857') {
    const ids = q.RESOURCEID ? q.RESOURCEID.split(',') : null;
    return json(response, 200, { type: 'FeatureCollection', features: ids ? editFeatures.filter((one) => ids.includes(one.id)) : editFeatures });
  }
  if (path === '/wfs' && q.REQUEST === 'GetFeature') {
    if (q.TYPENAMES !== 'topp:layers-1') { response.writeHead(400, { 'content-type': 'application/xml' }); return response.end('<ows:ExceptionReport><ows:Exception><ows:ExceptionText>Unknown type</ows:ExceptionText></ows:Exception></ows:ExceptionReport>'); }
    return json(response, 200, { type: 'FeatureCollection', numberMatched: 42, features: [{ type: 'Feature', id: 'layers-1.1', properties: { name: '강변북로', lanes: 4 }, geometry: { type: 'LineString', coordinates: [] } }, { type: 'Feature', id: 'layers-1.2', properties: { name: '올림픽대로', lanes: 6, toll: false }, geometry: { type: 'LineString', coordinates: [] } }] });
  }
  // 주제도 분류(sldService) — 두 계급으로 나눈 결과.
  if (/^\/rest\/sldservice\/[^/]+\/classify\.json$/.test(path)) {
    const sld = '<StyledLayerDescriptor version="1.0.0" xmlns="http://www.opengis.net/sld" xmlns:ogc="http://www.opengis.net/ogc"><NamedLayer><Name>layers-1_lanes</Name><UserStyle><Name>layers-1_lanes</Name><FeatureTypeStyle><Rule><Name>class-1</Name><LineSymbolizer><Stroke><CssParameter name="stroke">#fee5d9</CssParameter></Stroke></LineSymbolizer></Rule><Rule><Name>class-2</Name><LineSymbolizer><Stroke><CssParameter name="stroke">#a50f15</CssParameter></Stroke></LineSymbolizer></Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>';
    return json(response, 200, { attribute: q.attribute, method: q.method, geometry: 'line', rules: [{ title: '4 – 5', filter: '"lanes" >= 4 AND "lanes" < 5', color: '#fee5d9', count: 1 }, { title: '5 – 6', filter: '"lanes" >= 5 AND "lanes" <= 6', color: '#a50f15', count: 1 }], sld });
  }
  if (path === '/rest/styles.json') return json(response, 200, { styles: { style: [{ name: 'point' }, { name: 'line' }, { name: 'polygon' }] } });
  // 전역 레이어 그룹(/rest/layergroups) — 여러 워크스페이스의 레이어를 담는다.
  if (path === '/rest/layergroups.json') return json(response, 200, { layerGroups: { layerGroup: [{ name: 'overview' }] } });
  if (path === '/rest/layergroups/overview.json') return json(response, 200, { layerGroup: { name: 'overview', title: '전체 보기', publishables: { published: [{ '@type': 'layer', name: 'topp:layers-1' }, { '@type': 'layer', name: 'sf:layers-2' }] }, styles: { style: ['', ''] } } });
  if (path === '/rest/workspaces.json') return json(response, 200, { workspaces: { workspace: [{ name: 'topp', href: 'x' }, { name: 'sf', href: 'y' }] } });
  if (/^\/rest\/workspaces\/[^/]+\/(datastores|layers|styles)\.json$/.test(path)) {
    const kind = path.split('/')[4].replace('.json', '');
    const wrap = { datastores: ['dataStores', 'dataStore'], layers: ['layers', 'layer'], styles: ['styles', 'style'] }[kind];
    return json(response, 200, { [wrap[0]]: { [wrap[1]]: [{ name: `${kind}-1` }, { name: `${kind}-2` }] } });
  }
  if (/^\/rest\/workspaces\/[^/]+\/datastores\/[^/]+\/featuretypes\.json$/.test(path)) return json(response, 200, { featureTypes: { featureType: [{ name: 'roads' }, { name: 'rivers' }] } });
  const detail = path.match(/^\/rest\/.+\/([^/]+)\.json$/);
  if (detail && !path.endsWith('s.json')) return json(response, 200, { item: { name: decodeURIComponent(detail[1]), source: 'mock' } });
  if (path === '/rest/about/status.json' || path === '/rest/about/system-status.json') return json(response, 200, { metrics: { metric: [] } });
  // 지표 · 레이어별 통계(TASTEGEO 꼴) — 모니터링 화면 시험용.
  if (path === '/metrics') { response.writeHead(200, { 'content-type': 'text/plain' }); return response.end([
    'geoserver_requests_total 12',
    'geoserver_requests_by_result_total{service="wms",outcome="success"} 10',
    'geoserver_requests_by_result_total{service="wms",outcome="server_error"} 2',
    'geoserver_request_duration_seconds_sum{service="wms"} 0.6',
    'geoserver_request_duration_seconds_count{service="wms"} 12',
  ].join('\n') + '\n'); }
  if (path === '/admin/stats') return json(response, 200, { layers: [{ name: 'topp:layers-1', requests: 12, clientErrors: 0, serverErrors: 2, durationMicros: 600000, maxMicros: 250000, cacheHits: 3, cacheMisses: 1 }], slow: [{ atMs: Date.now(), requestId: 'e2e-slow-1', service: 'WMS', operation: 'GetMap', layers: ['topp:layers-1'], status: 200, micros: 250000 }], limits: { layers: 500, slow: 20 } });
  // 타일 격자 확인용(TASTEGEO 꼴): 목록과 격자 하나.
  if (path === '/gwc/rest/layers.json') return json(response, 200, ['topp:layers-1']);
  if (path === '/gwc/rest/seed.json') return json(response, 200, { 'long-array-array': [] });
  if (path === '/gwc/rest/gridsets.json') return json(response, 200, ['EPSG:900913', 'city-5186']);
  if (path === '/gwc/rest/gridsets/EPSG:900913.json') return json(response, 200, { gridSet: { name: 'EPSG:900913', epsg: 3857, originX: -20037508.342789244, originY: -20037508.342789244, tilesWide: 1, tilesHigh: 1, resolution: 156543.03392804097, maxLevel: 30, builtin: true } });
  if (path === '/gwc/rest/gridsets/city-5186.json') return json(response, 200, { gridSet: { name: 'city-5186', epsg: 5186, originX: -30000, originY: -60000, tilesWide: 1, tilesHigh: 1, resolution: 2048, maxLevel: 12, builtin: false } });
  // 벡터 타일 확인용: 캐시 설정에 MVT 형식, GetTile(MVT)은 빈 레이어 하나짜리 타일.
  if (path === '/gwc/rest/layers/topp:layers-1.json') return json(response, 200, { GeoServerLayer: { name: 'topp:layers-1', mimeFormats: ['image/png', 'application/vnd.mapbox-vector-tile'], gridSubsets: [{ gridSetName: 'EPSG:900913' }] } });
  if (path === '/gwc/service/wmts' && q.FORMAT === 'application/vnd.mapbox-vector-tile') { response.writeHead(200, { 'content-type': 'application/vnd.mapbox-vector-tile' }); return response.end(Buffer.from([0x1a, 0x08, 0x78, 0x02, 0x0a, 0x01, 0x61, 0x28, 0x80, 0x20])); }
  if (['/wms', '/wfs', '/wcs', '/gwc/service/wmts'].includes(path)) { response.writeHead(200, { 'content-type': 'application/xml' }); return response.end('<Capabilities/>'); }
  return json(response, 404, { error: 'not found' });
}).listen(Number(process.env.E2E_MOCK_PORT ?? 6799), '127.0.0.1', () => console.log(`mock geoserver on ${process.env.E2E_MOCK_PORT ?? 6799}`));
