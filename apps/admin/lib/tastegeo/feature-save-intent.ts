import {link, mkdir, open, readFile, unlink, opendir, stat} from 'node:fs/promises';
import {dirname, isAbsolute, join} from 'node:path';
import {createHash, randomUUID} from 'node:crypto';
import type {Change} from './feature-edit';
import { k } from '@/lib/i18n/format';

export class EditIntentError extends Error {
  constructor(public status: number, message: string) { super(message); }
}
export type EditBinding = {owner: string; target: string; digest: string; generation: string; nativeTarget?: string};
export function nativeEditKey(key: string, target?: string): string {
  if (!validGeneration(key) || target !== undefined && !/^[0-9a-f]{64}$/.test(target)) throw new EditIntentError(409,k('저장 복구 기록을 확인하지 못했습니다.'));
  return target ? `v2.${target}.${key}` : key;
}
export function editIntentDirectory(env: Record<string,string|undefined> = process.env): string {
  const value = env.TASTEGEO_ADMIN_EDIT_OPERATIONS_DIR || (env.TASTEGEO_ADMIN_CREDENTIALS_FILE ? join(dirname(env.TASTEGEO_ADMIN_CREDENTIALS_FILE), 'edit-operations') : '');
  if (!value || !isAbsolute(value)) throw new EditIntentError(503,k('저장 복구 기록의 절대 경로를 설정하세요.'));
  return value;
}
/** Atomic no-overwrite admission; never redirect an existing key to a different account/target/body. */
export async function bindEditIntent(directory: string, key: string, binding: EditBinding): Promise<EditBinding> {
  nativeEditKey(key, binding.nativeTarget);
  if (!/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(key)) throw new EditIntentError(400,k('저장 작업 키를 확인하세요.'));
  if (!validGeneration(binding.generation)) throw new EditIntentError(409,k('이전 저장 요청의 복구 세대를 확인할 수 없습니다. 재전송하지 않았습니다.'));
  await mkdir(directory,{recursive:true,mode:0o700});
  const final = join(directory,key+'.json'), temporary=final+'.'+randomUUID()+'.tmp';
  const file=await open(temporary,'wx',0o600);
  try { await file.writeFile(JSON.stringify(binding)); await file.sync(); }
  finally { await file.close(); }
  try { await link(temporary,final); }
  catch(error) { if((error as NodeJS.ErrnoException).code!=='EEXIST') throw new EditIntentError(503,k('저장 복구 기록을 보관하지 못했습니다.')); }
  finally { await unlink(temporary).catch(()=>undefined); }
  let original: EditBinding;
  try { original=JSON.parse(await readFile(final,'utf8')); }
  catch { throw new EditIntentError(503,k('저장 복구 기록을 확인하지 못했습니다.')); }
  if(original.owner!==binding.owner) throw new EditIntentError(404,k('저장 기록이 없습니다.'));
  if(original.target!==binding.target || original.digest!==binding.digest || original.generation!==binding.generation) throw new EditIntentError(409,k('기존 저장 요청의 연결이나 내용이 바뀌었습니다. 원래 기록으로 결과를 확인하세요.'));
  if(original.nativeTarget !== undefined && original.nativeTarget !== binding.nativeTarget) throw new EditIntentError(409,k('기존 저장 요청의 연결이나 내용이 바뀌었습니다. 원래 기록으로 결과를 확인하세요.'));
  nativeEditKey(key, original.nativeTarget);
  return original;
}

