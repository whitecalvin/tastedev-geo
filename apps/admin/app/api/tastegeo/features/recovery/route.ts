import { executionConnection } from '@/lib/servers/connections';
import {createHash,randomUUID} from 'node:crypto';
import {getAdminSession} from '@/lib/auth/session';
import {draftOwner} from '@/lib/auth/draft-owner';
import {activeConnection} from '@/lib/servers/active';
import {requireApiUser,audited,apiErrorResponse} from '@/lib/tastegeo/auth';
import {tasteGeoRequest} from '@/lib/tastegeo/client';
import {fetchFeatureSchema,LAYER_NAME} from '@/lib/tastegeo/feature-edit-server';
import {transactionXml} from '@/lib/tastegeo/feature-edit';
import {nativeEditKey} from '@/lib/tastegeo/feature-save-intent';
import {parseRecoverySet} from '@/lib/tastegeo/recovery-set';
import {recoveryBinding,matchesRecoveryBinding} from '@/lib/tastegeo/recovery-binding';
import { translatorFor } from '@/lib/i18n/server';
export const dynamic='force-dynamic';
async function handle(request: Request) {
  const t = translatorFor(request);
  const denied=await requireApiUser(request); if(denied) return denied;
  const user=await getAdminSession(),connection=await activeConnection();
  if(!user || user.role!=='admin') return Response.json({message:t('관리자 권한이 필요합니다.')},{status:403});
  if(!connection || connection.kind!=='tastegeo') return Response.json({message:t('TASTEGEO 연결이 필요합니다.')},{status:400});
  try {
    const body=request.method==='GET'?Object.fromEntries(new URL(request.url).searchParams):await request.json();
    if(!body || !LAYER_NAME.test(body.layer??'') || (request.method!=='GET' && !['begin','capture','confirm_restore','rotate','verify','resume'].includes(body.action))) return Response.json({message:t('복구 작업을 확인하세요.')},{status:400});
    if(['verify','resume'].includes(body.action) && !/^[0-9a-f]{64}$/.test(body.expectedManifest??'')) return Response.json({message:t('외부에 보관한 점검 명세 SHA-256을 입력하세요.')},{status:400});
    if(body.action==='confirm_restore') {
      try {parseRecoverySet(body.recoverySet);} catch {return Response.json({message:t('복구 세트 파일의 형식과 크기를 확인하세요.')},{status:400});}
      if(body.restoreCompleted!==true||!/^[0-9a-f]{64}$/.test(body.observedBackupDigest??''))return Response.json({message:t('실제 백업 파일 SHA-256과 외부 복원 완료를 확인하세요.')},{status:400});
    }
    const secret=process.env.TASTEGEO_ADMIN_SESSION_SECRET;
    if(!secret) return Response.json({message:t('복구 점검 설정이 필요합니다.')},{status:503});
    const found=await fetchFeatureSchema(body.layer,connection); if(!('schema' in found)) return Response.json(found,{status:found.status});
    const scope=createHash('sha256').update(draftOwner(user.userId,process.env.TASTEGEO_OIDC_ISSUER)).digest('hex');
    const key=randomUUID();
    const xml=transactionXml(found.schema,[{kind:'delete',id:found.schema.typeName+'.0',original:{id:found.schema.typeName+'.0',properties:{},geometry:null}}]);
    const probe=await tasteGeoRequest('/rest/feature-edit-operations/'+key,{method:'POST',headers:{'content-type':'application/xml','x-tastegeo-edit-owner':scope,'x-tastegeo-edit-digest':'0'.repeat(64),'x-tastegeo-edit-mode':'generation'},body:xml},undefined,connection);
    const metadata=await probe.json();
    const binding=(revision:string)=>recoveryBinding(secret,draftOwner(user.userId,process.env.TASTEGEO_OIDC_ISSUER),JSON.stringify(executionConnection(connection)),`${body.layer}:${metadata.targetNamespace??"v1"}`,revision);
    if(request.method!=='GET' && (typeof body.revision!=='string'||!matchesRecoveryBinding(body.binding,binding(body.revision)))) return Response.json({message:t('조회 당시 계정이나 연결이 바뀌었습니다. 복구 상태를 다시 조회하세요.')},{status:409});
    const response=await tasteGeoRequest('/rest/feature-edit-operations/'+nativeEditKey(key,metadata.targetNamespace),{method:'POST',headers:{'content-type':'application/xml','x-tastegeo-edit-owner':scope,'x-tastegeo-edit-digest':'0'.repeat(64),'x-tastegeo-edit-mode':'recovery','x-tastegeo-recovery-action':request.method==='GET'?'status':body.action,'x-tastegeo-recovery-revision':typeof body.revision==='string'?body.revision:'','x-tastegeo-recovery-manifest':typeof body.expectedManifest==='string'?body.expectedManifest:'','x-tastegeo-recovery-generation':typeof body.generation==='string'?body.generation:'','x-tastegeo-recovery-set':typeof body.recoverySet==='string'?Buffer.from(body.recoverySet).toString('base64url'):'','x-tastegeo-recovery-backup':typeof body.observedBackupDigest==='string'?body.observedBackupDigest:'','x-tastegeo-recovery-restored':body.restoreCompleted===true?'yes':''},body:transactionXml(found.schema,[{kind:'delete',id:found.schema.typeName+'.0',original:{id:found.schema.typeName+'.0',properties:{},geometry:null}}])},undefined,connection);
    const result=await response.json();
    return Response.json({...result,binding:binding(result.revision)},{status:response.status,headers:{'cache-control':'no-store'}});
  } catch(error) {const failure=apiErrorResponse(error);if(failure.status>=500)return Response.json({status:failure.status,code:'RECOVERY_CHECK_UNAVAILABLE',message:t('복구 요청 결과를 확인하지 못했습니다. 응답이 유실되었을 수 있으므로 상태를 다시 조회하세요. 대상 등록·DB 권한·검사 한도·잠금 상태를 확인한 뒤 상태를 다시 조회하세요.')},{status:failure.status,headers:{'cache-control':'no-store'}});return failure;}
}
export const GET=handle;
export const POST=audited(handle);
