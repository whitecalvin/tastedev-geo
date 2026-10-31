import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {spawn} from 'node:child_process';
import {once} from 'node:events';
import {randomUUID,createHash} from 'node:crypto';
import {readFileSync,writeFileSync,mkdirSync,existsSync,copyFileSync,openSync,closeSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {hashPassword} from '../../../apps/admin/lib/auth/crypto.ts';
import {serverStore,connectionInputSchema} from '../../../apps/admin/lib/servers/connections.ts';
import {draftOwner} from '../../../apps/admin/lib/auth/draft-owner.ts';
import {addUser,writeUsers} from '../../../apps/admin/lib/auth/users.ts';
const phase=process.argv[2];assert.ok(['before','after'].includes(phase));
const run=process.argv[3]??phase;
const root=import.meta.dirname,repo=resolve(root,'../../..'),state=join(root,run);mkdirSync(state,{recursive:true});
const children=[],logs=[];const clean=Object.fromEntries(Object.entries(process.env).filter(([k])=>!/^(TASTEGEO_|GEOSERVER_|POSTGIS|PG|NEXT_|PORT$|HOSTNAME$)/.test(k)));
async function port(){const s=createServer();s.listen(0,'127.0.0.1');await once(s,'listening');const p=s.address().port;await new Promise(r=>s.close(r));return p;}
function start(name,exe,args,env,cwd){const fd=openSync(join(state,name+'.log'),'a');logs.push(fd);const p=spawn(exe,args,{cwd,windowsHide:true,stdio:['ignore',fd,fd],env:{...clean,...env}});children.push(p);return p;}
async function ready(url,p){for(let i=0;i<150;i++){if(p.exitCode!==null)throw Error('Owned process exited');try{if((await fetch(url)).ok)return;}catch{}await new Promise(r=>setTimeout(r,100));}throw Error('Owned process readiness timeout');}
const token=randomUUID()+randomUUID(),readerToken=randomUUID()+randomUUID(),sessionSecret=randomUUID()+randomUUID(),password='fixture-'+randomUUID();
const nativePort=await port(),nativeOrigin=`http://127.0.0.1:${nativePort}`;const data=join(state,'data');mkdirSync(data,{recursive:true});writeFileSync(join(data,'global.xml'),'<global/>');const nativeState=join(state,'runtime.json');
const result={phase,cases:[],observations:{},pass:false};let proxy;
const nativeHeaders={authorization:'Bearer '+token,'content-type':'application/json'};
const native=async(path,init={})=>fetch(nativeOrigin+path,{...init,headers:{...nativeHeaders,...init.headers}});
const primary=()=>existsSync(nativeState)?createHash('sha256').update(readFileSync(nativeState)).digest('hex'):null;
const { gzipSync } = await import('node:zlib');
let responseProbe = { kind: 'native' }, outputBrowser;
async function sendFixture(res, size, value = 0x5a) {
  const chunk = Buffer.alloc(65536, value);
  while (size && !res.destroyed) {
    const count = Math.min(chunk.length, size); size -= count;
    if (!res.write(chunk.subarray(0, count))) await new Promise(resolve => {
      const done = () => { res.off('drain', done); res.off('close', done); resolve(); };
      res.once('drain', done); res.once('close', done);
    });
  }
  if (!res.destroyed) res.end();
}
async function responseFixture(req, res) {
  const probe = responseProbe;
  if (probe.kind === 'native' || probe.kind === 'commit-overflow') return false;
  if (probe.kind === 'declared' || probe.kind === 'download-declared') {
    res.writeHead(200, { 'content-type': 'application/json', 'content-length': String(probe.size) }); res.flushHeaders();
  } else if (probe.kind === 'gzip' || probe.kind === 'gzip-large') {
    const data = probe.kind === 'gzip' ? Buffer.from('{"workspaces":{"workspace":[]}}') : Buffer.alloc(16 * 1024 * 1024 + 1, 32);
    const compressed = gzipSync(data);res.writeHead(200, { 'content-type': 'application/json', 'content-encoding': 'gzip', 'content-length': String(compressed.length) });res.end(compressed);
  } else if (probe.kind === 'truncated') {
    res.writeHead(200, { 'content-length': '100' });res.end('short');
  } else if (probe.kind === 'slow') {
    res.writeHead(200, { 'content-type': 'application/json' });res.flushHeaders();
  } else if (probe.kind === 'held') {
    res.writeHead(200, { 'content-type': 'application/octet-stream' });res.write('old');probe.seen();await probe.release;
    if (!res.destroyed) res.end('data');
  } else {
    if (probe.kind === 'download') probe.identitySeen = req.headers['accept-encoding'] === 'identity';
    const headers = { 'content-type': probe.kind === 'download' ? 'application/octet-stream' : 'application/json' };
    if (probe.kind === 'attachment') { headers['content-type'] = 'application/zip';headers['content-disposition'] = 'attachment; filename=unsafe.zip'; }
    if (probe.kind === 'range') { headers['content-range'] = 'bytes 11-29/30';headers['accept-ranges'] = 'bytes';headers['content-length'] = '19'; }
    res.writeHead(probe.kind === 'error' ? 403 : probe.kind === 'range' ? 206 : 200, headers);
    await sendFixture(res, probe.size, probe.kind === 'document-exact' ? 32 : 0x5a);
  }
  return true;
}

try{
 const nativeExe=resolve(process.env.VISIBILITY_NATIVE_EXE);assert.equal(createHash('sha256').update(readFileSync(nativeExe)).digest('hex'),process.env.VISIBILITY_NATIVE_SHA256);
 const n=start('native',nativeExe,[],{GEOSERVER_DATA_DIR:data,GEOSERVER_RS_STATE_PATH:nativeState,GEOSERVER_RS_LISTEN_ADDRESS:`127.0.0.1:${nativePort}`,GEOSERVER_RS_ADMIN_BEARER_TOKEN:token,GEOSERVER_RS_BEARER_TOKEN:readerToken,GEOSERVER_RS_WATCH_DATA_DIR:'false'},repo);await ready(nativeOrigin+'/health/ready',n);
 const seed=await native('/rest/security/usergroup/users.json',{method:'POST',body:JSON.stringify({user:{userName:'isolated_native_user',password:'fixture-native-password-1234',enabled:true}})});assert.ok(seed.ok,'Native user fixture failed: '+seed.status);
 const events=[]; let upstreamAttempts=0;
 proxy=createServer(async(q,s)=>{upstreamAttempts++;try{if(await responseFixture(q,s))return;const chunks=[];for await(const c of q)chunks.push(c);const h=new Headers();for(const[k,v]of Object.entries(q.headers))if(!['host','connection','content-length'].includes(k)&&typeof v==='string')h.set(k,v);const response=await fetch(nativeOrigin+q.url,{method:q.method,headers:h,...(!['GET','HEAD'].includes(q.method)?{body:Buffer.concat(chunks)}:{}),redirect:'manual'});if(responseProbe.kind==='commit-overflow'&&q.method==='POST'&&q.url.startsWith('/rest/namespaces')){assert.equal(response.status,201);await response.arrayBuffer();s.writeHead(201,{'content-type':'application/json'});await sendFixture(s,16*1024*1024+1,32);return;}events.push({method:q.method,path:q.url,status:response.status});s.writeHead(response.status,{'content-type':response.headers.get('content-type')??'application/json',...(response.headers.get('x-tastegeo-catalog-version')?{'x-tastegeo-catalog-version':response.headers.get('x-tastegeo-catalog-version')}:{})});s.end(Buffer.from(await response.arrayBuffer()));}catch{s.writeHead(503);s.end('owned proxy failed');}});
 proxy.listen(0,'127.0.0.1');await once(proxy,'listening');const upstream=`http://127.0.0.1:${proxy.address().port}`;
 const username='isolated_contract_admin',usersPath=join(state,'users.json'),hash=await hashPassword(password);
 let users=[];for(const role of ['viewer','editor'])users=addUser(users,{username:'isolated_'+role,displayName:role,role,passwordHash:hash},username);writeUsers(usersPath,users);
 const file=join(state,'connections.json'),store=serverStore({path:file,sessionSecret});const connection=store.add(connectionInputSchema.parse({name:'Owned catalog/security',kind:'tastegeo',baseUrl:upstream,authMode:'bearer',secret:token}));
 const dist=join(repo,'apps/admin/.runtime',phase==='before'?'product-completion-20261030':'connection-delete-r2-20261031','standalone');assert.deepEqual(readFileSync(join(dist,'server.cjs')),readFileSync(join(dist,'server.js')));const adminPort=await port(),origin=`http://127.0.0.1:${adminPort}`;
 const a=start('admin',process.execPath,[join(dist,'server.cjs')],{__NEXT_PROCESSED_ENV:'true',NODE_ENV:'production',PORT:String(adminPort),HOSTNAME:'127.0.0.1',NEXT_TELEMETRY_DISABLED:'1',TASTEGEO_TRUST_PROXY:'false',TASTEGEO_ADMIN_USERNAME:username,TASTEGEO_ADMIN_PASSWORD_HASH:hash,TASTEGEO_ADMIN_SESSION_SECRET:sessionSecret,TASTEGEO_ADMIN_CREDENTIALS_FILE:join(state,'credentials'),TASTEGEO_ADMIN_USERS_FILE:usersPath,TASTEGEO_ADMIN_SERVERS_FILE:file,TASTEGEO_ADMIN_AUDIT_FILE:join(state,'audit.jsonl'),TASTEGEO_BASE_URL:upstream,TASTEGEO_AUTH_MODE:'bearer',TASTEGEO_BEARER_TOKEN:token,TASTEGEO_ADMIN_ALERTS:'off',TASTEGEO_ANNOUNCEMENTS:'0'},dist);await ready(origin+'/api/health',a);
 const cookies={};for(const role of ['admin','viewer','editor']){const login=await fetch(origin+'/api/auth/login',{method:'POST',headers:{origin,'content-type':'application/x-www-form-urlencoded'},body:new URLSearchParams({username:role==='admin'?username:'isolated_'+role,password,returnTo:'/admin/servers'}),redirect:'manual'});const cookie=login.headers.get('set-cookie')?.split(';')[0];assert.ok(cookie,'Owned '+role+' login failed');cookies[role]=cookie;}
 const request=async(role,path,method='GET',body)=>{const h={origin,cookie:cookies[role],'content-type':'application/json','x-tastegeo-connection':connection.id,'x-tastegeo-connection-version':connection.targetVersion};return fetch(origin+path,{method,headers:h,...(body!==undefined?{body:typeof body==='string'?body:JSON.stringify(body)}:{})});};
 const exported=await (await native('/admin/state')).json();assert.ok(exported.security.users.isolated_native_user.password_hash);const restore=structuredClone(exported);restore.catalog.workspaces.unapproved_restore={name:'unapproved_restore'};
 const beforeHash=primary();const vulnerable=await request('editor','/api/tastegeo/state?dryRun=false&dryRun=true','POST',restore);const restoreStatus=vulnerable.status;await vulnerable.arrayBuffer();const restored=!!(await (await native('/admin/state')).json()).catalog.workspaces.unapproved_restore;
 result.observations.duplicateQuery={status:restoreStatus,applied:restored,primaryChanged:primary()!==beforeHash};
 const leaked=await request('viewer','/api/tastegeo/state');const leakedText=await leaked.text();result.observations.backupExposure={status:leaked.status,containsPasswordHash:leakedText.includes('password_hash')};
 const jwt=await request('editor','/api/tastegeo/security/jwt','DELETE');await jwt.arrayBuffer();result.observations.editorJwtDelete={status:jwt.status};
 if(phase==='before'){assert.equal(restoreStatus,200);assert.ok(restored);assert.equal(leaked.status,200);assert.ok(leakedText.includes('password_hash'));assert.equal(jwt.status,204);result.pass=true;}
 else{
  assert.equal(restoreStatus,403);assert.ok(!restored);assert.equal(beforeHash,primary());assert.equal(leaked.status,403);assert.ok(!leakedText.includes('password_hash'));assert.equal(jwt.status,403);result.cases.push('editor-duplicate-query-restore-denied','viewer-backup-secret-denied','editor-jwt-delete-denied');
  const denied=[['viewer','/api/tastegeo/security/directory','GET'],['editor','/api/tastegeo/security/jwt','GET'],['editor','/api/tastegeo/security/jwt','PUT'],['editor','/api/tastegeo/security/jwt/test','POST'],['viewer','/api/tastegeo/state?dryRun=true','POST'],['viewer','/api/tastegeo/catalog/workspaces','POST']];
  for(const[role,path,method]of denied){const count=events.length,hash=primary(),response=await request(role,path,method,method==='GET'?undefined:{});assert.equal(response.status,403,path);await response.arrayBuffer();assert.equal(events.length,count);assert.equal(primary(),hash);result.cases.push(role+' '+method+' '+path+' 403-no-upstream');}
  const beforeDry=primary();const dry=await request('editor','/api/tastegeo/state?dryRun=true','POST',restore);assert.equal(dry.status,200);assert.equal((await dry.json()).dryRun,true);assert.equal(primary(),beforeDry);result.cases.push('editor-canonical-dry-run-no-mutation');
  for(const query of ['dryRun=false&dryRun=true','dryRun=true&dryRun=false','dryRun=1','dryRun=bogus','dryRun=']){const count=events.length,response=await request('admin','/api/tastegeo/state?'+query,'POST',restore);assert.equal(response.status,400,query);await response.arrayBuffer();assert.equal(events.length,count);}result.cases.push('admin-ambiguous-and-invalid-query-400-no-upstream');
  const catalog=await request('viewer','/api/tastegeo/catalog/workspaces');assert.equal(catalog.status,200);await catalog.arrayBuffer();result.cases.push('viewer-catalog-read-preserved');
  const valid=await request('admin','/api/tastegeo/state?dryRun=false','POST',restore);assert.equal(valid.status,200);await valid.arrayBuffer();assert.ok((await (await native('/admin/state')).json()).catalog.workspaces.unapproved_restore);result.cases.push('admin-explicit-restore-applied');
  const snapshot=await request('admin','/api/tastegeo/state');assert.equal(snapshot.status,200);assert.ok((await snapshot.json()).security.users.isolated_native_user.password_hash);result.cases.push('admin-backup-export-preserved');
  const jwtAdmin=await request('admin','/api/tastegeo/security/jwt','DELETE');assert.equal(jwtAdmin.status,204);result.cases.push('admin-jwt-management-preserved');
  const created=await native('/rest/namespaces.json',{method:'POST',body:JSON.stringify({namespace:{prefix:'contract_namespace',uri:'urn:initial'}})});assert.equal(created.status,201);
  const read=await native('/rest/namespaces/contract_namespace.json');const version=read.headers.get('x-tastegeo-catalog-version');assert.ok(version);await read.arrayBuffer();
  const writes=await Promise.all(['urn:first','urn:second'].map(uri=>native('/rest/namespaces/contract_namespace.json',{method:'PUT',headers:{'x-tastegeo-catalog-version':version},body:JSON.stringify({namespace:{prefix:'contract_namespace',uri}})})));assert.deepEqual(writes.map(r=>r.status).sort(),[200,412]);for(const r of writes)await r.arrayBuffer();result.cases.push('native-catalog-concurrent-one-winner-200-412');
  const restartOld=version;const currentVersion=(await native('/rest/namespaces/contract_namespace.json')).headers.get('x-tastegeo-catalog-version');assert.notEqual(currentVersion,restartOld);
  const stale=await native('/rest/namespaces/contract_namespace.json',{method:'DELETE',headers:{'x-tastegeo-catalog-version':restartOld}});assert.equal(stale.status,412);await stale.arrayBuffer();result.cases.push('native-stale-delete-412');
  const rejected=await native('/admin/state',{method:'POST',headers:{authorization:'Bearer '+readerToken},body:JSON.stringify(restore)});assert.equal(rejected.status,403);await rejected.arrayBuffer();result.cases.push('native-reader-restore-denied');
  const invalidGraph=structuredClone(await (await native('/admin/state')).json());invalidGraph.catalog.resources.dangling={name:'dangling',store:'absent_store',native_crs:null};const graphHash=primary();const invalid=await native('/admin/state?dryRun=true',{method:'POST',body:JSON.stringify(invalidGraph)});assert.equal(invalid.status,400);await invalid.arrayBuffer();assert.equal(primary(),graphHash);result.cases.push('native-dangling-catalog-graph-400-no-mutation');
  const anonymous=await fetch(nativeOrigin+'/rest/namespaces/contract_namespace.json',{method:'PUT',headers:{'content-type':'application/json','x-tastegeo-catalog-version':'invalid'},body:'{}'});assert.equal(anonymous.status,401);await anonymous.arrayBuffer();result.cases.push('native-auth-before-version-401');
  let count=events.length;const formerOwner=draftOwner('user:'+users.find(u=>u.role==='viewer').id);const account=await fetch(origin+'/api/tastegeo/catalog/workspaces',{headers:{origin,cookie:cookies.editor,'x-tastegeo-connection':connection.id,'x-tastegeo-connection-version':connection.targetVersion,'x-tastegeo-draft-owner':formerOwner}});assert.equal(account.status,409);await account.arrayBuffer();assert.equal(events.length,count);result.cases.push('former-account-draft-owner-409-no-upstream');
  const userBefore=readFileSync(usersPath);writeUsers(usersPath,users.map(u=>u.role==='editor'?{...u,role:'viewer'}:u));count=events.length;const downgraded=await request('editor','/api/tastegeo/catalog/workspaces','POST',{});assert.equal(downgraded.status,403);await downgraded.arrayBuffer();assert.equal(events.length,count);result.cases.push('existing-session-role-downgrade-403');
  writeUsers(usersPath,users.map(u=>u.role==='editor'?{...u,disabled:true}:u));count=events.length;const disabled=await request('editor','/api/tastegeo/catalog/workspaces');assert.equal(disabled.status,401);await disabled.arrayBuffer();assert.equal(events.length,count);result.cases.push('existing-session-disabled-account-401');writeFileSync(usersPath,userBefore);
  count=events.length;const expired=await fetch(origin+'/api/tastegeo/catalog/workspaces',{headers:{origin,cookie:'tastegeo_admin_session=invalid-session','x-tastegeo-connection':connection.id,'x-tastegeo-connection-version':connection.targetVersion}});assert.equal(expired.status,401);await expired.arrayBuffer();assert.equal(events.length,count);result.cases.push('invalid-session-401-no-upstream');
  const versionBeforeRestart=currentVersion;n.kill();await once(n,'exit');const restarted=start('native-restarted',nativeExe,[],{GEOSERVER_DATA_DIR:data,GEOSERVER_RS_STATE_PATH:nativeState,GEOSERVER_RS_LISTEN_ADDRESS:`127.0.0.1:${nativePort}`,GEOSERVER_RS_ADMIN_BEARER_TOKEN:token,GEOSERVER_RS_BEARER_TOKEN:readerToken,GEOSERVER_RS_WATCH_DATA_DIR:'false'},repo);await ready(nativeOrigin+'/health/ready',restarted);
  const oldGeneration=await native('/rest/namespaces/contract_namespace.json',{method:'PUT',headers:{'x-tastegeo-catalog-version':versionBeforeRestart},body:JSON.stringify({namespace:{prefix:'contract_namespace',uri:'urn:stale-restart'}})});assert.equal(oldGeneration.status,412);await oldGeneration.arrayBuffer();result.cases.push('native-restart-old-catalog-version-412');
// Inserted into the isolated real-Native/Admin common-contract runner.
const { request: wireRequest } = await import('node:http');
const MAX = 16 * 1024 * 1024;
result.observations.resourceBounds = [];
const wire = (path, { role = 'admin', data, declared, unfinished = false, type = 'application/json', chunkSize = 65536 } = {}) => new Promise((resolve, reject) => {
  const headers = { origin, 'content-type': type, ...(role ? { cookie: cookies[role] } : {}), 'x-tastegeo-connection': connection.id, 'x-tastegeo-connection-version': connection.targetVersion };
  headers['x-tastegeo-server-id'] = connection.id;
  if (role) headers['x-tastegeo-draft-owner'] = draftOwner(role === 'admin' ? 'local:' + username : 'user:' + users.find(u => u.role === role).id);
  if (declared !== undefined) headers['content-length'] = String(declared);
  const req = wireRequest(origin + path, { method: 'POST', headers }, res => {
    res.resume(); resolve({ status: res.statusCode, sessionIssued: Boolean(res.headers['set-cookie']) });
    if (unfinished) req.destroy();
  });
  req.on('error', e => reject(Error('Owned wire request: ' + e.code)));
  req.setTimeout(35_000, () => { req.destroy(); reject(Error('Owned wire timeout')); });
  if (unfinished) req.flushHeaders();
  else if (data) {
    // Many chunks exercise the ingress stream without retaining duplicate sender buffers.
    for (let i = 0; i < data.length; i += chunkSize) req.write(data.subarray(i, i + chunkSize));
    req.end();
  } else req.end();
});
async function blocked(label, path, options, status) {
  const count = upstreamAttempts, before = primary();
  assert.equal((await wire(path, options)).status, status, label);
  await new Promise(r => setTimeout(r, 30));
  assert.equal(upstreamAttempts, count, label + ' reached upstream');
  assert.equal(primary(), before, label + ' mutated data');
  result.cases.push(label);
  result.observations.resourceBounds.push({ label, status, upstreamAttempts: upstreamAttempts - count, dataUnchanged: primary() === before });
}
await blocked('bounds-unauth-before-body-401', '/api/tastegeo/state', { role: null, declared: MAX + 1, unfinished: true }, 401);
await blocked('bounds-viewer-before-body-403', '/api/tastegeo/state', { role: 'viewer', declared: MAX + 1, unfinished: true }, 403);
await blocked('bounds-declared-overflow-413', '/api/tastegeo/state', { declared: MAX + 1, unfinished: true }, 413);
await blocked('bounds-chunked-overflow-413', '/api/tastegeo/state', { data: Buffer.alloc(MAX + 1, 32) }, 413);
await blocked('bounds-UTF8-overflow-before-parse-413', '/api/tastegeo/state', { data: Buffer.from('한'.repeat(Math.floor(MAX / 3) + 1)) }, 413);
const selected = Buffer.from(JSON.stringify({ id: connection.id }));
const exact = Buffer.concat([selected, Buffer.alloc(MAX - selected.length, 32)]);
assert.equal((await wire('/api/servers/select', { data: exact })).status, 200);
result.cases.push('bounds-exact16MiB-local-selection-preserves-NextRequest');
assert.equal((await wire('/api/servers/select', { data: selected, chunkSize: 1 })).status, 200);
result.cases.push('bounds-wire-fragmented-selection-accepted');
await blocked('bounds-local-selection-one-byte-over-413', '/api/servers/select', { data: Buffer.concat([exact, Buffer.from(' ')]) }, 413);
const current = JSON.stringify(await (await native('/admin/state')).json());
const nativeBoundary = Buffer.from(current + ' '.repeat(1024 * 1024 - Buffer.byteLength(current)));
const stateBefore = primary();
assert.equal((await wire('/api/tastegeo/state?dryRun=true', { data: nativeBoundary })).status, 200);
assert.equal(primary(), stateBefore); result.cases.push('bounds-Native1MiB-dryrun-accepted-no-mutation');
const form = new URLSearchParams({ username, password, returnTo: '/admin/servers', padding: '' }).toString();
const loginBody = Buffer.from(form + 'x'.repeat(8192 - Buffer.byteLength(form)));
const exactLogin = await wire('/api/auth/login', { role: null, data: loginBody, type: 'application/x-www-form-urlencoded' }); assert.equal(exactLogin.status,303); assert.equal(exactLogin.sessionIssued,true);
result.cases.push('bounds-login-exact8192-urlencoded-accepted');
await blocked('bounds-login-chunked8193-413', '/api/auth/login', { role: null, data: Buffer.concat([loginBody, Buffer.from('x')]), type: 'application/x-www-form-urlencoded' }, 413);
const boundary = 'owned-boundary';
const multipart = padding => Buffer.from([['username', username], ['password', password], ['padding', padding]].map(([name, value]) => `--${boundary}\r\nContent-Disposition: form-data; name="${name}"\r\n\r\n${value}\r\n`).join('') + `--${boundary}--\r\n`);
const multipartExact = multipart('x'.repeat(8192 - multipart('').length));
assert.equal(multipartExact.length, 8192);
const exactMultipart = await wire('/api/auth/login', { role: null, data: multipartExact, type: 'multipart/form-data; boundary=' + boundary }); assert.equal(exactMultipart.status,303); assert.equal(exactMultipart.sessionIssued,true);
result.cases.push('bounds-login-exact8192-multipart-accepted');
await blocked('bounds-password-before-body-401', '/api/auth/password', { role: null, declared: 8193, unfinished: true }, 401);
await blocked('bounds-password-chunked8193-413', '/api/auth/password', { data: Buffer.alloc(8193, 32) }, 413);
await blocked('bounds-readonly-print-stream-413', '/api/tastegeo/print', { data: Buffer.alloc(16 * 1024 + 1, 32) }, 413);
await blocked('bounds-rest-sample4097-413', '/api/help/rest-test', { data: Buffer.alloc(4097, 32) }, 413);
await blocked('bounds-publication65537-413', '/api/help/publication', { data: Buffer.alloc(65537, 32) }, 413);
await blocked('bounds-publication8193-boundary-413', '/api/help/publication', { data: Buffer.alloc(8193, 32) }, 413);
// A declared small body with no data must release the reader at the production deadline.
await blocked('bounds-stalled-authorized-body-408', '/api/tastegeo/state', { declared: 8, unfinished: true }, 408);
const abortedBefore = primary(), abortedCount = upstreamAttempts;
await new Promise(resolve => {
  const req = wireRequest(origin + '/api/tastegeo/state', { method: 'POST', headers: { origin, cookie: cookies.admin, 'content-type': 'application/json', 'content-length': '100', 'x-tastegeo-connection': connection.id, 'x-tastegeo-connection-version': connection.targetVersion } });
  req.on('error', () => {}); req.write('{"password":"audit-private-fixture');
  setTimeout(() => { req.destroy(); resolve(); }, 50);
});
await new Promise(r => setTimeout(r, 100));
assert.equal(primary(), abortedBefore); assert.equal(upstreamAttempts, abortedCount);
const auditText = readFileSync(join(state, 'audit.jsonl'), 'utf8');
assert.ok(!auditText.includes('audit-private-fixture'));
assert.ok(auditText.includes('[body omitted: audit byte limit]'));
result.cases.push('bounds-abort-no-upstream-no-partial-audit-secret');
for (const mode of ['HIDE','CHALLENGE','MIXED']) {
  assert.equal((await request('admin','/api/tastegeo/security/catalog-mode','PUT',{mode})).status,200);
  assert.equal((await (await request('admin','/api/tastegeo/security/catalog-mode')).json()).mode,mode);
}
result.cases.push('bounds-audited-mode-save-three-modes-preserved');

const OUTPUT_MAX = 16 * 1024 * 1024;
const filePath = '/api/tastegeo/tilepackages/response_fixture.mbtiles';
const documentPath = '/api/tastegeo/catalog/workspaces';
async function outputDenied(label, probe, path = documentPath, expected = 502) {
  responseProbe = probe;
  const before = primary();const response = await request('admin', path);assert.equal(response.status, expected, label);
  const error = await response.json();assert.ok(error.code.startsWith('UPSTREAM_RESPONSE') || error.code === 'UPSTREAM_TIMEOUT', label);
  assert.equal(primary(), before); result.cases.push(label); responseProbe = { kind: 'native' };
}
await outputDenied('output-declared16MiB-plus1-before-read', { kind: 'declared', size: OUTPUT_MAX + 1 });
await outputDenied('output-chunked16MiB-plus1', { kind: 'chunked', size: OUTPUT_MAX + 1 });
await outputDenied('output-attachment-cannot-widen-document-policy', { kind: 'attachment', size: OUTPUT_MAX + 1 });
await outputDenied('output-gzip-decoded-size-ceiling', { kind: 'gzip-large' });
await outputDenied('output-truncated-declaration-no-success', { kind: 'truncated' });
responseProbe = { kind: 'gzip' };const compressed = await request('viewer',documentPath);assert.equal(compressed.status,200);assert.deepEqual(await compressed.json(),{workspaces:{workspace:[]}});result.cases.push('output-gzip-valid-decoding-preserved');
responseProbe = { kind: 'document-exact', size: OUTPUT_MAX };const exactOutput = await request('viewer',documentPath);assert.equal(exactOutput.status,200);assert.equal((await exactOutput.arrayBuffer()).byteLength,OUTPUT_MAX);result.cases.push('output-exact16MiB-preserved');
const savedTimeout = connection.timeoutMs;
Object.assign(connection, store.update(connection.id,connectionInputSchema.parse({...connection,timeoutMs:500})));
await outputDenied('output-slow-success-504', { kind:'slow' }, documentPath, 504);
Object.assign(connection, store.update(connection.id,connectionInputSchema.parse({...connection,timeoutMs:savedTimeout})));
responseProbe={kind:'error',size:OUTPUT_MAX+1};const forbidden=await request('viewer',documentPath);assert.equal(forbidden.status,403);assert.ok((await forbidden.json()).message.length<=4096);result.cases.push('output-large-error-still-bounded403');
responseProbe={kind:'download',size:20*1024*1024};const file=await request('viewer',filePath);assert.equal(file.status,200);assert.equal(Number(file.headers.get('content-length')),responseProbe.size);
const expectedHash=createHash('sha256');for(let i=0;i<320;i++)expectedHash.update(Buffer.alloc(65536,0x5a));
const actualHash=createHash('sha256');let total=0;for await(const bytes of file.body){total+=bytes.length;actualHash.update(bytes);}assert.equal(total,20*1024*1024);assert.equal(actualHash.digest('hex'),expectedHash.digest('hex'));assert.equal(responseProbe.identitySeen,true);result.cases.push('output-download20MiB-byte-identical');
responseProbe={kind:'range',size:19};const range=await request('viewer',filePath);assert.equal(range.status,206);assert.equal(range.headers.get('content-range'),'bytes 11-29/30');assert.equal((await range.arrayBuffer()).byteLength,19);result.cases.push('output-range206-length-preserved');
await outputDenied('output-download512MiB-plus1-declared', {kind:'download-declared',size:512*1024*1024+1},filePath);
responseProbe={kind:'download',size:20*1024*1024};
const heldFiles=await Promise.all(Array.from({length:4},()=>request('viewer',filePath)));
try {
  for(const file of heldFiles)assert.equal(file.status,200);
  await outputDenied('output-four-download-quota-across-routes', {kind:'download',size:20*1024*1024},'/api/tastegeo/features/download?layer=ne:countries&format=geojson',503);
} finally {for(const file of heldFiles)await file.body?.cancel();}
await new Promise(r=>setTimeout(r,200));
responseProbe={kind:'range',size:19};const released=await request('viewer',filePath);assert.equal(released.status,206);await released.arrayBuffer();result.cases.push('output-client-cancel-releases-capacity');
let unhold, observed;const release=new Promise(r=>unhold=r), seen=new Promise(r=>observed=r);responseProbe={kind:'held',release,seen:observed};
let exposed=false;const pending=request('viewer',filePath).then(r=>{exposed=true;return r;});await seen;await new Promise(r=>setTimeout(r,50));assert.equal(exposed,false);
Object.assign(connection,store.update(connection.id,connectionInputSchema.parse({...connection,secret:readerToken})));unhold();const staleOutput=await pending;assert.equal(staleOutput.status,409);await staleOutput.arrayBuffer();result.cases.push('output-staged-target-change409-before-exposure');
Object.assign(connection,store.update(connection.id,connectionInputSchema.parse({...connection,secret:token})));
responseProbe={kind:'download',size:20*1024*1024};const changing=await request('viewer',filePath);assert.equal(changing.status,200);
Object.assign(connection,store.update(connection.id,connectionInputSchema.parse({...connection,secret:readerToken})));await assert.rejects(changing.arrayBuffer());result.cases.push('output-target-change-mid-delivery-interrupts');Object.assign(connection,store.update(connection.id,connectionInputSchema.parse({...connection,secret:token})));
responseProbe={kind:'native'};
const beforeCommit=(await (await native('/admin/state')).json()).catalog.namespaces;assert.ok(!beforeCommit.response_committed);
const generation=await native('/rest/namespaces.json');const catalogVersion=generation.headers.get('x-tastegeo-catalog-version');await generation.arrayBuffer();assert.ok(catalogVersion);
responseProbe={kind:'commit-overflow'};
const committed=await fetch(origin+'/api/tastegeo/catalog/namespaces',{method:'POST',headers:{origin,cookie:cookies.admin,'content-type':'application/json','x-tastegeo-connection':connection.id,'x-tastegeo-connection-version':connection.targetVersion,'x-tastegeo-catalog-version':catalogVersion},body:JSON.stringify({payload:{namespace:{prefix:'response_committed',uri:'urn:response:committed'}}})});
assert.equal(committed.status,502);await committed.arrayBuffer();assert.ok((await (await native('/admin/state')).json()).catalog.namespaces.response_committed);result.cases.push('output-oversized-write-reply-does-not-claim-rollback');responseProbe={kind:'native'};
// Real browser delivery fault injection exercises the browser-side cap independently.
const {chromium}=await import('../../../apps/admin/node_modules/playwright/index.mjs');const {boundTabHref}=await import('../../../apps/admin/lib/servers/tab-binding.ts');
outputBrowser=await chromium.launch({headless:true});const context=await outputBrowser.newContext({locale:'ko-KR'});const [cookieName,...cookieValue]=cookies.admin.split('=');await context.addCookies([{name:cookieName,value:cookieValue.join('='),url:origin,httpOnly:true,sameSite:'Strict'}]);const page=await context.newPage();const pageErrors=[];page.on('pageerror',e=>pageErrors.push(e.message));
await page.goto(origin+boundTabHref('/admin/system/security',connection.id,connection.targetVersion));await page.getByLabel('카탈로그 공개 모드',{exact:true}).filter({visible:true}).waitFor();
await page.waitForFunction(()=>window.fetch.toString().includes('/api/help/publication'));
const browserFetch=()=>page.evaluate(async ({id,version})=>{const r=await fetch('/api/tastegeo/catalog/workspaces',{headers:{'x-tastegeo-connection':id,'x-tastegeo-connection-version':version}});return {status:r.status,body:await r.json()};},{id:connection.id,version:connection.targetVersion});
await page.route('**/api/tastegeo/catalog/workspaces',route=>route.fulfill({status:200,contentType:'application/json',body:Buffer.alloc(OUTPUT_MAX+1,32)}));
const browserLarge=await browserFetch();assert.equal(browserLarge.status,502);assert.equal(browserLarge.body.code,'UPSTREAM_RESPONSE_TOO_LARGE');result.cases.push('browser-delivery-oversize502-not-old-data');await page.unrouteAll();
await page.route('**/api/tastegeo/catalog/workspaces',route=>route.fulfill({status:500,contentType:'application/json',body:Buffer.alloc(65537,32)}));const browserError=await browserFetch();assert.equal(browserError.status,502);assert.equal(browserError.body.code,'UPSTREAM_RESPONSE_TOO_LARGE');result.cases.push('browser-error-body-bounded-before-log-clone');await page.unrouteAll();
let fulfill, browserObserved;const browserGate=new Promise(r=>fulfill=r), browserSeen=new Promise(r=>browserObserved=r);
await page.route('**/api/tastegeo/catalog/workspaces',async route=>{browserObserved();await browserGate;await route.fulfill({status:200,contentType:'application/json',body:'{"workspaces":{"workspace":[{"name":"OLD_PRIVATE_MARKER"}]}}'});});
const former=browserFetch();await browserSeen;Object.assign(connection,store.update(connection.id,connectionInputSchema.parse({...connection,secret:readerToken})));fulfill();const formerResponse=await former;assert.equal(formerResponse.status,409);assert.ok(!JSON.stringify(formerResponse.body).includes('OLD_PRIVATE_MARKER'));result.cases.push('browser-held-delivery-old-target409');assert.deepEqual(pageErrors,[]);await outputBrowser.close();outputBrowser=undefined;
Object.assign(connection,store.update(connection.id,connectionInputSchema.parse({...connection,secret:token})));
const {readdir}=await import('node:fs/promises');const spoolRoot=join(state,'tastegeo-response-spool');assert.deepEqual(await readdir(spoolRoot),[]);result.observations.outputSpool={namedDataFiles:0,bytesPerDocument:OUTPUT_MAX,downloadBytesCompared:20*1024*1024,concurrentDownloadLimit:4};

  result.pass=true;
 }
 result.nativeSha256=createHash('sha256').update(readFileSync(nativeExe)).digest('hex'); result.adminBuildId=readFileSync(join(repo,'apps/admin/.runtime/connection-delete-r2-20261031/BUILD_ID'),'utf8').trim();
 writeFileSync(join(root,run+'-results.json'),JSON.stringify(result,null,2)+'\n');writeFileSync(join(state,'proxy-events.json'),JSON.stringify(events,null,2)+'\n');console.log(JSON.stringify(result));
}finally{if(outputBrowser)await outputBrowser.close();for(const p of children.reverse())if(p.exitCode===null&&p.signalCode===null){p.kill();await once(p,'exit');}if(proxy){proxy.closeAllConnections();await new Promise(r=>proxy.close(r));}for(const fd of logs)closeSync(fd);writeFileSync(join(root,run+'-shutdown.json'),JSON.stringify({ownedProcessesExited:children.every(p=>p.exitCode!==null||p.signalCode!==null),proxyClosed:!proxy?.listening,stateRetained:true})+'\n');}
