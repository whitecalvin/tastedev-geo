import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { prepareRestSample, restReference, restSamples, safeSampleText, sampleCurl } from '@/lib/help/rest-api';
import { itemOfPath } from '@/lib/navigation';

const params = { workspace: 'rest_sample', store: 'postgis', name: 'features', newName: 'rest_sample_renamed' };
describe('REST help contracts', () => {
  it('binds every executable sample to a registered native route and method', () => {
    assert.equal(restReference.routes.length, 195);
    assert.equal(new Set(restSamples.map(one => one.id)).size, restSamples.length);
    const pattern = (path: string) => path.replace(/\{\w+\}(?:\.json)?/g, '{parameter}');
    for (const sample of restSamples) assert(restReference.routes.some(route => pattern(route.path) === pattern(sample.path) && route.methods.includes(sample.method)), sample.id);
    assert.equal(itemOfPath('/admin/help/rest-api')?.label, 'REST API 문서');
  });
  it('allows viewer reads but refuses mutations and unsupported methods/targets', () => {
    assert.equal(prepareRestSample({ sample: 'workspaces', params }, 'viewer', 'GET').method, 'GET');
    for (const role of ['viewer', 'editor'] as const) assert.throws(() => prepareRestSample({ sample: 'catalog-mode', params }, role, 'GET'), /FORBIDDEN_ROLE/);
    assert.equal(prepareRestSample({ sample: 'catalog-mode', params }, 'admin', 'GET').path, '/rest/security/acl/catalog.json');
    for (const id of ['create-workspace', 'rename-workspace', 'delete-workspace']) assert.throws(() => prepareRestSample({ sample: id, params, confirmMutation: true }, 'viewer', 'POST'), /FORBIDDEN_ROLE/);
    assert.throws(() => prepareRestSample({ sample: 'delete-workspace', params }, 'admin', 'POST'), /실제 서버 변경/);
    assert.throws(() => prepareRestSample({ sample: 'delete-workspace', params, confirmMutation: true }, 'admin', 'GET'), /방식/);
    assert.throws(() => prepareRestSample({ sample: '/rest/reload', params }, 'admin', 'POST'), /지원하지/);
  });
  it('encodes valid resource names and rejects traversal, URL and shell injection', () => {
    assert.match(prepareRestSample({ sample: 'workspace', params: { workspace: '한국_지도' } }, 'viewer', 'GET').path, /%ED/);
    for (const id of ['workspace', 'rename-workspace', 'delete-workspace']) assert(prepareRestSample({ sample: id, params, confirmMutation: true }, 'editor', id === 'workspace' ? 'GET' : 'POST').path.endsWith('.json'));
    for (const workspace of ['..', '../workspaces', 'https://foreign', '%2e%2e', 'a?recurse=true', 'a/b', 'x$(bad)', 'a#fragment', 'a'.repeat(81)]) assert.throws(() => prepareRestSample({ sample: 'workspace', params: { workspace } }, 'admin', 'GET'));
    assert.equal(prepareRestSample({ sample: 'rename-workspace', params, confirmMutation: true }, 'editor', 'POST').body, '{"workspace":{"name":"rest_sample_renamed"}}');
  });
  it('redacts nested credentials, GeoServer key/value entries and partial JSON', () => {
    const text = safeSampleText(JSON.stringify({ password: 'never-show', entries: [{ key: 'passwd', value: 'never-show' }, { '@key': 'token', '$': 'never-show' }], url: 'postgresql://u:never-show@localhost/db', other: 'visible' }));
    assert(!text.includes('never-show')); assert(text.includes('visible'));
    assert(!safeSampleText('{"access_token":"never-show').includes('never-show'));
  });
  it('uses environment placeholders instead of any connection secret in curl', () => {
    const curl = sampleCurl('/rest/workspaces.json', 'POST', '{"workspace":{"name":"sample"}}');
    assert(curl.includes('$TASTEGEO_TOKEN') && curl.includes('$TASTEGEO_URL'));
    assert(curl.includes('Content-Type: application/json'));
  });
});


describe('workspace service samples', () => {
  it('binds service and workspace, requires privileged confirmation and uses typed version objects', () => {
    for (const service of ['wms', 'wfs', 'wcs']) {
      for (const operation of ['disable', 'inherit']) {
        const sample = `workspace-service-${service}-${operation}`;
        for (const role of ['viewer', 'editor'] as const) assert.throws(() => prepareRestSample({ sample, params, confirmMutation: true }, role, 'POST'), /FORBIDDEN_ROLE/);
        assert.throws(() => prepareRestSample({ sample, params }, 'admin', 'POST'), /실제 서버 변경/);
        const request = prepareRestSample({ sample, params, confirmMutation: true }, 'admin', 'POST');
        assert.equal(request.path, `/rest/services/${service}/workspaces/rest_sample/settings.json`);
        if (operation === 'disable') {
          const body = JSON.parse(request.body!)[service];
          assert.equal(body.name, service.toUpperCase());
          assert.equal(body.disabledVersions['org.geotools.util.Version'].length, 1);
        } else assert.equal(request.body, undefined);
      }
    }
  });
});
