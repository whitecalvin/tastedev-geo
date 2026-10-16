import {spawnSync} from 'node:child_process';
import {readFileSync,writeFileSync} from 'node:fs';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
const repo=resolve(import.meta.dirname,'../../..'),root=join(repo,'resources/verification/restore-consistency-20261017-exact');
const pg=join(repo,'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe');
function sql(db,q,user='geo_consistency_exact_app'){
 assert(/^[a-z_]+$/.test(db));
 const r=spawnSync(pg,['-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p','5579','-U',user,'-d',db,'-c',q],{encoding:'utf8',windowsHide:true});assert.equal(r.status,0,r.stderr);return r.stdout.trim();
}
assert.equal(sql('geo_consistency_exact_owner','SHOW data_directory','geo_consistency_exact_owner').replaceAll('\\','/').toLowerCase(),join(root,'postgis').replaceAll('\\','/').toLowerCase());
const state=JSON.parse(readFileSync(join(root,'scenario-state.json'),'utf8'));
const rows=[];
for(const db of ['geo_consistency_exact_owner',...state.restored]){
 const row=JSON.parse(sql(db,`SELECT json_build_object('database',current_database(),'role',current_user,'phase',phase,'revision',revision,'check',check_result,'generation',generation,'manifest',manifest::jsonb,'observed',observed_manifest::jsonb,'points',(SELECT count(*) FROM qa_publish.points),'receipts',(SELECT count(*) FROM tastegeo_edit.operations),'measureM',(SELECT ST_M(geom) FROM qa_publish.measured WHERE id=1),'activeLocks',(SELECT count(*) FROM edit_locks.qa_tokens)+(SELECT count(*) FROM edit_locks.qa_features)+(SELECT count(*) FROM edit_locks.qa_mutations)) FROM tastegeo_edit.recovery WHERE singleton`));
 assert.equal(row.role,'geo_consistency_exact_app');rows.push(row);
}
const measured=rows.find(r=>r.database==='measure_restore');assert.equal(measured.check,'CONTENT_MISMATCH');assert.equal(measured.phase,'needs_verification');assert.equal(measured.measureM,2);
const changed=measured.manifest.targets.filter(t=>JSON.stringify(t)!==JSON.stringify(measured.observed.targets.find(n=>n.table===t.table))).map(t=>t.table);
assert.deepEqual(changed,['"qa_publish"."measured"']);assert.equal(measured.manifest.version,2);assert.equal(measured.manifest.rowEncoding,'postgres-record-text-v2');
const legacyEqual=sql('measure_restore',`SELECT (SELECT row_to_json(t)::text FROM (SELECT 1 AS id,ST_GeomFromEWKT('SRID=4326;POINT M(127 37 1)') AS geom)t)=(SELECT row_to_json(t)::text FROM qa_publish.measured t WHERE id=1)`);assert.equal(legacyEqual,'t');
const sourceOriginal=JSON.parse(sql('geo_consistency_exact_owner',`SELECT json_build_object('id',id,'name',name,'geometry',ST_AsEWKT(geom)) FROM qa_publish.points WHERE id=1`));assert.deepEqual(sourceOriginal,{id:1,name:'preserved',geometry:'SRID=4326;POINT(127 37)'});
assert(rows.every(r=>r.activeLocks===0));
writeFileSync(join(root,'database-outcomes.json'),JSON.stringify({pass:true,sourceOriginal,legacyJsonEqualDespiteChangedM:true,exactChangedTargets:changed,rows},null,2));console.log('Read-only minimum-role database outcomes and M regression=PASS');
