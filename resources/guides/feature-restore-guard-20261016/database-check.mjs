import {spawnSync} from 'node:child_process';
import {readFileSync,writeFileSync} from 'node:fs';
import {join,resolve} from 'node:path';
import assert from 'node:assert/strict';
const repo=resolve(import.meta.dirname,'../../..'),root=join(repo,'resources/verification/feature-restore-guard-20261016'),pg=join(repo,'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe');
function sql(db,q){const r=spawnSync(pg,['-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p','5567','-U','geo_edit_recovery','-d',db,'-c',q],{encoding:'utf8',windowsHide:true});assert.equal(r.status,0,r.stderr);return r.stdout.trim();}
assert(sql('postgres','SHOW data_directory').replaceAll('\\','/').includes(root.replaceAll('\\','/')));
const backup=JSON.parse(JSON.parse(readFileSync(join(root,'backup-snapshot.json'))).snapshot),databases=[];
for(const database of ['geo_edit_recovery','restore_consistent','restore_incomplete']) {
 const rows=JSON.parse(sql(database,'SELECT json_agg(t ORDER BY id) FROM (SELECT id,name,ST_AsEWKT(geom) geom FROM qa_publish.points)t'));
 const operations=JSON.parse(sql(database,'SELECT json_agg(t ORDER BY key) FROM (SELECT key,scope,digest,result FROM tastegeo_edit.operations)t'));
 const activeLocks=Number(sql(database,"SELECT (SELECT count(*) FROM edit_locks.qa_tokens WHERE expires_at>clock_timestamp())+(SELECT count(*) FROM edit_locks.qa_features WHERE expires_at>clock_timestamp())+(SELECT count(*) FROM edit_locks.qa_mutations WHERE expires_at>clock_timestamp())"));
 const original=rows.find(r=>r.id===1);assert.deepEqual(original,{id:1,name:'preserved',geom:'SRID=4326;POINT(127 37)'});assert.equal(activeLocks,0);
 if(database==='geo_edit_recovery'){assert.deepEqual(rows,backup.data);assert.deepEqual(operations,backup.operations);}
 databases.push({database,generation:sql(database,'SELECT generation FROM tastegeo_edit.recovery'),rows,operations,activeLocks,original});
}
assert.equal(databases[0].rows.length,4);assert.equal(databases[1].rows.length,5);assert.equal(databases[2].rows.length,5);
writeFileSync(join(root,'database-outcomes.json'),JSON.stringify({pass:true,originalPreservedAll:true,sourceUnchangedFromBackup:true,databases,at:new Date().toISOString()},null,2));console.log('All three isolated databases preserve original and zero active locks; source snapshot unchanged');
