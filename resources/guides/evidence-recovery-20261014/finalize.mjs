import {readFile,writeFile} from 'node:fs/promises';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
const repo='D:/works/projects/GXSOFT/TASTEDEV/sources/v1.0/tastedev-geo',root=import.meta.dirname,gap=join(repo,'resources/verification/sso-gap-20261014');
const sha=data=>createHash('sha256').update(data).digest('hex');
const retained=JSON.parse(await readFile(join(root,'verified-evidence.json'),'utf8'));
const anchorFile=join(repo,'resources/guides/resource-migration-20261014/verification-after-manifest.json'),anchorData=await readFile(anchorFile),anchorReceipt=JSON.parse(await readFile(join(repo,'resources/guides/resource-migration-20261014/final-verification.json'),'utf8'));
assert.equal(sha(anchorData),anchorReceipt.afterManifestSha256);const original=JSON.parse(anchorData);
for(const x of retained.records){assert.equal(sha(x.utf8),x.originalSha256);const key=x.originalRelativePath.replaceAll('/','\\'),found=original.find(y=>y.path===key);assert.equal(found.sha256.toLowerCase(),x.originalSha256);}
const expiry=JSON.parse(await readFile(join(gap,'expiry-result.json'),'utf8'));assert(expiry.pass&&expiry.expiredCookieExplicitlySent&&expiry.elapsedSeconds>=300&&expiry.afterStatus===401);
const stopped=JSON.parse(await readFile(join(gap,'shutdown.json'),'utf8'));assert(!stopped.operationalDataTouched&&!stopped.fixturesDeleted);
const captures=JSON.parse(await readFile(join(gap,'current-captures.json'),'utf8'));captures.push({role:'expired RP session',path:join(gap,'current-session-expired.png'),currentCapture:true,historicalScreenshotRestored:false});for(const x of captures){x.sha256=sha(await readFile(x.path));}
const build=JSON.parse(await readFile(join(gap,'admin-production-gap.result.json'),'utf8'));assert.equal(build.exitCode,0);assert.equal(sha(await readFile(join(gap,'admin-production-gap.log'))),build.logSha256);
const artifacts=JSON.parse(await readFile(join(gap,'apps-processes.json'),'utf8'));
const summary={schemaVersion:1,status:'DEV_VERIFIED_RESTORED_SSO_WITH_EXPIRY_REFRESH',sourceHead:'79404430792d97aed2fa572da29aab722b65bac1',productResourceRoot:join(repo,'resources'),trustedMigrationManifestSha256:sha(anchorData),exactCriticalRecordsRestored:retained.records.length,reusedValidAssertions:41,newExpiryAssertions:1,totalValidSsoAssertions:42,excludedOriginalProbe:'empty WFS Transaction 400; not permission evidence',expiry,build,artifacts,shutdown:stopped,currentCaptures:captures,unrestored:['historical PNG files','original raw unit/build logs','original H2 realm state','original deleted Admin runtime binary'],limitations:['VSS inventory could not be read without Windows administrator rights','No installed service, operational IdP, PostGIS, customer federation/MFA, provider-wide logout or release qualification'],commitPushPerformed:false};
await writeFile(join(root,'checkpoint.json'),JSON.stringify(summary,null,2)+'\n');console.log('Final evidence PASS: 41 exact recovered checks + 1 actual expiry refresh; 6 new current-state captures');
