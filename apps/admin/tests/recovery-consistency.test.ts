import test from 'node:test';
import assert from 'node:assert/strict';
import {changedRecoveryTargets,recoveryCheckMessage,type RecoveryManifest} from '../lib/tastegeo/recovery-consistency';
const base:RecoveryManifest={version:1,databaseIdentity:'db-one',targets:[{table:'points',rows:1,sha256:'a'},{table:'operations',rows:1,sha256:'b'}]};
test('reports changed, missing and foreign restore targets without displaying row contents',()=>{
  const changed:RecoveryManifest={...base,databaseIdentity:'db-two',targets:[{table:'points',rows:1,sha256:'changed'}]};
  assert.deepEqual(changedRecoveryTargets(base,changed),['databaseIdentity','points','operations']);
  assert.deepEqual(changedRecoveryTargets(base,structuredClone(base)),[]);
  assert.deepEqual(changedRecoveryTargets(base,null),[]);
});
test('every failed consistency result gives a concrete action and keeps writes closed',()=>{
  for(const code of ['MISSING_MANIFEST','BASELINE_MISMATCH','CONTENT_MISMATCH'])assert.match(recoveryCheckMessage(code),/확인|복원/);
  assert.match(recoveryCheckMessage('EXTERNAL_MANIFEST_REQUIRED'),/외부/);
  assert.match(recoveryCheckMessage('future-code'),/재개하지/);
});

test('catalog and missing registration are reported without row contents or credentials',()=>{
 const before:RecoveryManifest={...base,catalog:{fingerprint:'old',layers:[]}};
 const after:RecoveryManifest={...base,catalog:{fingerprint:'new',layers:[]},coverageMissing:['"public"."new_points"']};
 assert.deepEqual(changedRecoveryTargets(before,after),['catalog','"public"."new_points"']);
 for(const code of ['TARGETS_MISSING','CATALOG_CHANGED','CATALOG_UNAVAILABLE','CATALOG_CONNECTION_SCOPE_UNSUPPORTED'])assert.match(recoveryCheckMessage(code),/확인|등록|복원/);
});
