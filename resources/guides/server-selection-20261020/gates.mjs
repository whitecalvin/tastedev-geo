import {spawn} from 'node:child_process';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
const repo=resolve(import.meta.dirname,'../../..'),app=join(repo,'apps/admin'),root=import.meta.dirname;
const sha=x=>createHash('sha256').update(x).digest('hex');
export async function gate(name,args,extra={}){const start=new Date().toISOString();const child=spawn(process.execPath,args,{cwd:app,env:{...process.env,NEXT_TELEMETRY_DISABLED:'1',...extra},windowsHide:true,stdio:['ignore','pipe','pipe']});let log='';for(const stream of [child.stdout,child.stderr])stream.on('data',v=>{log+=v.toString();});const exit=await new Promise(r=>child.on('close',r));writeFileSync(join(root,name+'.log'),log);writeFileSync(join(root,name+'.json'),JSON.stringify({name,args,start,end:new Date().toISOString(),exit,sha256:sha(log)},null,2));console.log(JSON.stringify({name,exit,tail:log.slice(-1400)}));return exit;}
if(process.argv[2]==='all'){
 const before=readFileSync(join(app,'tsconfig.json'));
 const results=await Promise.all([gate('tests',['--import','tsx','--test','tests/*.test.ts']),gate('server-tests',['--conditions=react-server','--import','tsx','--test','tests/server/*.test.ts']),gate('lint',['node_modules/eslint/bin/eslint.js','.','--ignore-pattern','.runtime','--ignore-pattern','.next','--ignore-pattern','.next-verify','--ignore-pattern','.next-e2e','--ignore-pattern','test-results','--ignore-pattern','playwright-report']),gate('build',['node_modules/next/dist/bin/next','build'],{TASTEGEO_DIST_DIR:'.runtime/server-selection-20261020'})]);
 const after=readFileSync(join(app,'tsconfig.json'));const b=JSON.parse(before),a=JSON.parse(after);if(JSON.stringify(b.compilerOptions)!==JSON.stringify(a.compilerOptions))throw Error('Unexpected compilerOptions changes');writeFileSync(join(app,'tsconfig.json'),before);process.exitCode=results.some(v=>v!==0)?1:0;
}
