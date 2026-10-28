import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, openSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve, join } from 'node:path';
import { createServer } from 'node:net';
const root=import.meta.dirname,repo=resolve(root,'../../..'),pg=join(repo,'resources/verification/windows-integrated-20261014/vendor/pgsql/bin'),cluster=join(root,'postgis');
const port=5586,env={...process.env,TEMP:join(root,'temp'),TMP:join(root,'temp')};mkdirSync(env.TEMP,{recursive:true});
for(const k of Object.keys(env))if(/^(PG|POSTGIS|DATABASE)/.test(k))delete env[k];
function run(name,args,log){const fd=openSync(join(root,log+'.log'),'a');const r=spawnSync(join(pg,name+'.exe'),args,{cwd:root,env,windowsHide:true,stdio:['ignore',fd,fd]});assert.equal(r.status,0,log+' failed');}
if(process.argv[2]==='stop'){
 assert(existsSync(join(cluster,'PG_VERSION')));
 const ownership=spawnSync(join(pg,'psql.exe'),['-X','-At','-h','127.0.0.1','-p',String(port),'-U','persistence_admin','-d','persistence','-c',"SHOW data_directory;"],{cwd:root,env,windowsHide:true,encoding:'utf8'});
 assert.equal(ownership.status,0);assert.equal(ownership.stdout.trim().replaceAll('\\','/').toLowerCase(),cluster.replaceAll('\\','/').toLowerCase(),'Exact owned data directory before stop');
 writeFileSync(join(root,'pg-stop-ownership.log'),ownership.stdout);run('pg_ctl',['-D',cluster,'-m','fast','-w','stop'],'pg-stop');
}else{
 assert(!existsSync(join(cluster,'PG_VERSION')),'Preserve existing cluster; resume explicitly after checking its state');
 await new Promise((ok,fail)=>{const s=createServer();s.once('error',fail);s.listen(port,'127.0.0.1',()=>s.close(ok));});
 run('initdb',['-D',cluster,'-U','persistence_admin','-A','trust','--encoding=UTF8','--no-locale'],'pg-init');
 run('pg_ctl',['-D',cluster,'-l',join(root,'postgres.log'),'-o','-h 127.0.0.1 -p '+port,'-w','start'],'pg-start');
 run('createdb',['-h','127.0.0.1','-p',String(port),'-U','persistence_admin','persistence'],'pg-createdb');
 const sql="CREATE EXTENSION postgis; CREATE SCHEMA qa_publish; CREATE TABLE qa_publish.points(id bigint PRIMARY KEY,name text NOT NULL,geom geometry(Point,4326) NOT NULL); INSERT INTO qa_publish.points VALUES(1,'preserved',ST_SetSRID(ST_MakePoint(127,37),4326)); CREATE ROLE persistence_reader LOGIN; GRANT CONNECT ON DATABASE persistence TO persistence_reader; GRANT USAGE ON SCHEMA qa_publish TO persistence_reader; GRANT SELECT ON ALL TABLES IN SCHEMA qa_publish TO persistence_reader; SELECT current_setting('data_directory'),postgis_version();";
 writeFileSync(join(root,'fixture.sql'),sql+'\n');run('psql',['-X','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',String(port),'-U','persistence_admin','-d','persistence','-f',join(root,'fixture.sql')],'pg-fixture');
 const observed=readFileSync(join(root,'pg-fixture.log'),'utf8').replaceAll('\\','/');assert(observed.includes(cluster.replaceAll('\\','/')),'Exact isolated cluster ownership');
 writeFileSync(join(root,'postgis-ready.json'),JSON.stringify({port,cluster,owned:true,readerRole:'persistence_reader',table:'qa_publish.points',rows:1,productionTouched:false},null,2));console.log('Owned PostGIS ready on5586; readonly fixture role');
}
