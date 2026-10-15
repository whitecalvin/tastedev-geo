import {spawnSync} from 'node:child_process';
import {join,resolve} from 'node:path';
import assert from 'node:assert/strict';
const repo=resolve(import.meta.dirname,'../../..'),root=join(repo,'resources/verification/feature-restore-guard-20261016'),pg=join(repo,'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe');
function sql(q){const r=spawnSync(pg,['-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p','5567','-U','geo_edit_recovery','-d','restore_incomplete','-c',q],{encoding:'utf8',windowsHide:true});assert.equal(r.status,0,r.stderr);return r.stdout.trim();}
assert(sql('SHOW data_directory').replaceAll('\\','/').includes(root.replaceAll('\\','/')));assert.equal(sql('SELECT generation FROM tastegeo_edit.recovery'),'33333333-3333-4333-8333-333333333333');assert.equal(sql("SELECT count(*) FROM qa_publish.points WHERE name='missing_receipt_denied'"),'0');sql('ALTER TABLE tastegeo_edit.operations_preserved RENAME TO operations');console.log('Owned result table restored without deleting any row');
