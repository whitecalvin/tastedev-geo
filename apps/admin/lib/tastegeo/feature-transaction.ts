import { k } from '@/lib/i18n/format';
import { changedIds, conflictingIds, EDIT_SRS, featureLockXml, parseEditFeatures, parseTransactionResponse, transactionResultProblem, transactionXml, type Change, type FeatureSchema } from './feature-edit';

type WfsRequest = (body: string | URLSearchParams) => Promise<Response>;
type Failure = { status: number; code: string; message: string; details: string[] };

/** 잠금은 요청마다 새로 얻는다. 같은 upstream 계정으로 접속하는 서로 다른 Admin 브라우저도 경합한다. */
export async function saveFeatureChanges(schema: FeatureSchema, layer: string, changes: Change[], requestWfs: WfsRequest, overwrite = false, lookup?: () => Promise<Response>) {
  const failure = (code: string, message: string, details: string[] = []): Failure => ({ status: 409, code, message, details });
  // ID/도형 직렬화 오류는 upstream 요청 전에 400으로 돌린다. 잠금을 잡은 뒤 500으로 바뀌지 않게 한다.
  try { transactionXml(schema, changes); }
  catch (error) { return { status: 400, code: 'INVALID_REQUEST', message: error instanceof Error ? error.message : k('요청이 올바르지 않습니다.'), details: [] } as Failure; }
  if (lookup) {
    const response = await lookup();
    if (response.status !== 202) {
      if (!response.ok) return {status: response.status === 409 ? 409 : 503,code:response.status === 409 ? 'EDIT_GENERATION_MISMATCH' : 'EDIT_RESULT_UNAVAILABLE',message:k('저장 복구 세대 또는 처리 결과를 확인하지 못했습니다. 재전송하지 않았습니다.'),details:[]} as Failure;
      const result = parseTransactionResponse(await response.text());
      if ('error' in result) return failure('TRANSACTION_RESULT_INVALID', result.error);
      const problem = transactionResultProblem(changes, result);
      return problem ? failure('TRANSACTION_RESULT_INVALID', problem) : result;
    }
  }
  const ids = [...new Set(changedIds(changes))];
  let lockId: string | undefined;
  try {
    if (ids.length) {
      let xml: string;
      try { xml = await (await requestWfs(featureLockXml(schema, ids))).text(); }
      catch { return failure('FEATURE_LOCK_FAILED', k('편집 잠금을 얻지 못했습니다. 다른 편집이 끝난 뒤 다시 시도하거나 서버의 WFS 잠금 설정을 확인하세요.')); }
      // 오류/잘린 응답을 잠금 성공으로 취급하지 않는다. 토큰은 브라우저에 보내지 않는다.
      const match = xml.match(/^\s*(?:<\?xml[^?]*\?>\s*)?<((?:\w+:)?LockFeatureResponse)\b[^>]*\blockId="([A-Za-z0-9_.:-]{1,512})"[^>]*>[\s\S]*<\/\1>\s*$/);
      if (!match) return failure('FEATURE_LOCK_FAILED', k('서버가 저장하지 않았습니다.'));
      lockId = match[2];
      const query = new URLSearchParams({ SERVICE: 'WFS', VERSION: '2.0.0', REQUEST: 'GetFeature', TYPENAMES: layer, COUNT: String(ids.length), SRSNAME: EDIT_SRS, RESOURCEID: ids.join(','), OUTPUTFORMAT: 'application/json' });
      const current = parseEditFeatures(await (await requestWfs(query)).json());
      // 명시적 덮어쓰기도 이미 삭제된 피처를 되살리거나 일괄 저장을 부분 성공시키지 않는다.
      const found = overwrite ? ids.filter((id) => !current.some((one) => one.id === id)) : conflictingIds(changes, current);
      if (found.length) return failure('FEATURE_CONFLICT', k('다른 사용자가 먼저 바꾼 피처가 있습니다'), found);
    }
    const result = parseTransactionResponse(await (await requestWfs(transactionXml(schema, changes, lockId))).text());
    if ('error' in result) return failure('TRANSACTION_FAILED', result.error);
    lockId = undefined; // 유효한 TransactionResponse이면 releaseAction=ALL이 처리됐다.
    const problem = transactionResultProblem(changes, result);
    return problem ? failure('TRANSACTION_INCOMPLETE', problem) : result;
  } finally {
    // 비교 실패/SQL 오류/취소도 해제한다. 정상 Transaction의 releaseAction=ALL 뒤에는 이미 해제됐을 수 있다.
    if (lockId) await requestWfs(transactionXml(schema, [], lockId)).catch(() => {
      // 네트워크 장애 시 upstream의 유한 expiry가 최종 정리 경계다. 토큰은 로그에 남기지 않는다.
      console.warn('Feature edit lock cleanup could not be confirmed; upstream expiry applies.');
    });
  }
}

/** Read-only status inspection also handles the shared client's thrown HTTP failures. */
export async function inspectFeatureOperation(lookup: () => Promise<Response>) {
  const blocked=()=>({state:'blocked' as const,message:k('복구 세대 또는 저장 기록이 달라 재전송을 차단했습니다.')});
  const unavailable=()=>({state:'unavailable' as const,message:k('저장 결과를 확인하지 못했습니다.')});
  try {
    const response=await lookup();
    if(response.status===202) return {state:'unconfirmed' as const,message:k('완료 결과가 없습니다. 이 조회는 쓰기를 실행하지 않습니다.')};
    if(response.status===409) return blocked();
    if(!response.ok) return unavailable();
    const result=parseTransactionResponse(await response.text());
    return 'error' in result?unavailable():{state:'completed' as const,result};
  } catch(error) {return (error as {body?:{status?:number}}|null)?.body?.status===409?blocked():unavailable();}
}
