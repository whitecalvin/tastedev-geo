import {spawnSync} from 'node:child_process';
import {readFileSync,writeFileSync} from 'node:fs';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
const repo=resolve(import.meta.dirname,'../../..'),root=join(repo,'resources/verification/recovery-maintenance-20261016');
function gate(args){const r=spawnSync(process.execPath,[join(import.meta.dirname,'gate.mjs'),...args],{cwd:repo,stdio:'inherit',windowsHide:true});assert.equal(r.status,0,args[0]);}
if(process.argv[2]!=='tests')gate(['rust-release-final-compile','cargo','test','--workspace','--release','--no-run','--message-format=json']);
const rows=readFileSync(join(root,'rust-release-final-compile.log'),'utf8').split('\n').flatMap(line=>{try{return [JSON.parse(line)];}catch{return [];}});
const bins=rows.filter(r=>r.reason==='compiler-artifact'&&r.profile.test&&r.executable&&/crates[\\/]tastegeo-(server|store-postgis)[\\/]/.test(r.target.src_path));assert(bins.length>=5);
writeFileSync(join(root,'release-final-binaries.json'),JSON.stringify(bins.map(r=>({name:r.target.name,source:r.target.src_path,executable:r.executable})),null,2));
for(let i=0;i<bins.length;i++)gate(['rust-release-final-'+i,'exec',bins[i].executable]);
