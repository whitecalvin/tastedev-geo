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
try{
 const nativeExe=join(repo,'artifacts/build/catalog-visibility-20261030/legend-contract/tastegeo-server.exe');assert.equal(createHash('sha256').update(readFileSync(nativeExe)).digest('hex'),'e2a1c5fb0b542fc0e321017ea337b68c76d263e5c9b0d13fb669ef0c106537ef');
 const n=start('native',nativeExe,[],{GEOSERVER_DATA_DIR:data,GEOSERVER_RS_STATE_PATH:nativeState,GEOSERVER_RS_LISTEN_ADDRESS:`127.0.0.1:${nativePort}`,GEOSERVER_RS_ADMIN_BEARER_TOKEN:token,GEOSERVER_RS_BEARER_TOKEN:readerToken,GEOSERVER_RS_WATCH_DATA_DIR:'false'},repo);await ready(nativeOrigin+'/health/ready',n);
 const seed=await native('/rest/security/usergroup/users.json',{method:'POST',body:JSON.stringify({user:{userName:'isolated_native_user',password:'fixture-native-password-1234',enabled:true}})});assert.ok(seed.ok,'Native user fixture failed: '+seed.status);
 const events=[]; let upstreamAttempts=0;
 proxy=createServer(async(q,s)=>{upstreamAttempts++;try{const chunks=[];for await(const c of q)chunks.push(c);const h=new Headers();for(const[k,v]of Object.entries(q.headers))if(!['host','connection','content-length'].includes(k)&&typeof v==='string')h.set(k,v);const response=await fetch(nativeOrigin+q.url,{method:q.method,headers:h,...(!['GET','HEAD'].includes(q.method)?{body:Buffer.concat(chunks)}:{}),redirect:'manual'});events.push({method:q.method,path:q.url,status:response.status});s.writeHead(response.status,{'content-type':response.headers.get('content-type')??'application/json',...(response.headers.get('x-tastegeo-catalog-version')?{'x-tastegeo-catalog-version':response.headers.get('x-tastegeo-catalog-version')}:{})});s.end(Buffer.from(await response.arrayBuffer()));}catch{s.writeHead(503);s.end('owned proxy failed');}});
 proxy.listen(0,'127.0.0.1');await once(proxy,'listening');const upstream=`http://127.0.0.1:${proxy.address().port}`;
 const username='isolated_contract_admin',usersPath=join(state,'users.json'),hash=await hashPassword(password);
 let users=[];for(const role of ['viewer','editor'])users=addUser(users,{username:'isolated_'+role,displayName:role,role,passwordHash:hash},username);writeUsers(usersPath,users);
 const file=join(state,'connections.json'),store=serverStore({path:file,sessionSecret});const connection=store.add(connectionInputSchema.parse({name:'Owned catalog/security',kind:'tastegeo',baseUrl:upstream,authMode:'bearer',secret:token}));
 const dist=join(repo,'apps/admin/.runtime',phase==='before'?'product-completion-20261030':'request-resource-bounds-20261030','standalone');assert.deepEqual(readFileSync(join(dist,'server.cjs')),readFileSync(join(dist,'server.js')));const adminPort=await port(),origin=`http://127.0.0.1:${adminPort}`;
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

  result.pass=true;
 }
 result.nativeSha256=createHash('sha256').update(readFileSync(nativeExe)).digest('hex'); result.adminBuildId=readFileSync(join(repo,'apps/admin/.runtime/request-resource-bounds-20261030/BUILD_ID'),'utf8').trim();
 writeFileSync(join(root,run+'-results.json'),JSON.stringify(result,null,2)+'\n');writeFileSync(join(state,'proxy-events.json'),JSON.stringify(events,null,2)+'\n');console.log(JSON.stringify(result));
}finally{for(const p of children.reverse())if(p.exitCode===null&&p.signalCode===null){p.kill();await once(p,'exit');}if(proxy){proxy.closeAllConnections();await new Promise(r=>proxy.close(r));}for(const fd of logs)closeSync(fd);writeFileSync(join(root,run+'-shutdown.json'),JSON.stringify({ownedProcessesExited:children.every(p=>p.exitCode!==null||p.signalCode!==null),proxyClosed:!proxy?.listening,stateRetained:true})+'\n');}
