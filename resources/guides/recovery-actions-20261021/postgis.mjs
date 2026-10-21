import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, openSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve, join } from 'node:path';
import { createServer } from 'node:net';
const root=import.meta.dirname,repo=resolve(root,'../../..'),pg=join(repo,'resources/verification/windows-integrated-20261014/vendor/pgsql/bin'),cluster=join(root,'postgis');
const port=5584,env={...process.env,TEMP:join(root,'temp'),TMP:join(root,'temp')};mkdirSync(env.TEMP,{recursive:true});
for(const k of Object.keys(env))if(/^(PG|POSTGIS|DATABASE)/.test(k))delete env[k];
function run(name,args,log){const fd=openSync(join(root,log+'.log'),'a');const r=spawnSync(join(pg,name+'.exe'),args,{cwd:root,env,windowsHide:true,stdio:['ignore',fd,fd]});assert.equal(r.status,0,log+' failed');}
if(process.argv[2]==='stop'){
 assert(existsSync(join(cluster,'PG_VERSION')));
 const ownership=spawnSync(join(pg,'psql.exe'),['-X','-At','-h','127.0.0.1','-p',String(port),'-U','wizard_admin','-d','wizard','-c',"SHOW data_directory;"],{cwd:root,env,windowsHide:true,encoding:'utf8'});
 assert.equal(ownership.status,0);assert.equal(ownership.stdout.trim().replaceAll('\\','/').toLowerCase(),cluster.replaceAll('\\','/').toLowerCase(),'Exact owned data directory before stop');
 writeFileSync(join(root,'pg-stop-ownership.log'),ownership.stdout);run('pg_ctl',['-D',cluster,'-m','fast','-w','stop'],'pg-stop');
}else{
 assert(!existsSync(join(cluster,'PG_VERSION')),'Preserve existing cluster; resume explicitly after checking its state');
 await new Promise((ok,fail)=>{const s=createServer();s.once('error',fail);s.listen(port,'127.0.0.1',()=>s.close(ok));});
 run('initdb',['-D',cluster,'-U','wizard_admin','-A','trust','--encoding=UTF8','--no-locale'],'pg-init');
 run('pg_ctl',['-D',cluster,'-l',join(root,'postgres.log'),'-o','-h 127.0.0.1 -p '+port,'-w','start'],'pg-start');
 run('createdb',['-h','127.0.0.1','-p',String(port),'-U','wizard_admin','wizard'],'pg-createdb');
 let sql='';
 for(const file of ['receipt-schema.sql','lock-schema.sql','recovery-schema.sql'])sql+=readFileSync(join(repo,'resources/guides/recovery-set-20261017',file),'utf8')+'\n';
 sql+="INSERT INTO tastegeo_edit.recovery VALUES(true,'11111111-1111-4111-8111-111111111111');\n";
 for(const file of ['maintenance-schema.sql','consistency-schema.sql'])sql+=readFileSync(join(repo,'resources/guides/recovery-set-20261017',file),'utf8')+'\n';
 sql+=readFileSync(join(repo,'apps/admin/docs/RECOVERY_SET_SCHEMA.sql'),'utf8')+'\n';
 sql+="CREATE EXTENSION postgis; CREATE SCHEMA qa_publish; CREATE TABLE qa_publish.points(id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,name text NOT NULL,geom geometry(Point,4326) NOT NULL); INSERT INTO qa_publish.points(name,geom) VALUES('preserved',ST_SetSRID(ST_MakePoint(127,37),4326)); CREATE ROLE recovery_app LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE; GRANT CONNECT ON DATABASE wizard TO recovery_app; GRANT USAGE ON SCHEMA public,qa_publish,tastegeo_edit,edit_locks TO recovery_app; GRANT SELECT,INSERT,UPDATE,DELETE ON qa_publish.points TO recovery_app; GRANT USAGE,SELECT ON ALL SEQUENCES IN SCHEMA qa_publish TO recovery_app; GRANT SELECT,INSERT ON tastegeo_edit.operations,tastegeo_edit.recovery_events TO recovery_app; GRANT SELECT,UPDATE ON tastegeo_edit.recovery TO recovery_app; GRANT SELECT ON tastegeo_edit.recovery_spec,tastegeo_edit.recovery_targets TO recovery_app; GRANT EXECUTE ON FUNCTION tastegeo_edit.lock_recovery_targets() TO recovery_app; GRANT SELECT,INSERT,UPDATE,DELETE ON ALL TABLES IN SCHEMA edit_locks TO recovery_app; INSERT INTO tastegeo_edit.recovery_targets VALUES('qa_publish','points'); UPDATE tastegeo_edit.recovery SET phase='normal'; SELECT current_setting('data_directory'),postgis_version();";
 writeFileSync(join(root,'fixture.sql'),sql+'\n');run('psql',['-X','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',String(port),'-U','wizard_admin','-d','wizard','-f',join(root,'fixture.sql')],'pg-fixture');
 const observed=readFileSync(join(root,'pg-fixture.log'),'utf8').replaceAll('\\','/');assert(observed.includes(cluster.replaceAll('\\','/')),'Exact isolated cluster ownership');
 writeFileSync(join(root,'postgis-ready.json'),JSON.stringify({port,cluster,owned:true,applicationRole:'recovery_app',table:'qa_publish.points',rows:1,productionTouched:false},null,2));console.log('Owned PostGIS ready on5584; limited feature-DML application role');
}
