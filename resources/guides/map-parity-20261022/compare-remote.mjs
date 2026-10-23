import { readFileSync } from 'node:fs';
import { createHash, createDecipheriv } from 'node:crypto';
function env(path) {
  const result = {};
  for (const line of readFileSync(path, 'utf8').split(/\r?\n/)) {
    const m = line.trim().match(/^(?:export\s+)?([A-Za-z_][A-Za-z_0-9]*)=(.*)$/);
    if (m) result[m[1]] = m[2].replace(/^(['"])(.*)\1$/, '$2');
  }
  return result;
}
const admin = env('/etc/tastegeo/admin.env');
const stored = JSON.parse(readFileSync(admin.TASTEGEO_ADMIN_SERVERS_FILE));
function open(sealed) {
  const [v, iv, data, tag] = sealed.split('.'); if (v !== 'v1') throw Error('Unsupported stored secret');
  const key = createHash('sha256').update('tastegeo-admin-servers\0' + admin.TASTEGEO_ADMIN_SESSION_SECRET).digest();
  const d = createDecipheriv('aes-256-gcm', key, Buffer.from(iv, 'base64url')); d.setAuthTag(Buffer.from(tag, 'base64url'));
  return Buffer.concat([d.update(Buffer.from(data, 'base64url')), d.final()]).toString();
}
const native = { kind: 'tastegeo', baseUrl: admin.TASTEGEO_BASE_URL, auth: 'Bearer ' + admin.TASTEGEO_BEARER_TOKEN };
if (stored.defaultOverride) throw Error('Default override requires explicit fixture binding');
const saved = stored.servers.find(s => s.kind === 'geoserver'); if (!saved) throw Error('Reference connection missing');
const reference = { kind: 'geoserver', baseUrl: saved.baseUrl, auth: saved.authMode === 'basic' ? 'Basic ' + Buffer.from(saved.username + ':' + open(saved.secret)).toString('base64') : 'Bearer ' + open(saved.secret) };
const targets = [native, reference], results = { at: new Date().toISOString(), targets: targets.map(t => ({ kind: t.kind, baseUrl: t.baseUrl })), metadata: [], cases: [] };
const sha = x => createHash('sha256').update(x).digest('hex');
async function get(t, path, query) {
  const url = t.baseUrl.replace(/\/$/, '') + path + (query ? '?' + new URLSearchParams(query) : '');
  const r = await fetch(url, { headers: { authorization: t.auth }, signal: AbortSignal.timeout(45000), redirect: 'error' });
  const bytes = Buffer.from(await r.arrayBuffer()), type = r.headers.get('content-type');
  return { status: r.status, contentType: type, sha256: sha(bytes), ...(type?.includes('image/png') ? { pngBase64: bytes.toString('base64') } : { body: bytes.toString('utf8') }) };
}
if (process.argv.includes('--raster')) {
  const output = { at: new Date().toISOString(), styles: [], probes: [] };
  for (const t of targets) output.styles.push({ kind: t.kind, style: await get(t, '/rest/styles/line.sld') });
  const x = 47.9781881 * Math.PI / 180 * 6378137, y = Math.log(Math.tan((90 + 7.99708324) * Math.PI / 360)) * 6378137, half = 123522.23770884424 / 2;
  for (const style of ['', 'line']) {
    const query = { SERVICE: 'WMS', VERSION: '1.3.0', REQUEST: 'GetMap', LAYERS: 'ne:boundary_lines', STYLES: style, CRS: 'EPSG:3857', BBOX: [x-half,y-half,x+half,y+half].join(','), WIDTH: '101', HEIGHT: '101', FORMAT: 'image/png', TRANSPARENT: 'true', FORMAT_OPTIONS: 'antialias:none' };
    const item = { name: `no-antialias-${style || 'default'}`, query, responses: [] };
    for (const t of targets) item.responses.push({ kind: t.kind, map: await get(t, '/wms', query) });
    output.probes.push(item);
  }
  await new Promise(resolve => process.stdout.write(JSON.stringify(output) + '\n', resolve));
  process.exit(0);
}
if (process.argv.includes('--followup')) {
  const output = { at: new Date().toISOString(), metadata: [], probes: [] };
  for (const t of targets) {
    const m = { kind: t.kind, requests: {} };
    for (const path of ['/rest/workspaces/ne/layers/boundary_lines.json', '/rest/workspaces/ne/datastores/NaturalEarth/featuretypes/boundary_lines.json']) m.requests[path] = await get(t, path);
    m.wfsAll = await get(t, '/wfs', { service: 'WFS', version: '2.0.0', request: 'GetFeature', typeNames: 'ne:boundary_lines', count: '1000', outputFormat: 'application/json', srsName: 'EPSG:4326' });
    output.metadata.push(m);
  }
  const x = 47.9781881 * Math.PI / 180 * 6378137, y = Math.log(Math.tan((90 + 7.99708324) * Math.PI / 360)) * 6378137, half = 123522.23770884424 / 2;
  const base = { SERVICE: 'WMS', VERSION: '1.3.0', LAYERS: 'ne:boundary_lines', STYLES: '', CRS: 'EPSG:3857', BBOX: [x-half,y-half,x+half,y+half].join(','), WIDTH: '101', HEIGHT: '101', FORMAT: 'image/png', TRANSPARENT: 'true' };
  for (const style of ['', 'line']) for (const buffer of ['0','5']) {
    const query = { ...base, STYLES: style, REQUEST: 'GetFeatureInfo', QUERY_LAYERS: 'ne:boundary_lines', INFO_FORMAT: 'application/json', FEATURE_COUNT: '10', I: '50', J: '50', BUFFER: buffer };
    const item = { name: `style-${style || 'default'}-buffer-${buffer}`, query, responses: [] };
    for (const t of targets) item.responses.push({ kind: t.kind, info: await get(t, '/wms', query) });
    output.probes.push(item);
  }
  for (const style of ['', 'line']) {
    const query = { ...base, STYLES: style, REQUEST: 'GetMap' };
    const item = { name: `map-${style || 'default'}`, query, responses: [] };
    for (const t of targets) item.responses.push({ kind: t.kind, map: await get(t, '/wms', query) });
    output.probes.push(item);
  }
  await new Promise(resolve => process.stdout.write(JSON.stringify(output) + '\n', resolve));
  process.exit(0);
}
for (const t of targets) {
  const metadata = { kind: t.kind, requests: {} };
  for (const path of ['/rest/about/version.json', '/rest/layers/ne%3Aboundary_lines.json', '/rest/workspaces/ne/datastores.json', '/rest/workspaces/ne/styles/boundary_lines.sld']) metadata.requests[path] = await get(t, path);
  metadata.wfs = await get(t, '/wfs', { service: 'WFS', version: '2.0.0', request: 'GetFeature', typeNames: 'ne:boundary_lines', count: '2', outputFormat: 'application/json', srsName: 'EPSG:4326' });
  results.metadata.push(metadata);
}
const boxes = [
  { name: 'user-tastegeo-position', bbox: [13911288.266297175, 4348775.701884801, 14034810.504006019, 4472297.939593645] },
  { name: 'user-geoserver-position', bbox: [14126574.840435058, 4566983.187803534, 14250097.078143902, 4690505.425512378] },
  { name: 'korea-overview', bbox: [13358338.895192828, 3503549.843504374, 15028131.257091932, 5621521.486192066], width: 960, height: 600 }
];
try {
  const feature = JSON.parse(results.metadata.find(m => m.kind === 'geoserver').wfs.body).features[0];
  let point = feature.geometry.coordinates; while (Array.isArray(point[0])) point = point[0];
  const x = point[0] * Math.PI / 180 * 6378137, y = Math.log(Math.tan((90 + point[1]) * Math.PI / 360)) * 6378137;
  const half = 123522.23770884424 / 2;
  boxes.push({ name: 'reference-feature-positive-control', bbox: [x-half,y-half,x+half,y+half], point4326: point });
} catch(e) { results.positiveControlError = e.message; }
for (const box of boxes) {
  const width = box.width ?? 101, height = box.height ?? 101;
  const common = { SERVICE: 'WMS', VERSION: '1.3.0', LAYERS: 'ne:boundary_lines', STYLES: '', CRS: 'EPSG:3857', BBOX: box.bbox.join(','), WIDTH: String(width), HEIGHT: String(height), FORMAT: 'image/png', TRANSPARENT: 'true' };
  const entry = { ...box, mapQuery: { ...common, REQUEST: 'GetMap' }, infoQuery: { ...common, REQUEST: 'GetFeatureInfo', QUERY_LAYERS: 'ne:boundary_lines', INFO_FORMAT: 'application/json', FEATURE_COUNT: '10', I: String(Math.floor(width / 2)), J: String(Math.floor(height / 2)) }, responses: [] };
  for (const t of targets) entry.responses.push({ kind: t.kind, map: await get(t, '/wms', entry.mapQuery), info: await get(t, '/wms', entry.infoQuery) });
  results.cases.push(entry);
}
console.log(JSON.stringify(results));
