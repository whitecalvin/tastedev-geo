import {type Change, type EditFeature} from './feature-edit';
import { k } from '@/lib/i18n/format';

/** Comparison is descriptive; adopting changes never submits a transaction. */
export function compareRecoveryChanges(changes: Change[], current: EditFeature[]) {
  return changes.map(change=>({id:change.id,kind:change.kind,original:change.kind==='insert'?null:change.original,
    requested:change,current:change.kind==='insert'?null:current.find(one=>one.id===change.id)??null}));
}
export function rebaseRecoveryChanges(changes: Change[], current: EditFeature[], selected: string[]): Change[] {
  if(new Set(selected).size!==selected.length || selected.some(id=>!changes.some(c=>c.id===id))) throw new Error(k('선택한 변경을 확인하세요.'));
  return changes.filter(c=>selected.includes(c.id)).map(c=>{
    if(c.kind==='insert') return c;
    const original=current.find(one=>one.id===c.id);
    if(!original) throw new Error(k('현재 없는 피처는 새 요청에 포함할 수 없습니다.'));
    return {...c,original};
  });
}
