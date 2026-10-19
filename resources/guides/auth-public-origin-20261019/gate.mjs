import {spawnSync} from 'node:child_process';
import {mkdirSync,openSync,closeSync,readFileSync,writeFileSync,existsSync,copyFileSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {createHash} from 'node:crypto';
const repo=resolve(import.meta.dirname,'../../..'),root=join(repo,'resources/verification/auth-public-origin-20261019');
mkdirSync(join(root,'tmp'),{recursive:true});
const [name,kind,...args]=process.argv.slice(2),app=join(repo,'apps/admin');
const file=kind==='exec'?args.shift():kind==='cargo'?join(process.env.USERPROFILE,'.cargo/bin/cargo.exe'):process.execPath;
const path=join(root,name+'.log');if(existsSync(path))throw Error('preserve existing log: '+name);
const snapshots=[];for(const arg of args){if(arg.endsWith('.mjs')&&existsSync(resolve(kind==='node'?app:repo,arg))){const source=resolve(kind==='node'?app:repo,arg),target=join(root,name+'-input-'+arg.split(/[\\/]/).at(-1));copyFileSync(source,target);snapshots.push({source,target,sha256:createHash('sha256').update(readFileSync(source)).digest('hex')});}}
const fd=openSync(path,'wx'),started=new Date().toISOString();
const r=spawnSync(file,args,{cwd:kind==='node'?app:repo,env:{...process.env,TEMP:join(root,'tmp'),TMP:join(root,'tmp'),NEXT_TELEMETRY_DISABLED:'1',TASTEGEO_DIST_DIR:process.env.TASTEGEO_DIST_DIR??'.runtime/auth-public-origin-20261019'},stdio:['ignore',fd,fd],windowsHide:true});closeSync(fd);
const record={name,file,args,snapshots,started,ended:new Date().toISOString(),exit:r.status,sha256:createHash('sha256').update(readFileSync(path)).digest('hex')};
writeFileSync(join(root,name+'.json'),JSON.stringify(record,null,2)+'\n');console.log(JSON.stringify(record));process.exit(r.status??1);
