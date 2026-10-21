import {spawnSync,spawn} from 'node:child_process';
import {resolve,join} from 'node:path';
import {openSync,writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const root=import.meta.dirname,repo=resolve(root,'../../..'),pg=join(repo,'resources/verification/windows-integrated-20261014/vendor/pgsql/bin'),cluster=join(root,'postgis');
function run(name,args,log){const fd=openSync(join(root,log+'.log'),'a');const r=spawnSync(join(pg,name+'.exe'),args,{cwd:root,windowsHide:true,stdio:['ignore',fd,fd]});assert.equal(r.status,0,log);}
function ownership(){const r=spawnSync(join(pg,'psql.exe'),['-X','-At','-h','127.0.0.1','-p','5584','-U','wizard_admin','-d','wizard','-c','SHOW data_directory'],{encoding:'utf8',windowsHide:true});assert.equal(r.status,0);assert.equal(r.stdout.trim().replaceAll('\\','/').toLowerCase(),cluster.replaceAll('\\','/').toLowerCase());writeFileSync(join(root,'pg-final-ownership.log'),r.stdout);}
try{
 const status=spawnSync(join(pg,'pg_ctl.exe'),['-D',cluster,'status'],{windowsHide:true,stdio:'ignore'});
 if(status.status!==0)run('pg_ctl',['-D',cluster,'-l',join(root,'postgres-final.log'),'-o','-h 127.0.0.1 -p 5584','-w','start'],'pg-final-start');
 ownership();const verify=spawnSync(process.execPath,[join(root,'verify-pg.mjs')],{cwd:repo,windowsHide:true,stdio:'inherit'});assert.equal(verify.status,0);
 const child=spawn(process.execPath,['--import','./apps/admin/node_modules/tsx/dist/loader.mjs',join(root,process.argv[3]||'business-final.mjs'),process.argv[2]||'actual-3'],{cwd:repo,windowsHide:true,stdio:'inherit'});process.exitCode=await new Promise((ok,fail)=>{child.on('error',fail);child.on('close',ok);});
}finally{ownership();run('pg_ctl',['-D',cluster,'-m','fast','-w','stop'],'pg-final-stop');}
