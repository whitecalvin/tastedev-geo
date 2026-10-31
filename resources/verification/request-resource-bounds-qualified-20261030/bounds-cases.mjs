// Inserted into the isolated real-Native/Admin common-contract runner.
const { request: wireRequest } = await import('node:http');
const MAX = 16 * 1024 * 1024;
result.observations.resourceBounds = [];
const wire = (path, { role = 'admin', data, declared, unfinished = false, type = 'application/json', chunkSize = 65536 } = {}) => new Promise((resolve, reject) => {
  const headers = { origin, 'content-type': type, ...(role ? { cookie: cookies[role] } : {}), 'x-tastegeo-connection': connection.id, 'x-tastegeo-connection-version': connection.targetVersion };
  headers['x-tastegeo-server-id'] = connection.id;
  if (role) headers['x-tastegeo-draft-owner'] = draftOwner(role === 'admin' ? 'local:' + username : 'user:' + users.find(u => u.role === role).id);
  if (declared !== undefined) headers['content-length'] = String(declared);
  const req = wireRequest(origin + path, { method: 'POST', headers }, res => {
    res.resume(); resolve({ status: res.statusCode, sessionIssued: Boolean(res.headers['set-cookie']) });
    if (unfinished) req.destroy();
  });
  req.on('error', e => reject(Error('Owned wire request: ' + e.code)));
  req.setTimeout(35_000, () => { req.destroy(); reject(Error('Owned wire timeout')); });
  if (unfinished) req.flushHeaders();
  else if (data) {
    // Many chunks exercise the ingress stream without retaining duplicate sender buffers.
    for (let i = 0; i < data.length; i += chunkSize) req.write(data.subarray(i, i + chunkSize));
    req.end();
  } else req.end();
});
async function blocked(label, path, options, status) {
  const count = upstreamAttempts, before = primary();
  assert.equal((await wire(path, options)).status, status, label);
  await new Promise(r => setTimeout(r, 30));
  assert.equal(upstreamAttempts, count, label + ' reached upstream');
  assert.equal(primary(), before, label + ' mutated data');
  result.cases.push(label);
  result.observations.resourceBounds.push({ label, status, upstreamAttempts: upstreamAttempts - count, dataUnchanged: primary() === before });
}
await blocked('bounds-unauth-before-body-401', '/api/tastegeo/state', { role: null, declared: MAX + 1, unfinished: true }, 401);
await blocked('bounds-viewer-before-body-403', '/api/tastegeo/state', { role: 'viewer', declared: MAX + 1, unfinished: true }, 403);
await blocked('bounds-declared-overflow-413', '/api/tastegeo/state', { declared: MAX + 1, unfinished: true }, 413);
await blocked('bounds-chunked-overflow-413', '/api/tastegeo/state', { data: Buffer.alloc(MAX + 1, 32) }, 413);
await blocked('bounds-UTF8-overflow-before-parse-413', '/api/tastegeo/state', { data: Buffer.from('한'.repeat(Math.floor(MAX / 3) + 1)) }, 413);
const selected = Buffer.from(JSON.stringify({ id: connection.id }));
const exact = Buffer.concat([selected, Buffer.alloc(MAX - selected.length, 32)]);
assert.equal((await wire('/api/servers/select', { data: exact })).status, 200);
result.cases.push('bounds-exact16MiB-local-selection-preserves-NextRequest');
assert.equal((await wire('/api/servers/select', { data: selected, chunkSize: 1 })).status, 200);
result.cases.push('bounds-wire-fragmented-selection-accepted');
await blocked('bounds-local-selection-one-byte-over-413', '/api/servers/select', { data: Buffer.concat([exact, Buffer.from(' ')]) }, 413);
const current = JSON.stringify(await (await native('/admin/state')).json());
const nativeBoundary = Buffer.from(current + ' '.repeat(1024 * 1024 - Buffer.byteLength(current)));
const stateBefore = primary();
assert.equal((await wire('/api/tastegeo/state?dryRun=true', { data: nativeBoundary })).status, 200);
assert.equal(primary(), stateBefore); result.cases.push('bounds-Native1MiB-dryrun-accepted-no-mutation');
const form = new URLSearchParams({ username, password, returnTo: '/admin/servers', padding: '' }).toString();
const loginBody = Buffer.from(form + 'x'.repeat(8192 - Buffer.byteLength(form)));
const exactLogin = await wire('/api/auth/login', { role: null, data: loginBody, type: 'application/x-www-form-urlencoded' }); assert.equal(exactLogin.status,303); assert.equal(exactLogin.sessionIssued,true);
result.cases.push('bounds-login-exact8192-urlencoded-accepted');
await blocked('bounds-login-chunked8193-413', '/api/auth/login', { role: null, data: Buffer.concat([loginBody, Buffer.from('x')]), type: 'application/x-www-form-urlencoded' }, 413);
const boundary = 'owned-boundary';
const multipart = padding => Buffer.from([['username', username], ['password', password], ['padding', padding]].map(([name, value]) => `--${boundary}\r\nContent-Disposition: form-data; name="${name}"\r\n\r\n${value}\r\n`).join('') + `--${boundary}--\r\n`);
const multipartExact = multipart('x'.repeat(8192 - multipart('').length));
assert.equal(multipartExact.length, 8192);
const exactMultipart = await wire('/api/auth/login', { role: null, data: multipartExact, type: 'multipart/form-data; boundary=' + boundary }); assert.equal(exactMultipart.status,303); assert.equal(exactMultipart.sessionIssued,true);
result.cases.push('bounds-login-exact8192-multipart-accepted');
await blocked('bounds-password-before-body-401', '/api/auth/password', { role: null, declared: 8193, unfinished: true }, 401);
await blocked('bounds-password-chunked8193-413', '/api/auth/password', { data: Buffer.alloc(8193, 32) }, 413);
await blocked('bounds-readonly-print-stream-413', '/api/tastegeo/print', { data: Buffer.alloc(16 * 1024 + 1, 32) }, 413);
await blocked('bounds-rest-sample4097-413', '/api/help/rest-test', { data: Buffer.alloc(4097, 32) }, 413);
await blocked('bounds-publication65537-413', '/api/help/publication', { data: Buffer.alloc(65537, 32) }, 413);
await blocked('bounds-publication8193-boundary-413', '/api/help/publication', { data: Buffer.alloc(8193, 32) }, 413);
// A declared small body with no data must release the reader at the production deadline.
await blocked('bounds-stalled-authorized-body-408', '/api/tastegeo/state', { declared: 8, unfinished: true }, 408);
const abortedBefore = primary(), abortedCount = upstreamAttempts;
await new Promise(resolve => {
  const req = wireRequest(origin + '/api/tastegeo/state', { method: 'POST', headers: { origin, cookie: cookies.admin, 'content-type': 'application/json', 'content-length': '100', 'x-tastegeo-connection': connection.id, 'x-tastegeo-connection-version': connection.targetVersion } });
  req.on('error', () => {}); req.write('{"password":"audit-private-fixture');
  setTimeout(() => { req.destroy(); resolve(); }, 50);
});
await new Promise(r => setTimeout(r, 100));
assert.equal(primary(), abortedBefore); assert.equal(upstreamAttempts, abortedCount);
const auditText = readFileSync(join(state, 'audit.jsonl'), 'utf8');
assert.ok(!auditText.includes('audit-private-fixture'));
assert.ok(auditText.includes('[body omitted: audit byte limit]'));
result.cases.push('bounds-abort-no-upstream-no-partial-audit-secret');
for (const mode of ['HIDE','CHALLENGE','MIXED']) {
  assert.equal((await request('admin','/api/tastegeo/security/catalog-mode','PUT',{mode})).status,200);
  assert.equal((await (await request('admin','/api/tastegeo/security/catalog-mode')).json()).mode,mode);
}
result.cases.push('bounds-audited-mode-save-three-modes-preserved');
