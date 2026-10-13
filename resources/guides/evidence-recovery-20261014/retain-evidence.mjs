import {readFile,writeFile} from 'node:fs/promises';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
const repo='D:/works/projects/GXSOFT/TASTEDEV/sources/v1.0/tastedev-geo',root=import.meta.dirname,recovered=join(repo,'resources/verification/recovered-sso-20261014/hash-verified');
const manifest=JSON.parse(await readFile(join(repo,'resources/guides/resource-migration-20261014/verification-dev-01-tasks-tastedev-geo.manifest.json'),'utf8'));
const names=['admin-production-final.inputs.json','admin-unit-final.result.json','admin-production-final.result.json','admin-lint-final.result.json','browser-sso-final.result.json','browser-lifecycle-final.result.json','browser-sso-results.json','browser-sso-before-fix.json','native-sso-results.json','rotation-results.json','browser-lifecycle-results.json','browser-sso-final.log','browser-lifecycle-final.log','admin-lint-final.log'];
const records=[];
for(const name of names){const text=await readFile(join(recovered,name),'utf8'),sha256=createHash('sha256').update(text).digest('hex'),expected=manifest.find(x=>x.path==='sso-idp-20261014\\'+name);assert.equal(sha256,expected.sha256.toLowerCase());records.push({originalRelativePath:'sso-idp-20261014/'+name,originalSha256:sha256,originalBytesVerified:true,utf8:text});}
// One compact, tracked audit document retains exact critical bytes. Do not copy
// source trees, dependency caches, H2 databases or duplicate input manifests.
await writeFile(join(root,'verified-evidence.json'),JSON.stringify({schemaVersion:1,sourceBaseline:'ef556e408de6245c24ad18da85d763bd2b1fb4ba plus SSO fixes now committed as 7940443',currentBaseline:'79404430792d97aed2fa572da29aab722b65bac1',currentAdminInputsSha256:'c2de8b65847b3bd4cf756f0bfd90109bd6a5df786dbb07b373405075522ab591',records},null,2)+'\n');
console.log('Critical hash-verified evidence retained in one product guide document',records.length,'records');
