import {createHmac,timingSafeEqual} from 'node:crypto';
/** A status token cannot authorize a later action on a changed account/connection/layer. */
export function recoveryBinding(secret:string,owner:string,target:string,layer:string,revision:string):string {
  return createHmac('sha256',secret).update(JSON.stringify([owner,target,layer,revision])).digest('hex');
}
export function matchesRecoveryBinding(token:unknown,expected:string):boolean {
  return typeof token==='string'&&/^[0-9a-f]{64}$/.test(token)&&timingSafeEqual(Buffer.from(token,'hex'),Buffer.from(expected,'hex'));
}
