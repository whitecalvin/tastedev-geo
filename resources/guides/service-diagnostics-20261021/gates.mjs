import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync, readdirSync } from 'node:fs';
import { resolve, join } from 'node:path';
const root=resolve(import.meta.dirname,'../../..'), app=join(root,'apps/admin'), out=import.meta.dirname;
function gate(name,args,cwd=app,env={}) {
 const start=new Date().toISOString();const p=spawnSync(process.execPath,args,{cwd,env:{...process.env,...env},encoding:'utf8',maxBuffer:32*1024*1024});
 writeFileSync(join(out,name+'.log'),(p.stdout??'')+(p.stderr??''));writeFileSync(join(out,name+'.json'),JSON.stringify({name,args,start,end:new Date().toISOString(),exit:p.status,error:p.error?.code},null,2)+'\n');
 console.log(name,p.status);if(p.status!==0)process.exit(p.status??1);
}
const mode=process.argv[2];
if(mode==='final-checks') {
 gate('diagnostics-unit-final',['--import','tsx','--test','tests/runtime-diagnostics.test.ts']);
 gate('lint-final',['node_modules/eslint/bin/eslint.js','.',...['.runtime','.next','.next-verify','.next-e2e','test-results','playwright-report'].flatMap(x=>['--ignore-pattern',x])]);
}
if(mode==='checks' || mode==='resume') {
 const tests=readdirSync(join(app,'tests')).filter(x=>x.endsWith('.test.ts')&&!['runtime-diagnostics.test.ts','service-control.test.ts'].includes(x)).map(x=>'tests/'+x);
 if(mode==='checks') gate('remaining-unit',['--import','tsx','--test',...tests]);
 else {
  const failed=[...new Set([...readFileSync(join(out,'remaining-unit.log'),'utf8').matchAll(/test at (tests[^:]+\.test\.ts)/g)].map(x=>x[1].replaceAll('\\','/')))];
  gate('failed-unit-resume',['--import','tsx','--test',...failed]);
 }
 gate('server-unit',['--conditions=react-server','--import','tsx','--test',...readdirSync(join(app,'tests/server')).filter(x=>x.endsWith('.test.ts')).map(x=>'tests/server/'+x)]);
 gate('lint',['node_modules/eslint/bin/eslint.js','.',...['.runtime','.next','.next-verify','.next-e2e','test-results','playwright-report'].flatMap(x=>['--ignore-pattern',x])]);
}
if(mode==='build') {
 const config=readFileSync(join(app,'tsconfig.json'));try{gate('build',['node_modules/next/dist/bin/next','build'],app,{TASTEGEO_DIST_DIR:'.runtime/service-diagnostics-20261021'});}finally{writeFileSync(join(app,'tsconfig.json'),config);}
}
