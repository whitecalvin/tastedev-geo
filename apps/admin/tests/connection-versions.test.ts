import assert from 'node:assert/strict';
import { test } from 'node:test';
import { mkdtempSync, readFileSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { serverStore, toView, defaultConnection, executionConnection, type ConnectionInput } from '../lib/servers/connections';
import { assertConnectionVersion, assertTargetUnchanged } from '../lib/servers/request-version';
import { connectionLease } from '../lib/servers/lease';
import { boundTabHref, bindTabRequest, tabVersion, unboundParams } from '../lib/servers/tab-binding';
const secret = 'isolated-unit-session-secret-never-used-for-login';
const input: ConnectionInput = { name: 'unit A', kind: 'tastegeo', baseUrl: 'http://127.0.0.1:19002', authMode: 'bearer', username: '', secret: 'isolated-unit-credential', timeoutMs: 1000 };
function fixture() {
 const directory = mkdtempSync(join(tmpdir(), 'geo-connection-version-')), path = join(directory, 'servers.json');
 return { directory, path, store: serverStore({ path, sessionSecret: secret }), cleanup: () => rmSync(directory, { recursive: true, force: true }) };
}
test('target identity survives restart and cosmetic changes but never returns after A-B-A edits', () => {
 const f=fixture();try {
  const a=f.store.add(input);assert.match(a.targetVersion!, /^[a-f0-9]{64}$/);
  assert.equal(serverStore({path:f.path,sessionSecret:secret}).get(a.id)?.targetVersion,a.targetVersion);
  const renamed=f.store.update(a.id,{...input,name:'renamed',secret:''},a.revision);
  assert.equal(renamed.targetVersion,a.targetVersion);assert.notEqual(renamed.revision,a.revision);
  assert.deepEqual(executionConnection(renamed),executionConnection(a));
  const b=f.store.update(a.id,{...input,baseUrl:'http://127.0.0.1:19004'},renamed.revision);assert.notEqual(b.targetVersion,a.targetVersion);
  const again=f.store.update(a.id,input,b.revision);assert.notEqual(again.targetVersion,a.targetVersion);assert.notEqual(again.targetVersion,b.targetVersion);
  assert(!JSON.stringify(toView(again)).includes(input.secret));assert(!('generation' in toView(again)));
 }finally{f.cleanup();}
});
test('CAS refuses stale edit and delete without changing stored bytes', () => {
 const f=fixture();try {const a=f.store.add(input);f.store.update(a.id,{...input,name:'new name'},a.revision);const before=readFileSync(f.path);assert.throws(()=>f.store.update(a.id,input,a.revision),{code:'CONNECTION_EDIT_CONFLICT'});assert.throws(()=>f.store.remove(a.id,a.revision),{code:'CONNECTION_EDIT_CONFLICT'});assert.deepEqual(readFileSync(f.path),before);}finally{f.cleanup();}
});
test('corrupt connection configuration fails closed and is never replaced with an empty registry', () => {
 const f=fixture();try {writeFileSync(f.path,'{invalid');const before=readFileSync(f.path);assert.throws(()=>f.store.add(input),{code:'CONNECTION_STORE_INVALID'});assert.deepEqual(readFileSync(f.path),before);}finally{f.cleanup();}
});
test('old target requests, missing write versions and delayed target responses are rejected', () => {
 const f=fixture(),beforePath=process.env.TASTEGEO_ADMIN_SERVERS_FILE,beforeSecret=process.env.TASTEGEO_ADMIN_SESSION_SECRET;process.env.TASTEGEO_ADMIN_SERVERS_FILE=f.path;process.env.TASTEGEO_ADMIN_SESSION_SECRET=secret;
 try {const a=f.store.add(input),headers=new Headers({'x-tastegeo-connection':a.id,'x-tastegeo-connection-version':a.targetVersion!});assertConnectionVersion(a,headers,true);assert.throws(()=>assertConnectionVersion(a,new Headers(),true),{code:'CONNECTION_VERSION_REQUIRED'});const b=f.store.update(a.id,{...input,secret:'isolated-rotated-unit-credential'},a.revision);assert.throws(()=>assertConnectionVersion(b,headers,false),{code:'CONNECTION_VERSION_CHANGED'});assert.throws(()=>assertTargetUnchanged(a),{code:'CONNECTION_VERSION_CHANGED'});}finally{if(beforePath===undefined)delete process.env.TASTEGEO_ADMIN_SERVERS_FILE;else process.env.TASTEGEO_ADMIN_SERVERS_FILE=beforePath;if(beforeSecret===undefined)delete process.env.TASTEGEO_ADMIN_SESSION_SECRET;else process.env.TASTEGEO_ADMIN_SESSION_SECRET=beforeSecret;f.cleanup();}
});
test('tab versions do not duplicate draft keys and explicit cleanup versions remain intact', () => {
 const page=new URL(boundTabHref('/admin/map-preview','a','v1'),'https://admin.test');
 assert.equal(tabVersion(page.searchParams),'v1');assert.equal(unboundParams(page.searchParams).toString(),'');
 const initial=bindTabRequest('/api/help/publication',undefined,page);assert.equal(new Headers(initial?.headers).get('x-tastegeo-connection-version'),'v1');
 const cleanup=bindTabRequest('/api/tastegeo/catalog/styles/p',{headers:{'x-tastegeo-connection':'b','x-tastegeo-connection-version':'old-b'}},page);assert.equal(new Headers(cleanup?.headers).get('x-tastegeo-connection-version'),'old-b');
 assert.equal(tabVersion(new URLSearchParams('__connectionVersion=v1&__connectionVersion=v2')),'');
});
test('another process cannot overlap the target lease and a killed owner is safely recovered', async () => {
 const f=fixture(),beforePath=process.env.TASTEGEO_ADMIN_SERVERS_FILE;process.env.TASTEGEO_ADMIN_SERVERS_FILE=f.path;
 const child=spawn(process.execPath,['--import','tsx','--input-type=module','-e',"import {connectionLease} from './lib/servers/lease.ts';await connectionLease('owned-crash',()=>new Promise(()=>process.stdout.write('LOCKED\\n')));"],{cwd:process.cwd(),env:process.env,stdio:['ignore','pipe','pipe'],windowsHide:true});
 try {await Promise.race([once(child.stdout!,'data'),new Promise((_,reject)=>setTimeout(()=>reject(Error('child lease timeout')),7000))]);assert.equal(child.exitCode,null);await assert.rejects(connectionLease('owned-crash',async()=>1),{code:'CONNECTION_BUSY'});child.kill();await once(child,'exit');assert.equal(await connectionLease('owned-crash',async()=>42),42);}finally{if(child.exitCode===null)child.kill();if(beforePath===undefined)delete process.env.TASTEGEO_ADMIN_SERVERS_FILE;else process.env.TASTEGEO_ADMIN_SERVERS_FILE=beforePath;f.cleanup();}
});

test('version metadata preserves an unchanged legacy default execution binding', () => {
 const f=fixture();try {const environment: NodeJS.ProcessEnv={NODE_ENV:'test',TASTEGEO_BASE_URL:'http://127.0.0.1:19002',TASTEGEO_AUTH_MODE:'none'};const current=serverStore({path:f.path,sessionSecret:secret,environment}).get('default')!;assert.equal(JSON.stringify(executionConnection(current)),JSON.stringify(defaultConnection(environment)));}finally{f.cleanup();}
});