export const validGeneration = (value: unknown): value is string => typeof value === 'string' && /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(value);
export type EditQuery = EditBinding & {layer: string; xml: string; createdAt: string; request?: string};
const validKey = (key: string) => validGeneration(key);
/** Persist the exact lookup XML; result inspection never reconstructs or executes a write. */
export async function storeEditQuery(directory: string, key: string, query: EditQuery): Promise<void> {
  const serialized = JSON.stringify(query);
  if (Buffer.byteLength(serialized, 'utf8') > 2_097_152) throw new EditIntentError(400,k('요청이 올바르지 않습니다.'));
  if (query.request !== undefined) restoreEditRequest(query, 'unconfirmed');
  await bindEditIntent(directory, key, query);
  const path = join(directory, key+'.query.json'), temporary = path+'.'+randomUUID()+'.tmp';
  const file = await open(temporary, 'wx', 0o600);
  try { await file.writeFile(serialized); await file.sync(); } finally { await file.close(); }
  try { await link(temporary, path); } catch(error) { if((error as NodeJS.ErrnoException).code !== 'EEXIST') throw error; }
  finally { await unlink(temporary).catch(()=>undefined); }
  const original = await readEditQuery(directory,key,query.owner,query.target);
  if(original.digest!==query.digest || original.generation!==query.generation || original.xml!==query.xml || original.layer!==query.layer) throw new EditIntentError(409,k('저장 조회 기록이 바뀌었습니다.'));
  if(original.request !== undefined && original.request !== query.request) throw new EditIntentError(409,k('저장 조회 기록이 바뀌었습니다.'));
}
/** Restore data only; execution remains behind the normal save/lock/conflict path. */
export function restoreEditRequest(query: EditQuery, state: string): {changes: Change[]; overwrite: boolean} {
  if (state !== 'unconfirmed' || typeof query.request !== 'string') throw new EditIntentError(409,k('저장 복구 기록을 확인하지 못했습니다.'));
  let request: {layer?: unknown; changes?: unknown; overwrite?: unknown};
  try { request = JSON.parse(query.request); }
  catch { throw new EditIntentError(503,k('저장 조회 기록을 확인하지 못했습니다.')); }
  if (!request || request.layer !== query.layer || !Array.isArray(request.changes) || !request.changes.length || request.changes.length > 500 || typeof request.overwrite !== 'boolean'
    || createHash('sha256').update(JSON.stringify([request.layer, request.changes, request.overwrite])).digest('hex') !== query.digest) {
    throw new EditIntentError(503,k('저장 조회 기록을 확인하지 못했습니다.'));
  }
  return {changes: request.changes as Change[], overwrite: request.overwrite};
}
export async function readEditQuery(directory: string,key: string,owner: string,target: string): Promise<EditQuery> {
  if(!validKey(key)) throw new EditIntentError(404,k('저장 기록이 없습니다.'));
  let binding: EditBinding, query: EditQuery;
  try {
    const path=join(directory,key+'.query.json');
    if((await stat(path)).size>2_097_152) throw new Error('oversize');
    binding=JSON.parse(await readFile(join(directory,key+'.json'),'utf8'));
    query=JSON.parse(await readFile(path,'utf8'));
  } catch { throw new EditIntentError(404,k('저장 기록이 없습니다.')); }
  if(binding.owner!==owner || query.owner!==owner || binding.target!==target || query.target!==target) throw new EditIntentError(404,k('저장 기록이 없습니다.'));
  if(!validGeneration(binding.generation) || binding.generation!==query.generation || binding.digest!==query.digest || typeof query.xml!=='string' || typeof query.layer!=='string' || typeof query.createdAt!=='string') throw new EditIntentError(503,k('저장 조회 기록을 확인하지 못했습니다.'));
  return query;
}
export async function listEditQueries(directory: string,owner: string,target: string,after='') {
  const keys: string[]=[];
  try {
    const dir=await opendir(directory); let scanned=0;
    for await(const entry of dir) {
      if(++scanned>8192) throw new EditIntentError(503,k('저장 기록 조회 한도를 넘었습니다. 운영자 확인이 필요합니다.'));
      if(entry.isFile() && entry.name.endsWith('.query.json')) keys.push(entry.name.slice(0,-11));
    }
  } catch(error) { if((error as NodeJS.ErrnoException).code==='ENOENT') return {operations:[],next:null}; throw error; }
  const operations=[]; let next: string|null=null;
  for(const key of keys.sort()) {
    if(key<=after) continue;
    let query: EditQuery;
    try { query=await readEditQuery(directory,key,owner,target); } catch(error) { if(error instanceof EditIntentError && error.status===404) continue; throw error; }
    if(operations.length===50) { next=operations[49].key; break; }
    operations.push({key,layer:query.layer,generation:query.generation,createdAt:query.createdAt});
  }
  return {operations,next};
}
