import {it} from 'node:test';
import assert from 'node:assert/strict';
import {recoveryBinding,matchesRecoveryBinding} from '../lib/tastegeo/recovery-binding';
it('binds operator actions to the status account, full connection, layer and revision',()=>{
  const args=['secret','owner','connection','ws:points','revision'] as const;
  const token=recoveryBinding(...args);assert(matchesRecoveryBinding(token,recoveryBinding(...args)));
  for(let i=0;i<args.length;i++){const changed=[...args] as string[];changed[i]+='-changed';assert(!matchesRecoveryBinding(token,recoveryBinding(changed[0],changed[1],changed[2],changed[3],changed[4])));}
});
it('rejects malformed or missing tokens without a comparison exception',()=>{
  const expected=recoveryBinding('secret','owner','target','layer','revision');
  for(const token of [null,undefined,{},'',expected.slice(1),'G'.repeat(64)])assert(!matchesRecoveryBinding(token,expected));
});
