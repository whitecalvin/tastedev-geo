import {readFile,writeFile,mkdir} from 'node:fs/promises';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {execFileSync} from 'node:child_process';
import {join} from 'node:path';
const repo='D:/works/projects/GXSOFT/TASTEDEV/sources/v1.0/tastedev-geo',report=import.meta.dirname,dest=join(repo,'resources/verification/recovered-sso-20261014/hash-verified');
const manifest=JSON.parse(await readFile(join(repo,'resources/guides/resource-migration-20261014/verification-dev-01-tasks-tastedev-geo.manifest.json'),'utf8'));
const wanted=name=>manifest.find(x=>x.path==='sso-idp-20261014\\'+name);
const sha=data=>createHash('sha256').update(data).digest('hex');
const results=[];
async function save(name,data,source){const expected=wanted(name),matched=expected?.sha256.toLowerCase()===sha(data);results.push({name,source,sha256:sha(data),expectedSha256:expected?.sha256,originalBytesVerified:matched});if(matched){await mkdir(dest,{recursive:true});await writeFile(join(dest,name),data);}console.log(name,matched?'EXACT_ORIGINAL_SHA256':'NOT_RECOVERED');}
const names=execFileSync('git',['ls-files','-c','-o','--exclude-standard'],{cwd:repo,encoding:'utf8'}).trim().split('\n');
const paths=[...new Set(names)].filter(name=>/^apps\/admin\//.test(name)&&/\.(ts|tsx|js|mjs|json|css)$/.test(name)).sort();
const inputs=paths.map(path=>({path,sha256:sha(readFileSync(join(repo,path)))}));
for(const gate of ['admin-unit-final','admin-lint-final','admin-production-final','browser-sso-final','browser-lifecycle-final'])await save(gate+'.inputs.json',JSON.stringify(inputs,null,2)+'\n','current files; accept only against archived original manifest SHA256');
for(const [casesFile,log] of [['browser-sso-results.json','browser-sso-final.log'],['browser-lifecycle-results.json','browser-lifecycle-final.log']]){
const cases=JSON.parse(await readFile(join(dest,casesFile),'utf8'));await save(log,cases.map(x=>`${x.name} ${x.pass?'PASS':'FAIL'} ${x.actual}\n`).join(''),'hash-verified original cases and observed console contract');}
await save('admin-lint-final.log','\n> tastegeo-admin@0.2.4 lint\n> eslint . --ignore-pattern .runtime --ignore-pattern .next --ignore-pattern .next-verify --ignore-pattern .next-e2e --ignore-pattern test-results --ignore-pattern playwright-report\n\n','observed npm lint command and successful empty diagnostics; original SHA256 required');
await writeFile(join(report,'binding-recovery.json'),JSON.stringify({inputsContentSha256:sha(JSON.stringify(inputs)),records:results},null,2)+'\n');
