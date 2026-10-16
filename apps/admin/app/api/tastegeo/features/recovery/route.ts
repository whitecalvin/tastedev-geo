import {createHash,randomUUID} from 'node:crypto';
import {getAdminSession} from '@/lib/auth/session';
import {draftOwner} from '@/lib/auth/draft-owner';
import {activeConnection} from '@/lib/servers/active';
import {requireApiUser,audited,apiErrorResponse} from '@/lib/tastegeo/auth';
import {tasteGeoRequest} from '@/lib/tastegeo/client';
import {fetchFeatureSchema,LAYER_NAME} from '@/lib/tastegeo/feature-edit-server';
import {transactionXml} from '@/lib/tastegeo/feature-edit';
import {recoveryBinding,matchesRecoveryBinding} from '@/lib/tastegeo/recovery-binding';
export const dynamic='force-dynamic';
async function handle(request: Request) {
  const denied=await requireApiUser(request); if(denied) return denied;
  const user=await getAdminSession(),connection=await activeConnection();
  if(!user || user.role!=='admin') return Response.json({message:'관리자 권한이 필요합니다.'},{status:403});
  if(!connection || connection.kind!=='tastegeo') return Response.json({message:'TASTEGEO 연결이 필요합니다.'},{status:400});
  try {
    const body=request.method==='GET'?Object.fromEntries(new URL(request.url).searchParams):await request.json();
    if(!body || !LAYER_NAME.test(body.layer??'') || (request.method!=='GET' && !['begin','rotate','verify','resume'].includes(body.action))) return Response.json({message:'복구 작업을 확인하세요.'},{status:400});
    const secret=process.env.TASTEGEO_ADMIN_SESSION_SECRET;
    if(!secret) return Response.json({message:'복구 점검 설정이 필요합니다.'},{status:503});
    const binding=(revision:string)=>recoveryBinding(secret,draftOwner(user.userId,process.env.TASTEGEO_OIDC_ISSUER),JSON.stringify(connection),body.layer,revision);
    if(request.method!=='GET' && (typeof body.revision!=='string'||!matchesRecoveryBinding(body.binding,binding(body.revision)))) return Response.json({message:'조회 당시 계정이나 연결이 바뀌었습니다. 복구 상태를 다시 조회하세요.'},{status:409});
    const found=await fetchFeatureSchema(body.layer,connection); if(!('schema' in found)) return Response.json(found,{status:found.status});
    const scope=createHash('sha256').update(draftOwner(user.userId,process.env.TASTEGEO_OIDC_ISSUER)).digest('hex');
    const response=await tasteGeoRequest('/rest/feature-edit-operations/'+randomUUID(),{method:'POST',headers:{'content-type':'application/xml','x-tastegeo-edit-owner':scope,'x-tastegeo-edit-digest':'0'.repeat(64),'x-tastegeo-edit-mode':'recovery','x-tastegeo-recovery-action':request.method==='GET'?'status':body.action,'x-tastegeo-recovery-revision':typeof body.revision==='string'?body.revision:'','x-tastegeo-recovery-generation':typeof body.generation==='string'?body.generation:''},body:transactionXml(found.schema,[{kind:'delete',id:found.schema.typeName+'.0',original:{id:found.schema.typeName+'.0',properties:{},geometry:null}}])},undefined,connection);
    const result=await response.json();
    return Response.json({...result,binding:binding(result.revision)},{headers:{'cache-control':'no-store'}});
  } catch(error) {return apiErrorResponse(error);}
}
export const GET=handle;
export const POST=audited(handle);
