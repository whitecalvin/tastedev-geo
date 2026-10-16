import {it} from 'node:test';
import assert from 'node:assert/strict';
import {compareRecoveryChanges,rebaseRecoveryChanges} from '../lib/tastegeo/feature-recovery';
import {type Change,type EditFeature} from '../lib/tastegeo/feature-edit';
import {requiredRole} from '../lib/auth/roles';
const original:EditFeature={id:'points.1',geometry:null,properties:{name:'old'}};
const current={...original,properties:{name:'restored'}};
const changes:Change[]=[{kind:'update',id:original.id,original,properties:{name:'draft'}},{kind:'insert',id:'new-1',geometry:null,properties:{name:'new'}},{kind:'delete',id:'points.2',original:{...original,id:'points.2'}}];
it('compares without mutation and rebases only explicitly selected changes on current originals',()=>{
  const before=JSON.stringify(changes),rows=compareRecoveryChanges(changes,[current]);
  assert.equal(rows[0].current,current);assert.equal(rows[2].current,null);
  assert.deepEqual(rebaseRecoveryChanges(changes,[current],[]),[]);
  const [next]=rebaseRecoveryChanges(changes,[current],['points.1']);assert(next.kind==='update');assert.equal(next.original,current);assert.deepEqual(next.properties,{name:'draft'});
  assert.equal(JSON.stringify(changes),before);
  assert.deepEqual(rebaseRecoveryChanges(changes,[current],['new-1']),[changes[1]]);
});
it('rejects missing, duplicate and unknown selections; maintenance endpoints require admin',()=>{
  for(const ids of [['points.2'],['points.1','points.1'],['foreign']])assert.throws(()=>rebaseRecoveryChanges(changes,[current],ids));
  for(const method of ['GET','POST'])assert.equal(requiredRole(method,'/api/tastegeo/features/recovery'),'admin');
});
