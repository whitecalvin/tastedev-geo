import assert from 'node:assert/strict';
import { test } from 'node:test';
import { bindTabRequest, boundTabHref, requestBinding, unboundParams } from '../lib/servers/tab-binding';
import { tabStateKey } from '../lib/tab-state';
test('tab navigation pins an internal target while retaining the existing state identity', () => {
 const a=boundTabHref('/admin/map-preview?layer=roads','a');
 assert.equal(a,'/admin/map-preview?layer=roads&__connection=a');
 assert.equal(boundTabHref(a,'b'),'/admin/map-preview?layer=roads&__connection=b');
 assert.equal(tabStateKey('a','/admin/map-preview',new URLSearchParams(a.split('?')[1])), 'a|/admin/map-preview?layer=roads');
 assert.equal(unboundParams(new URLSearchParams('__connection=a&workspace=ne')).toString(),'workspace=ne');
 assert.equal(boundTabHref('https://outside.invalid/admin/map-preview','a'),'/admin/workspace');
});
test('an explicit target wins over a different page; empty cannot borrow its target', () => {
 const h=new Headers({host:'admin.test',referer:'https://admin.test/admin/map-preview?__connection=a','x-tastegeo-connection':'b'});
 assert.equal(requestBinding(h),'b');h.set('x-tastegeo-connection','');assert.equal(requestBinding(h),'');h.delete('x-tastegeo-connection');assert.equal(requestBinding(h),'a');
});
test('only unambiguous same-origin page bindings scope legacy requests', () => {
 assert.equal(requestBinding(new Headers({host:'admin.test',referer:'https://other.test/admin/map-preview?__connection=b'})),'');
 assert.equal(requestBinding(new Headers({host:'admin.test',referer:'https://admin.test/admin/map-preview?__connection=a&__connection=b'})),'');
 assert.equal(requestBinding(new Headers({host:'admin.test',referer:'https://admin.test/admin/map-preview'})),null);
 assert.equal(requestBinding(new Headers()),null);
});

test('client requests remain pinned without Referer and never replace explicit cleanup targets', () => {
 const page=new URL('https://admin.test/admin/map-preview?__connection=a');
 assert.equal(new Headers(bindTabRequest('/api/tastegeo/map',undefined,page)?.headers).get('x-tastegeo-connection'),'a');
 const request=new Request('https://admin.test/api/tastegeo/catalog/styles/test',{method:'DELETE',headers:{'x-tastegeo-connection':'b','x-tastegeo-draft-owner':'owner-b'}});
 const init=bindTabRequest(request,{cache:'no-store'},page);
 assert.equal(new Headers(init?.headers).get('x-tastegeo-connection'),'b');assert.equal(new Headers(init?.headers).get('x-tastegeo-draft-owner'),'owner-b');
 assert.equal(bindTabRequest('https://other.test/api/tastegeo/map',undefined,page),undefined);
 assert.equal(bindTabRequest('/api/servers/select',undefined,page),undefined);
});

test('ambiguous page bindings fail closed in browser calls and summary targets agree', () => {
 const page = new URL('https://admin.test/admin/map-preview?__connection=a&__connection=b');
 assert.equal(new Headers(bindTabRequest('/api/tastegeo/map', undefined, page)?.headers).get('x-tastegeo-connection'), '');
 const target = new URL(boundTabHref('/admin/servers/view?id=a', 'b'), 'https://admin.test');
 assert.equal(target.searchParams.get('id'), 'b'); assert.equal(target.searchParams.get('__connection'), 'b');
});
