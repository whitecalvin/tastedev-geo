import assert from 'node:assert/strict';
import { test } from 'node:test';
import { NextRequest } from 'next/server';
import { proxy } from '../proxy';

test('route data uses the URL binding and rejects an ambiguous binding without falling back', () => {
 let r=proxy(new NextRequest('https://admin.test/admin/map-preview?__connection=b',{headers:{host:'admin.test','x-tastegeo-connection':'forged'}}));
 assert.equal(r.headers.get('x-middleware-request-x-tastegeo-connection'),'b');
 r=proxy(new NextRequest('https://admin.test/admin/map-preview?__connection=a&__connection=b',{headers:{host:'admin.test',referer:'https://admin.test/admin/map-preview?__connection=c'}}));
 assert.equal(r.headers.get('x-middleware-request-x-tastegeo-connection'),'');
});
test('legacy navigation inherits the page connection without leaking internal RSC parameters', () => {
 const r=proxy(new NextRequest('https://admin.test/admin/catalog/layers?workspace=ne&_rsc=internal',{headers:{host:'admin.test',referer:'https://admin.test/admin/map-preview?__connection=b'}}));
 const url=new URL(r.headers.get('location')!);assert.equal(url.searchParams.get('__connection'),'b');assert.equal(url.searchParams.has('_rsc'),false);
 const app=proxy(new NextRequest('https://admin.test/admin/servers',{headers:{host:'admin.test',referer:'https://admin.test/admin/map-preview?__connection=b'}}));assert.equal(app.headers.has('location'),false);
});
