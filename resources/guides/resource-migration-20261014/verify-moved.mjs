import {readFile,writeFile,lstat,readlink} from 'node:fs/promises';
import {createReadStream} from 'node:fs';
import {createHash} from 'node:crypto';
import {join} from 'node:path';
const root=import.meta.dirname,folder='D:/works/projects/GXSOFT/TASTEDEV/sources/v1.0/tastedev-geo/resources/verification/dev-01/tasks/tastedev-geo';
const original=JSON.parse(await readFile(join(root,'verification-dev-01-tasks-tastedev-geo.manifest.json'),'utf8'));
const differences=[],after=[];let index=0,done=0;
async function worker(){while(index<original.length){const item=original[index++],file=join(folder,item.path);try{const stat=await lstat(file);if(item.type==='file'){const hash=createHash('sha256');for await(const data of createReadStream(file))hash.update(data);const sha256=hash.digest('hex').toUpperCase();const current={...item,length:stat.size,sha256};after.push(current);if(sha256!==item.sha256||stat.size!==item.length)differences.push({path:item.path,before:item,after:current});}else if(item.type==='link'){const target=await readlink(file);after.push({...item,target:[target]});if(target.replace(/^\\\?\\/,'').replaceAll('/','\\').toLowerCase()!==item.target[0].replaceAll('/','\\').toLowerCase())differences.push({path:item.path,before:item,target});}else{after.push(item);if(!stat.isDirectory())differences.push({path:item.path,error:'not directory'});}}catch(error){differences.push({path:item.path,error:error.message});}if(++done%20000===0)console.log('Verified entries',done);}}
await Promise.all(Array.from({length:16},worker));
await writeFile(join(root,'verification-after-manifest.json'),JSON.stringify(after.sort((a,b)=>a.path.localeCompare(b.path)),null,2));
await writeFile(join(root,'verification-differences.json'),JSON.stringify(differences,null,2));
console.log('Moved contents',original.length,'entries; differences',differences.length);for(const d of differences.slice(0,20))console.log(JSON.stringify(d));
process.exitCode=differences.length?1:0;
