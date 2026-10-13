import {spawn} from 'node:child_process';
import {createWriteStream,readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {join} from 'node:path';
const repo='D:/works/projects/GXSOFT/TASTEDEV/sources/v1.0/tastedev-geo',root=join(repo,'resources/verification/sso-gap-20261014'),app=join(root,'admin');
const inputs=JSON.parse(readFileSync(join(repo,'resources/verification/recovered-sso-20261014/hash-verified/admin-production-final.inputs.json'),'utf8'));
const sha=file=>createHash('sha256').update(readFileSync(file)).digest('hex');
for(const x of inputs){const file=join(app,x.path.replace(/^apps\/admin\//,''));if(sha(file)!==x.sha256)throw Error('Snapshot changed: '+x.path);}
const env={...process.env};for(const key of Object.keys(env))if(/^(TASTEGEO|GEOSERVER|POSTGIS|PG|DATABASE|NEXT_PUBLIC|KC_)/.test(key))delete env[key];Object.assign(env,{NODE_ENV:'production',NEXT_TELEMETRY_DISABLED:'1'});
const logPath=join(root,'admin-production-gap.log'),log=createWriteStream(logPath,{flags:'wx'}),started=new Date().toISOString();
const child=spawn(process.execPath,[join(app,'node_modules/next/dist/bin/next'),'build','--webpack'],{cwd:app,env,windowsHide:true,stdio:['ignore','pipe','pipe']});child.stdout.pipe(log,{end:false});child.stderr.pipe(log,{end:false});const exitCode=await new Promise(resolve=>{child.on('error',()=>resolve(1));child.on('close',code=>resolve(code??1));});await new Promise(resolve=>log.end(resolve));
writeFileSync(join(root,'admin-production-gap.result.json'),JSON.stringify({gate:'production artifact regeneration only',reason:'old owned Admin executable deleted; current original inputs recovered and identical',started,ended:new Date().toISOString(),exitCode,logSha256:sha(logPath),inputsManifestSha256:sha(join(repo,'resources/verification/recovered-sso-20261014/hash-verified/admin-production-final.inputs.json')),sourceHead:'79404430792d97aed2fa572da29aab722b65bac1'},null,2)+'\n');console.log('Missing production artifact regeneration',exitCode===0?'PASS':'FAIL');process.exitCode=exitCode;
