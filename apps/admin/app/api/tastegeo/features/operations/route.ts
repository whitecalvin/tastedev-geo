import { executionConnection } from '@/lib/servers/connections';
import {createHash,createHmac,randomUUID} from 'node:crypto';
import {getAdminSession} from '@/lib/auth/session';
import {draftOwner} from '@/lib/auth/draft-owner';
import {forbiddenMessage,roleAtLeast} from '@/lib/auth/roles';
import {activeConnection} from '@/lib/servers/active';
import {requireApiUser,apiErrorResponse} from '@/lib/tastegeo/auth';
import {tasteGeoRequest} from '@/lib/tastegeo/client';
import {fetchFeatureSchema,LAYER_NAME} from '@/lib/tastegeo/feature-edit-server';
import {transactionXml} from '@/lib/tastegeo/feature-edit';
import {inspectFeatureOperation} from '@/lib/tastegeo/feature-transaction';
import {editIntentDirectory,readEditQuery,listEditQueries,restoreEditRequest,EditIntentError,validGeneration,nativeEditKey} from '@/lib/tastegeo/feature-save-intent';
import { translatorFor } from '@/lib/i18n/server';
export const dynamic='force-dynamic';
/** GET only inspects; a missing result never causes execution. */
export async function GET(request: Request) {
  const t = translatorFor(request);
  const denied=await requireApiUser(request); if(denied) return denied;
  const user=await getAdminSession(),connection=await activeConnection();
  const reply=(body: unknown,status=200)=>Response.json(body,{status,headers:{'cache-control':'no-store'}});
  if(!user || !connection || connection.kind!=='tastegeo') return reply({message:t('TASTEGEO 연결이 필요합니다.')},400);
  if(request.headers.has('x-tastegeo-server-id') && request.headers.get('x-tastegeo-server-id')!==connection.id) return reply({message:t('선택한 연결이 바뀌었습니다.')},409);
  const owner=draftOwner(user.userId,process.env.TASTEGEO_OIDC_ISSUER),target=createHash('sha256').update(JSON.stringify(executionConnection(connection))).digest('hex');
  const secret=process.env.TASTEGEO_ADMIN_SESSION_SECRET; if(!secret) return reply({message:t('저장 복구 설정이 필요합니다.')},503);
  const params=new URL(request.url).searchParams,key=params.get('key'),layer=params.get('layer');
  const scope=createHmac('sha256',secret).update(JSON.stringify([owner,connection])).digest('hex');
  try {
    if(params.get('prepare')==='true') {
      const previous=params.get('previous');
      const prior=previous?await readEditQuery(editIntentDirectory(),previous,owner,target):null;
      if(!layer || !LAYER_NAME.test(layer)) return reply({message:t('레이어 이름을 확인하세요.')},400);
      const found=await fetchFeatureSchema(layer,connection); if(!('schema' in found)) return reply(found,found.status);
      const response=await tasteGeoRequest('/rest/feature-edit-operations/'+randomUUID(),{method:'POST',headers:{'content-type':'application/xml','x-tastegeo-edit-owner':scope,'x-tastegeo-edit-digest':'0'.repeat(64),'x-tastegeo-edit-mode':'generation'},body:transactionXml(found.schema,[{kind:'delete',id:found.schema.typeName+'.0',original:{id:found.schema.typeName+'.0',geometry:null,properties:{}}}])},undefined,connection);
      if(!response.ok) return reply({message:t('복구 세대와 DB 상태를 확인하지 못했습니다.')},503);
      const result=await response.json(); if(!validGeneration(result.generation)) return reply({message:t('복구 세대를 확인하지 못했습니다.')},503);
      if(prior && (prior.layer!==layer || prior.generation===result.generation)) return reply({message:t('같은 연결의 차단된 이전 세대 요청만 비교할 수 있습니다.')},409);
      return reply({generation:result.generation});
    }
    if(!key) return reply(await listEditQueries(editIntentDirectory(),owner,target,params.get('after')??''));
    const query=await readEditQuery(editIntentDirectory(),key,owner,target);
    if(layer && query.layer!==layer || params.has('generation') && query.generation!==params.get('generation')) return reply({message:t('원래 저장 대상과 복구 세대를 확인하세요.')},409);
    const status=await inspectFeatureOperation(()=>tasteGeoRequest('/rest/feature-edit-operations/'+nativeEditKey(key,query.nativeTarget),{method:'POST',headers:{'content-type':'application/xml','x-tastegeo-edit-owner':scope,'x-tastegeo-edit-digest':query.digest,'x-tastegeo-edit-generation':query.generation,'x-tastegeo-edit-mode':'lookup'},body:query.xml},undefined,connection));
    if(params.get('restore')==='true') {
      if(!roleAtLeast(user.role,'editor')) return reply({message:forbiddenMessage(user.role,'editor')},403);
      const request=restoreEditRequest(query,status.state);
      return reply({key,layer:query.layer,generation:query.generation,...request});
    }
    return reply({key,...status,restorable:status.state==='unconfirmed' && typeof query.request==='string' && roleAtLeast(user.role,'editor')},status.state==='unavailable'?503:200);
  } catch(error) { if(error instanceof EditIntentError) return reply({message:t(error.message)},error.status); const failure=apiErrorResponse(error); if(params.get('prepare')==='true' && failure.status===503) return reply({code:'EDIT_RECOVERY_UNAVAILABLE',message:t('저장 준비가 차단되었습니다. 초안은 보존했습니다. 운영자 복구 점검에서 유지보수 상태와 DB 연결을 확인한 뒤 다시 시도하세요.')},503); return failure; }
}
