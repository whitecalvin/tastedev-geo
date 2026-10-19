import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {cpSync,mkdirSync,readFileSync,writeFileSync,openSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createServer} from 'node:net';
import {pbkdf2Sync,randomBytes,createHash} from 'node:crypto';
const repo=resolve(import.meta.dirname,'../../..'),root=join(repo,'resources/verification/auth-public-origin-20261019');
const app=join(repo,'apps/admin'),dist='.runtime/auth-public-origin-20261019',build=join(app,dist),standalone=join(build,'standalone');
const port=3312,base=`http://127.0.0.1:${port}`,domain='https://geo.tastedev.net';
await new Promise((ok,fail)=>{const s=createServer();s.once('error',fail);s.listen(port,'127.0.0.1',()=>s.close(ok));});
mkdirSync(join(root,'state'),{recursive:true});
cpSync(join(build,'static'),join(standalone,dist,'static'),{recursive:true});cpSync(join(app,'public'),join(standalone,'public'),{recursive:true});cpSync(join(standalone,'server.js'),join(standalone,'server.cjs'));
const password=randomBytes(24).toString('base64url'),salt=randomBytes(16),hash=['pbkdf2-sha256','100000',salt.toString('base64url'),pbkdf2Sync(password,salt,100000,32,'sha256').toString('base64url')].join(':');
const env={...process.env};for(const key of Object.keys(env))if(/^(TASTEGEO|GEOSERVER|POSTGIS|PG|DATABASE|KC_|NEXT_PUBLIC|NODE_OPTIONS)/i.test(key))delete env[key];
Object.assign(env,{NODE_ENV:'production',HOSTNAME:'127.0.0.1',PORT:String(port),NEXT_TELEMETRY_DISABLED:'1',TASTEGEO_TRUST_PROXY:'true',TASTEGEO_ADMIN_USERNAME:'redirect-admin',TASTEGEO_ADMIN_PASSWORD_HASH:hash,TASTEGEO_ADMIN_SESSION_SECRET:randomBytes(48).toString('base64url'),TASTEGEO_ADMIN_CREDENTIALS_FILE:join(root,'state/credentials'),TASTEGEO_ADMIN_USERS_FILE:join(root,'state/users.json'),TASTEGEO_ADMIN_SERVERS_FILE:join(root,'state/servers.json'),TASTEGEO_AUDIT_FILE:join(root,'state/audit.jsonl'),TASTEGEO_BASE_URL:'http://127.0.0.1:1',TASTEGEO_AUTH_MODE:'none',TASTEGEO_ADMIN_ALERTS:'off',TASTEGEO_ANNOUNCEMENTS:'0',TASTEGEO_OIDC_ISSUER:'',TASTEGEO_OIDC_CLIENT_ID:''});
const child=spawn(process.execPath,[join(standalone,'server.cjs')],{cwd:standalone,env,windowsHide:true,stdio:['ignore',openSync(join(root,'http-server.log'),'wx'),openSync(join(root,'http-server-error.log'),'wx')]});
const headers={host:'localhost:6740','x-forwarded-host':'geo.tastedev.net','x-forwarded-proto':'https',origin:domain,'content-type':'application/x-www-form-urlencoded'};
const cases=[];
async function post(path,body,extra={}){return fetch(base+path,{method:'POST',headers:{...headers,...extra},body:new URLSearchParams(body),redirect:'manual'});}
function location(response,expected){assert.equal(response.status,303);assert.equal(response.headers.get('location'),expected);assert.equal(new URL(response.headers.get('location'),domain).origin,domain);assert.equal(response.headers.get('cache-control'),'no-store');}
try{
 let ready=false;for(let n=0;n<120;n++){if(child.exitCode!==null)throw Error('Owned server exited');try{if((await fetch(base+'/login')).ok){ready=true;break;}}catch{}await new Promise(ok=>setTimeout(ok,250));}assert(ready);
 const login=await post('/api/auth/login',{username:'redirect-admin',password,returnTo:'/admin/catalog/layers?workspace=example'});location(login,'/admin/catalog/layers?workspace=example');assert.match(login.headers.get('set-cookie'),/HttpOnly/i);assert.match(login.headers.get('set-cookie'),/Secure/i);assert.match(login.headers.get('set-cookie'),/SameSite=Strict/i);cases.push({name:'successful-login-public-proxy',status:login.status,location:login.headers.get('location'),secureCookie:true});await login.arrayBuffer();
 const bad=await post('/api/auth/login',{username:'redirect-admin',password:'wrong',returnTo:'//evil.example'});assert.equal(bad.status,303);const dest=new URL(bad.headers.get('location'),domain);assert.equal(dest.origin,domain);assert.equal(dest.searchParams.get('returnTo'),'/admin/dashboard');assert.equal(dest.searchParams.get('error'),'invalid');cases.push({name:'invalid-login-and-external-return',status:bad.status,location:bad.headers.get('location')});await bad.arrayBuffer();
 const csrf=await post('/api/auth/login',{username:'redirect-admin',password},{origin:'https://evil.example'});assert.equal(csrf.status,403);cases.push({name:'csrf-refusal',status:csrf.status});await csrf.arrayBuffer();
 const logout=await post('/api/auth/logout',{});location(logout,'/login');assert.match(logout.headers.get('set-cookie'),/Max-Age=0/);cases.push({name:'logout',status:logout.status,location:logout.headers.get('location')});await logout.arrayBuffer();
 for(const path of ['/api/auth/oidc/start','/api/auth/oidc/callback']){const response=await fetch(base+path,{headers,redirect:'manual'});location(response,'/login?error=sso-off');cases.push({name:path,status:response.status,location:response.headers.get('location')});await response.arrayBuffer();}
 const local=await post('/api/auth/login',{username:'redirect-admin',password,returnTo:'/admin/dashboard'},{host:`127.0.0.1:${port}`,'x-forwarded-host':`127.0.0.1:${port}`,'x-forwarded-proto':'http',origin:base});location(local,'/admin/dashboard');cases.push({name:'direct-local-login',status:local.status,location:local.headers.get('location')});await local.arrayBuffer();
 writeFileSync(join(root,'http-results.json'),JSON.stringify({pass:true,buildId:readFileSync(join(build,'BUILD_ID'),'utf8').trim(),entrySha256:createHash('sha256').update(readFileSync(join(standalone,'server.cjs'))).digest('hex'),publicOrigin:domain,internalHost:'localhost:6740',actualLoopbackPort:port,cases,productionServiceTouched:false,realIdpTested:false},null,2));console.log('PASS '+cases.length+' production HTTP auth scenarios');
}finally{child.kill();if(child.exitCode===null)await new Promise(ok=>{const timer=setTimeout(ok,5000);child.once('exit',()=>{clearTimeout(timer);ok();});});if(child.exitCode===null)child.kill('SIGKILL');}
