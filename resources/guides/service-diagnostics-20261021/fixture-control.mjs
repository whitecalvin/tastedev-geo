import { readFileSync, writeFileSync, existsSync, renameSync, mkdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
const root='/mnt/data/build/geo-service-diagnostics-20261021',unit='/run/systemd/system/tastegeo-server.service';
if(!existsSync(root+'/server-unit-baseline'))writeFileSync(root+'/server-unit-baseline',readFileSync(unit));
const baseline=readFileSync(root+'/server-unit-baseline','utf8'),action=process.argv[2];
const samples='/usr/share/tastegeo/sample-data';
if(['match-version','reset-version'].includes(action)) {
 const path='/var/lib/dpkg/status';const s=readFileSync(path,'utf8').split(/\n\n+/).filter(entry=>!entry.trimStart().startsWith('Package: tastedev-geo\n')).join('\n\n').trimEnd();
 writeFileSync(path,s+'\n\nPackage: tastedev-geo\nStatus: install ok installed\nArchitecture: amd64\nVersion: '+(action==='match-version'?'0.2.19':'0.2.18')+'\nMaintainer: QA <qa@example.invalid>\nDescription: isolated installed version fixture\n\n');
} else {
 if(existsSync(samples+'.qa-held'))renameSync(samples+'.qa-held',samples);
 let config=baseline;
 if(['unconfigured','missing'].includes(action))config=config.replace(/^Environment=TASTEGEO_SAMPLE_DATA_DIR=.*\n/m,'');
 if(action==='missing')renameSync(samples,samples+'.qa-held');
 if(action==='unregistered') {
  mkdirSync(root+'/empty-catalog',{recursive:true});writeFileSync(root+'/empty-catalog/global.xml','<global/>');
  config=config.replace(root+'/catalog',root+'/empty-catalog').replace(root+'/native-state.json',root+'/empty-state.json');
 }
 if(!['unconfigured','missing','unregistered','restore'].includes(action))throw Error('unsupported isolated fixture action');
 writeFileSync(unit,config);if(existsSync(root+'/empty-catalog'))execFileSync('chown',['-R','tastegeo:tastegeo',root+'/empty-catalog']);
 execFileSync('systemctl',['daemon-reload']);execFileSync('systemctl',['restart','tastegeo-server.service']);
}
console.log('fixture action complete',action);
