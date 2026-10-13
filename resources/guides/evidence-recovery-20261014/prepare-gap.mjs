import {cpSync,mkdirSync,readdirSync,symlinkSync,existsSync,readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
const repo='D:/works/projects/GXSOFT/TASTEDEV/sources/v1.0/tastedev-geo',root=join(repo,'resources/verification/sso-gap-20261014');
mkdirSync(root,{recursive:true});mkdirSync(join(root,'state'),{recursive:true});mkdirSync(join(root,'catalog'),{recursive:true});
const app=join(root,'admin');mkdirSync(app,{recursive:true});
for(const name of readdirSync(join(repo,'apps/admin'))){if(name.startsWith('.')||['node_modules','tsconfig.tsbuildinfo','test-results','playwright-report'].includes(name))continue;cpSync(join(repo,'apps/admin',name),join(app,name),{recursive:true,errorOnExist:true,force:false});}
if(!existsSync(join(app,'node_modules')))symlinkSync(join(repo,'apps/admin/node_modules'),join(app,'node_modules'),'junction');
const native=join(repo,'target/release/tastegeo-server.exe'),sha=createHash('sha256').update(readFileSync(native)).digest('hex');if(sha!=='e23525f234b5283f093296960e3318fbee234a10a4fac488726d9c5a532b0d0c')throw Error('Native artifact drift');
// Recovered literal realm preparation is inspected, not executed. Only its owned
// JSON realm/client fixture construction is reused; no old environment is read.
const original=readFileSync(join(repo,'resources/verification/recovered-sso-20261014/hash-verified/prepare.mjs'),'utf8');
const realmCode=original.slice(original.indexOf("const roles="),original.indexOf("const imports="));
const realm=new Function(realmCode+'return realm;')();
const imports=join(root,'idp/keycloak-26.8.1/data/import');mkdirSync(imports,{recursive:true});writeFileSync(join(imports,'tastegeo-isolated-realm.json'),JSON.stringify(realm,null,2)+'\n');
writeFileSync(join(root,'preparation.json'),JSON.stringify({baseline:'79404430792d97aed2fa572da29aab722b65bac1',nativePath:native,nativeSha256:sha,nativeCopied:false,sourceSnapshot:app,sourceCopyExcludes:['.env*','node_modules','.next*'],recoveredChecksReused:41,pending:['actual 300-second RP expiration','replacement current-state screenshots'],operationalDataUsed:false},null,2)+'\n');console.log('Minimal isolated source and realm prepared; native binary reused in place');
