import assert from 'node:assert/strict';
import {it} from 'node:test';
import {localAuthRedirect} from '../lib/auth/redirect';
it('keeps domain and localhost browsers on their own origin with a relative auth Location',()=>{
  const response=localAuthRedirect('/admin/catalog/layers?q=points#edit');
  assert.equal(response.status,303);
  assert.equal(response.headers.get('location'),'/admin/catalog/layers?q=points#edit');
  assert.equal(response.headers.get('cache-control'),'no-store');
  for(const origin of ['https://geo.tastedev.net','http://localhost:6740'])assert.equal(new URL(response.headers.get('location')!,origin).origin,origin);
  response.cookies.set('session','isolated',{httpOnly:true,sameSite:'strict'});
  assert.match(response.headers.get('set-cookie')!,/HttpOnly/);
});
it('refuses external and protocol-relative auth redirect destinations',()=>{
  for(const path of ['//evil.example','/\\evil.example','https://evil.example','javascript:alert(1)','admin'])assert.throws(()=>localAuthRedirect(path));
});
