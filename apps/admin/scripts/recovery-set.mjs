// Read-only backup hashing; no backup, restore, database connection or packaging.
import {createHash,randomUUID} from 'node:crypto';
import {createReadStream,readFileSync,writeFileSync} from 'node:fs';
import {parseRecoverySet} from '../lib/tastegeo/recovery-set.ts';
const [mode,backupPath,manifestOrSet,backupId,output]=process.argv.slice(2);
const digest=raw=>createHash('sha256').update(raw).digest('hex');
async function hashFile(path){const hash=createHash('sha256');for await(const chunk of createReadStream(path))hash.update(chunk);return hash.digest('hex');}
if(mode==='create'&&backupPath&&manifestOrSet&&backupId&&output){
  const exported=JSON.parse(readFileSync(manifestOrSet,'utf8').replace(/^\uFEFF/,''));
  if(typeof exported.manifestText!=='string'||digest(exported.manifestText)!==exported.sha256)throw Error('Original manifest UTF-8 bytes/SHA required; re-export from trusted source.');
  const manifest=JSON.parse(exported.manifestText);
  if(manifest.version!==3||manifest.coverageMissing?.length||!manifest.catalog?.fingerprint)throw Error('Complete version3 source manifest required.');
  const set={version:1,setId:randomUUID(),backupId,backupSha256:await hashFile(backupPath),manifestSha256:exported.sha256,catalogFingerprint:manifest.catalog.fingerprint,databaseIdentity:manifest.databaseIdentity,targets:manifest.targets.map(t=>t.table).sort((a,b)=>Buffer.compare(Buffer.from(a),Buffer.from(b)))};
  const raw=JSON.stringify(set);parseRecoverySet(raw);
  writeFileSync(output,raw,{flag:'wx'});
  console.log(JSON.stringify({setId:set.setId,backupId,TASTEGEO_EDIT_RECOVERY_SET_SHA256:digest(raw),backupSha256:set.backupSha256}));
}else if(mode==='verify'&&backupPath&&manifestOrSet){
  const raw=readFileSync(manifestOrSet,'utf8'),set=parseRecoverySet(raw);
  if(await hashFile(backupPath)!==set.backupSha256)throw Error('Backup bytes do not match recovery set. Keep writes closed.');
  console.log(JSON.stringify({pass:true,setId:set.setId,backupId:set.backupId,backupSha256:set.backupSha256,setSha256:digest(raw)}));
}else throw Error('create <backup> <manifest-export.json> <backup-id> <new-set.json> | verify <backup> <set.json>');
