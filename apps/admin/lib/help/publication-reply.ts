import { PublicationError } from './publication';
import type { PublicationReply } from './publication-runner';
import { k } from '@/lib/i18n/format';

/** A missing receipt permits the runner's same-key retry. Failed lookups must
 * retain their HTTP status instead of becoming malformed-success responses. */
export function publicationOperationReply(status: number, text: string, lookup: boolean): PublicationReply {
  if (status < 200 || status >= 300) return { status, text: '' };
  let result;
  try { result = JSON.parse(text); } catch { throw new PublicationError(502, k('서버의 처리 결과를 확인하지 못했습니다. 같은 키로 다시 확인하세요.')); }
  if (!result || typeof result.resultFingerprint !== 'string' || !/^(?:"[0-9a-f]{64}"|[0-9a-f]{64})$/.test(result.resultFingerprint)) throw new PublicationError(502, k('서버의 처리 결과 지문을 확인하지 못했습니다. 같은 키로 다시 확인하세요.'));
  if (lookup && (!Number.isInteger(result.status) || result.status < 200 || result.status >= 300)) throw new PublicationError(502, k('원래 처리 결과의 상태를 확인하지 못했습니다.'));
  return { status: lookup ? result.status : status, text: '', resultFingerprint: result.resultFingerprint };
}
