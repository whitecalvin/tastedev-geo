import {it} from 'node:test';
import assert from 'node:assert/strict';
import {parseRecoverySet,recoveryStep} from '../lib/tastegeo/recovery-set';
const set={version:1,setId:'11111111-1111-4111-8111-111111111111',backupId:'backup-1',backupSha256:'a'.repeat(64),manifestSha256:'b'.repeat(64),catalogFingerprint:'c'.repeat(64),databaseIdentity:'22222222-2222-4222-8222-222222222222',targets:['a','b']};
it('accepts only a bounded complete public recovery set',()=>{
  assert.deepEqual(parseRecoverySet(JSON.stringify(set)),set);
  for(const change of [{version:2},{trusted:true},{targets:['a','a']},{targets:[]},{backupId:'../file'},{backupSha256:'A'.repeat(64)},{targets:['a','b\n']}])assert.throws(()=>parseRecoverySet(JSON.stringify({...set,...change})));
  assert.throws(()=>parseRecoverySet(' '.repeat(12_289)));
});
it('restores progress from durable confirmation, generation and check state',()=>{
  assert.equal(recoveryStep({phase:'maintenance',externalMatches:true}),2);
  assert.equal(recoveryStep({phase:'maintenance',externalMatches:true,restoreConfirmed:true,setTrusted:true}),3);
  assert.equal(recoveryStep({phase:'needs_verification',externalMatches:false,restoreConfirmed:true,setTrusted:true}),4);
  assert.equal(recoveryStep({phase:'needs_verification',externalMatches:true,restoreConfirmed:true,setTrusted:true}),5);
  assert.equal(recoveryStep({phase:'verified',externalMatches:true,restoreConfirmed:true,setTrusted:true}),6);
  assert.equal(recoveryStep({phase:'verified',externalMatches:true,restoreConfirmed:true,setTrusted:false}),2);
});
