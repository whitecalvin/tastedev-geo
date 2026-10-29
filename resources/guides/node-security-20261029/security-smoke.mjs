import assert from 'node:assert/strict';
import dns from 'node:dns';
import tls from 'node:tls';
import { constants } from 'node:zlib';
assert.throws(() => dns.resolve('attacker.invalid\0.trusted.invalid', () => {}));
for (const host of ['127.1','0177.0.0.1','１２７.0.0.1']) {
  assert.ok(tls.checkServerIdentity(host, {subjectaltname:'DNS:127.0.0.1'}), host);
}
assert.equal(typeof constants.BROTLI_DECODER_ERROR_FORMAT_BLOCK_SWITCH, 'number');
console.log(JSON.stringify({node:process.version,dnsNulRejected:true,tlsNoncanonicalRejected:3,brotliFixedErrorConstant:true}));
