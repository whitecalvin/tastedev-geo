import {spawnSync} from 'node:child_process';
import {readFileSync,writeFileSync,existsSync,cpSync,openSync,closeSync} from 'node:fs';
import {join,resolve} from 'node:path';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
const repo=resolve(import.meta.dirname,'../../..'),root=join(repo,'resources/verification/feature-restore-guard-20261016'),pg=join(repo,'resources/verification/windows-integrated-20261014/vendor/pgsql/bin');
const args=['-h','127.0.0.1','-p','5567','-U','geo_edit_recovery'];
const sha=p=>createHash('sha256').update(readFileSync(p)).digest('hex');
function run(file,more){if(file==='pg_ctl'){const fd=openSync(join(root,'pg-control.log'),'a');const r=spawnSync(join(pg,file+'.exe'),more,{windowsHide:true,stdio:['ignore',fd,fd]});closeSync(fd);assert.equal(r.status,0,'Owned PG control');return '';} const r=spawnSync(join(pg,file+'.exe'),more,{encoding:'utf8',windowsHide:true});assert.equal(r.status,0,r.stderr);return r.stdout.trim();}
function sql(db,q){return run('psql',['-X','-At','-v','ON_ERROR_STOP=1',...args,'-d',db,'-c',q]);}
const mode=process.argv[2],backup=join(root,'consistent.dump');
if(mode!=='start') assert(sql('postgres','SHOW data_directory').replaceAll('\\','/').includes(root.replaceAll('\\','/')),'Owned isolated cluster required');
if(mode==='backup'||mode==='backup-receipt-resume') {
 if(mode==='backup') {
 assert(!existsSync(backup),'Preserve previous backup');
 run('pg_dump',[...args,'-d','geo_edit_recovery','-Fc','-f',backup]);
 cpSync(join(root,'state/edit-operations'),join(root,'backup-admissions'),{recursive:true,errorOnExist:true,force:false});
 } else {assert(existsSync(backup)&&existsSync(join(root,'backup-admissions')));}
 writeFileSync(join(root,'backup-snapshot.json'),JSON.stringify({sha256:sha(backup),database:'geo_edit_recovery',generation:readFileSync(join(root,'generation.txt'),'utf8').trim(),snapshot:sql('geo_edit_recovery',"SELECT json_build_object('rows',(SELECT count(*) FROM qa_publish.points),'receipts',(SELECT count(*) FROM tastegeo_edit.operations),'original',(SELECT row_to_json(t) FROM (SELECT id,name,ST_AsEWKT(geom) geom FROM qa_publish.points WHERE id=1)t),'data',(SELECT json_agg(t ORDER BY id) FROM (SELECT id,name,ST_AsEWKT(geom) geom FROM qa_publish.points)t),'operations',(SELECT json_agg(t ORDER BY key) FROM (SELECT key,scope,digest,result FROM tastegeo_edit.operations)t),'generation',(SELECT generation FROM tastegeo_edit.recovery))"),at:new Date().toISOString()},null,2));
} else if(mode==='consistent'||mode==='incomplete') {
 const manifest=JSON.parse(readFileSync(join(root,'backup-snapshot.json')));assert.equal(sha(backup),manifest.sha256);
 const db=mode==='consistent'?'restore_consistent':'restore_incomplete';
 assert.equal(sql('postgres',"SELECT count(*) FROM pg_database WHERE datname='"+db+"'"),'0','Never overwrite an existing database');
 run('createdb',[...args,db]);run('pg_restore',[...args,'-d',db,'--exit-on-error',backup]);
 const restored=sql(db,"SELECT json_build_object('rows',(SELECT count(*) FROM qa_publish.points),'receipts',(SELECT count(*) FROM tastegeo_edit.operations),'original',(SELECT row_to_json(t) FROM (SELECT id,name,ST_AsEWKT(geom) geom FROM qa_publish.points WHERE id=1)t),'data',(SELECT json_agg(t ORDER BY id) FROM (SELECT id,name,ST_AsEWKT(geom) geom FROM qa_publish.points)t),'operations',(SELECT json_agg(t ORDER BY key) FROM (SELECT key,scope,digest,result FROM tastegeo_edit.operations)t),'generation',(SELECT generation FROM tastegeo_edit.recovery))");
 assert.deepEqual(JSON.parse(restored),JSON.parse(manifest.snapshot));
 const generation=mode==='consistent'?'22222222-2222-4222-8222-222222222222':'33333333-3333-4333-8333-333333333333';
 sql(db,"UPDATE tastegeo_edit.recovery SET generation='"+generation+"' WHERE singleton");
 if(mode==='incomplete') sql(db,'ALTER TABLE tastegeo_edit.operations RENAME TO operations_preserved');
 writeFileSync(join(root,'restore-'+mode+'-outcome.json'),JSON.stringify({pass:true,database:db,generation,backupSha256:manifest.sha256,snapshotMatched:true,restored:JSON.parse(restored),incomplete:mode==='incomplete',originalDatabasePreserved:true,at:new Date().toISOString()},null,2));
 writeFileSync(join(root,'database.txt'),db);writeFileSync(join(root,'generation.txt'),generation);
} else if(mode==='immediate-stop'||mode==='start') {
 if(mode==='immediate-stop') {
  const lines=readFileSync(join(root,'postgis/postmaster.pid'),'utf8').split(/\r?\n/);assert.equal(resolve(lines[1]),resolve(root,'postgis'));assert.equal(lines[3],'5567');
  run('pg_ctl',['-D',join(root,'postgis'),'-m','immediate','-w','stop']);
 } else run('pg_ctl',['-D',join(root,'postgis'),'-l',join(root,'postgis.log'),'-o','-h 127.0.0.1 -p 5567','-w','start']);
 writeFileSync(join(root,'pg-'+mode+'-'+Date.now()+'.json'),JSON.stringify({mode,ownedCluster:true,at:new Date().toISOString()}));
} else throw Error('Unknown fixture operation');
console.log('Owned restore fixture '+mode+' complete');
