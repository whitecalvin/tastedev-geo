import {link, mkdir, open, readFile, unlink} from 'node:fs/promises';
import {dirname, isAbsolute, join} from 'node:path';
import {randomUUID} from 'node:crypto';

export class EditIntentError extends Error {
  constructor(public status: number, message: string) { super(message); }
}
export type EditBinding = {owner: string; target: string; digest: string};
export function editIntentDirectory(env: Record<string,string|undefined> = process.env): string {
  const value = env.TASTEGEO_ADMIN_EDIT_OPERATIONS_DIR || (env.TASTEGEO_ADMIN_CREDENTIALS_FILE ? join(dirname(env.TASTEGEO_ADMIN_CREDENTIALS_FILE), 'edit-operations') : '');
  if (!value || !isAbsolute(value)) throw new EditIntentError(503,'저장 복구 기록의 절대 경로를 설정하세요.');
  return value;
}
/** Atomic no-overwrite admission; never redirect an existing key to a different account/target/body. */
export async function bindEditIntent(directory: string, key: string, binding: EditBinding): Promise<void> {
  if (!/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(key)) throw new EditIntentError(400,'저장 작업 키를 확인하세요.');
  await mkdir(directory,{recursive:true,mode:0o700});
  const final = join(directory,key+'.json'), temporary=final+'.'+randomUUID()+'.tmp';
  const file=await open(temporary,'wx',0o600);
  try { await file.writeFile(JSON.stringify(binding)); await file.sync(); }
  finally { await file.close(); }
  try { await link(temporary,final); }
  catch(error) { if((error as NodeJS.ErrnoException).code!=='EEXIST') throw new EditIntentError(503,'저장 복구 기록을 보관하지 못했습니다.'); }
  finally { await unlink(temporary).catch(()=>undefined); }
  let original: EditBinding;
  try { original=JSON.parse(await readFile(final,'utf8')); }
  catch { throw new EditIntentError(503,'저장 복구 기록을 확인하지 못했습니다.'); }
  if(original.owner!==binding.owner) throw new EditIntentError(404,'저장 기록이 없습니다.');
  if(original.target!==binding.target || original.digest!==binding.digest) throw new EditIntentError(409,'기존 저장 요청의 연결이나 내용이 바뀌었습니다. 원래 기록으로 결과를 확인하세요.');
}
