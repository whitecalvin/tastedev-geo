'use client';
import {useState} from 'react';
import {buttonClass} from '@/lib/ui';
import {Notice} from '@/components/ui/notice';
import {useT} from '@/lib/i18n/client';
import {EDIT_SRS,parseEditFeatures,type Change,type EditFeature,type FeatureSchema} from '@/lib/tastegeo/feature-edit';
import {compareRecoveryChanges,rebaseRecoveryChanges} from '@/lib/tastegeo/feature-recovery';
type Comparison={current:EditFeature[];generation:string};
export function BlockedDraftComparison({owner,layer,generation,operationKey,changes,onAdopt,disabled}:{owner:string;layer:string;generation:string;operationKey:string;changes:Change[];disabled:boolean;onAdopt:(changes:Change[],generation:string)=>void}) {
  const t=useT(),[comparison,setComparison]=useState<Comparison|null>(null),[selected,setSelected]=useState<string[]>([]),[message,setMessage]=useState(''),[busy,setBusy]=useState(false);
  async function compare() {
    setBusy(true);setMessage('');setComparison(null);setSelected([]);
    try {
      const headers={'x-tastegeo-draft-owner':owner};
      const prepared=await fetch('/api/tastegeo/features/operations?'+new URLSearchParams({prepare:'true',layer,previous:operationKey}),{headers,cache:'no-store'});
      const body=await prepared.json();if(!prepared.ok)throw new Error(body.message||`HTTP ${prepared.status}`);
      if(body.generation===generation)throw new Error(t('같은 세대의 미확정 요청은 저장 결과 확인으로 처리하세요.'));
      const ids=changes.filter(c=>c.kind!=='insert').map(c=>c.id);
      if(ids.length>200)throw new Error(t('비교할 피처가 너무 많습니다.'));
      let current:EditFeature[]=[];
      if(ids.length) {
        const schemaResponse=await fetch('/api/tastegeo/features/schema?'+new URLSearchParams({layer}),{headers,cache:'no-store'});
        if(!schemaResponse.ok)throw new Error(t('스키마를 읽지 못했습니다.'));
        const schema=await schemaResponse.json() as FeatureSchema;
        const response=await fetch('/api/tastegeo/features?'+new URLSearchParams({layer,idsJson:JSON.stringify(ids),count:String(ids.length),srsName:EDIT_SRS}),{headers,cache:'no-store'});
        if(!response.ok)throw new Error(t('현재 피처를 읽지 못했습니다.'));
        current=parseEditFeatures(await response.text(),schema);
      }
      setComparison({current,generation:body.generation});
    } catch(error) {setMessage(error instanceof Error?error.message:t('비교하지 못했습니다.'));}
    finally {setBusy(false);}
  }
  return <details className="border border-line p-2"><summary className="cursor-default text-sm">{t('차단된 초안과 현재 데이터 비교')}</summary><div className="mt-2 flex flex-col gap-2 text-sm">
    <p>{t('이전 요청은 재전송하지 않습니다. 추가 피처가 복원 데이터에 이미 있을 수 있으므로 직접 대조한 변경만 선택하세요. 선택한 변경은 새 요청으로 준비되며 저장 버튼을 눌러야 전송됩니다.')}</p>
    <button type="button" className={buttonClass} disabled={disabled||busy} onClick={()=>void compare()}>{t('현재 데이터 비교')}</button>
    {comparison?compareRecoveryChanges(changes,comparison.current).map(row=><label key={row.id} className="flex min-w-0 items-start gap-2"><input type="checkbox" disabled={disabled||busy||(row.kind!=='insert'&&!row.current)} checked={selected.includes(row.id)} onChange={e=>setSelected(old=>e.target.checked?[...old,row.id]:old.filter(id=>id!==row.id))}/><div className="min-w-0 flex-1"><span>{row.kind} · {row.id}{row.kind!=='insert'&&!row.current?' · '+t('현재 없는 피처'):''}</span><dl className="mt-1 grid min-w-0 gap-2 md:grid-cols-3">
      {[[t('원본'),row.original?{[t('속성')]:row.original.properties,[t('도형')]:row.original.geometry}:null],
        [t('요청 변경'),row.requested.kind==='delete'?{[t('삭제')]:true}:{[t('속성')]:row.requested.properties,[t('도형')]:row.requested.geometry}],
        [t('현재'),row.current?{[t('속성')]:row.current.properties,[t('도형')]:row.current.geometry}:null]].map(([label,value])=><div key={String(label)} className="min-w-0 border border-line p-2"><dt className="font-medium">{String(label)}</dt><dd><pre className="max-h-32 overflow-auto whitespace-pre-wrap break-all">{JSON.stringify(value,null,2)}</pre></dd></div>)}
    </dl></div></label>):null}
    {comparison?<button type="button" className={buttonClass} disabled={disabled||busy||!selected.length} onClick={()=>{try{onAdopt(rebaseRecoveryChanges(changes,comparison.current,selected),comparison.generation);}catch(error){setMessage(error instanceof Error?error.message:t('준비하지 못했습니다.'));}}}>{t('선택한 변경을 새 요청으로 준비')}</button>:null}
    {message?<Notice tone="warning">{t(message)}</Notice>:null}
  </div></details>;
}
