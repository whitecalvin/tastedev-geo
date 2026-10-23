import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { mkdirSync, writeFileSync, readFileSync, copyFileSync, chmodSync, renameSync, unlinkSync, existsSync, readdirSync, statSync } from 'node:fs';
import { createHash, randomBytes } from 'node:crypto';
import { transition, command, properties } from './transition-services.mjs';
const root='/mnt/data/build/geo-service-diagnostics-20261021';mkdirSync(root,{recursive:true});
const cases=[];const record=(name)=>{cases.push({name,passed:true});writeFileSync(root+'/linux-progress.json',JSON.stringify(cases,null,2)+'\n');console.log('PASS',name);};
const system=(...args)=>execFileSync('systemctl',args,{encoding:'utf8'});
const show=(unit)=>properties(system('show',unit,'--property=ActiveState,SubState,MainPID,LoadState'));
const uid=Number(execFileSync('id',['-u','tastegeo'],{encoding:'utf8'}).trim());
// This container belongs solely to this test. Preserve failed logs; reset only its fixture services.
for(const unit of ['tastegeo-server.service','tastegeo-admin.service']) system('stop',unit);
const unitDir='/run/systemd/system/';
function unit(name,exec,extra=''){writeFileSync(unitDir+name,`[Unit]\nDescription=Isolated TASTEGEO QA\n${extra}\n[Service]\nUser=tastegeo\nWorkingDirectory=${root}\nExecStart=${exec}\nEnvironment=TMPDIR=${root}\n[Install]\nWantedBy=multi-user.target\n`);system('daemon-reload');}
const delay=(ms)=>new Promise(r=>setTimeout(r,ms));
async function request(path){const response=await fetch('http://127.0.0.1:18081'+path,{headers:{authorization:'Bearer '+token}});return {status:response.status,body:await response.text()};}
async function ready(){for(let i=0;i<80;i++){try{if((await request('/health/live')).status===200)return;}catch{}await delay(100);}throw Error('native ready timeout');}
const token=randomBytes(32).toString('base64url');
const readerToken=randomBytes(32).toString('base64url');
writeFileSync(root+'/fixture.mjs',`import http from 'node:http';http.createServer((q,s)=>{s.setHeader('content-type','application/json');s.end(JSON.stringify(q.url.includes('version')?{version:'0.1.15'}:q.url.includes('samples')?{available:false,workspaces:[],installed:[]}:{ok:true}));}).listen(Number(process.argv[2]),'127.0.0.1');`);
copyFileSync('/usr/bin/node','/usr/bin/tastegeo-server');chmodSync('/usr/bin/tastegeo-server',0o755);
unit('tastegeo.service',`/usr/bin/tastegeo-server ${root}/fixture.mjs 18081`);
const nativeEnv=`Environment=GEOSERVER_DATA_DIR=${root}/catalog\nEnvironment=GEOSERVER_RS_STATE_PATH=${root}/native-state.json\nEnvironment=GEOSERVER_RS_LISTEN_ADDRESS=127.0.0.1:18081\nEnvironment=GEOSERVER_RS_ADMIN_BEARER_TOKEN=${token}\nEnvironment=GEOSERVER_RS_BEARER_TOKEN=${readerToken}\n`;
function newServer(samples=false){writeFileSync(unitDir+'tastegeo-server.service',`[Service]\nUser=tastegeo\nWorkingDirectory=${root}\nExecStart=/usr/bin/tastegeo-server\n${nativeEnv}${samples?'Environment=TASTEGEO_SAMPLE_DATA_DIR=/usr/share/tastegeo/sample-data\n':''}[Install]\nWantedBy=multi-user.target\n`);system('daemon-reload');}
newServer();unit('tastegeo-admin.service',`/usr/bin/node ${root}/fixture.mjs 18082`);
system('start','tastegeo.service');await delay(300);const oldPid=show('tastegeo.service').MainPID;
copyFileSync(root+'/native-source','/usr/bin/tastegeo-server.next');chmodSync('/usr/bin/tastegeo-server.next',0o755);renameSync('/usr/bin/tastegeo-server.next','/usr/bin/tastegeo-server');
unlinkSync(unitDir+'tastegeo.service');system('daemon-reload');assert.equal(show('tastegeo.service').LoadState,'not-found');assert.equal(show('tastegeo.service').MainPID,oldPid);
const paths=[];function walk(dir){for(const n of readdirSync(dir)){const p=dir+'/'+n;statSync(p).isDirectory()?walk(p):paths.push(p);}}walk(root+'/catalog');
const hash=p=>createHash('sha256').update(readFileSync(p)).digest('hex');const before=Object.fromEntries(paths.map(p=>[p,hash(p)]));
const options={uid,port:18081};
await transition(options);await ready();assert.equal(show('tastegeo.service').MainPID,'0');
record('real systemd missing legacy unit file and replaced executable transition to real Native');
const sample=await request('/admin/samples');assert.equal(sample.status,200);assert.equal(JSON.parse(sample.body).available,false);record('real Native reports sample root unconfigured before explicit fixture configuration');
await transition(options);await ready();record('repeat transition is safe and starts the same installed Native');
const replacedPid=show('tastegeo-server.service').MainPID;copyFileSync(root+'/native-source','/usr/bin/tastegeo-server.next');chmodSync('/usr/bin/tastegeo-server.next',0o755);renameSync('/usr/bin/tastegeo-server.next','/usr/bin/tastegeo-server');await transition(options);await ready();assert.notEqual(show('tastegeo-server.service').MainPID,replacedPid);record('owned current service with replaced executable can upgrade safely');
system('stop','tastegeo-server.service');unit('geo-qa-foreign.service',`/usr/bin/node ${root}/fixture.mjs 18081`);system('start','geo-qa-foreign.service');await delay(300);const foreign=show('geo-qa-foreign.service').MainPID;
await assert.rejects(transition(options),/PORT_IN_USE/);assert.equal(show('geo-qa-foreign.service').MainPID,foreign);assert.equal(show('tastegeo-server.service').MainPID,'0');record('foreign port owner blocks transition and is preserved');
system('stop','geo-qa-foreign.service');
unit('tastegeo.service',`/usr/bin/node ${root}/fixture.mjs 18081`,'RefuseManualStop=yes');system('start','tastegeo.service');await delay(300);const refused=show('tastegeo.service').MainPID;
await assert.rejects(transition({...options,executables:['/usr/bin/node','/usr/bin/tastegeo-server']}),/LEGACY_STOP_FAILED/);assert.equal(show('tastegeo.service').MainPID,refused);assert.equal(show('tastegeo-server.service').MainPID,'0');record('real systemd refusal to stop blocks new service');
unit('tastegeo.service',`/usr/bin/node ${root}/fixture.mjs 18081`);system('stop','tastegeo.service');unlinkSync(unitDir+'tastegeo.service');system('daemon-reload');
const lock=root+'/transition.lock';const holder=spawn('flock',['-n','-F',lock,'sleep','30']);await delay(300);
const contender=await command('flock',['-n',lock,'true']);assert.notEqual(contender.code,0);holder.kill();await new Promise(r=>holder.once('exit',r));await delay(100);
const retry=await command('flock',['-n',lock,'true']);
assert.equal(retry.code,0);record('concurrent transition refused and interrupted holder releases flock');
newServer(true);await transition(options);await ready();const configured=await request('/admin/samples');assert.equal(configured.status,200);assert.equal(JSON.parse(configured.body).available,true);record('real Native reads the configured sample catalog');
assert.ok(paths.every(p=>hash(p)===before[p]));record('all original catalog file hashes preserved');
writeFileSync(root+'/qa-native-token',token,{mode:0o600});
writeFileSync(root+'/linux-results.json',JSON.stringify({cases,nativeSha256:hash('/usr/bin/tastegeo-server'),protectedFiles:paths.length},null,2)+'\n');
