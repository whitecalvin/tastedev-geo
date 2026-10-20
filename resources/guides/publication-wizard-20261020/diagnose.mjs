import {spawn} from 'node:child_process';
import {randomBytes} from 'node:crypto';
import {join} from 'node:path';
import {openSync,writeFileSync} from 'node:fs';
const root=join(import.meta.dirname,'actual-3'),token=randomBytes(36).toString('base64url'),env={...process.env};
for(const k of Object.keys(env))if(/^(TASTEGEO|GEOSERVER|POSTGIS|PG|DATABASE|KC_|NEXT_PUBLIC|NODE_OPTIONS)/i.test(k))delete env[k];
Object.assign(env,{GEOSERVER_DATA_DIR:join(root,'catalog'),GEOSERVER_RS_STATE_PATH:join(root,'state/native.json'),GEOSERVER_RS_LISTEN_ADDRESS:'127.0.0.1:6960',GEOSERVER_RS_BEARER_TOKEN:randomBytes(36).toString('base64url'),GEOSERVER_RS_ADMIN_BEARER_TOKEN:token,POSTGIS_URL:'postgresql://wizard_reader@127.0.0.1:5578/wizard?sslmode=disable'});
const p=spawn(join(root,'payload/tastegeo-server.exe'),[],{cwd:root,env,windowsHide:true,stdio:['ignore',openSync(join(root,'diagnostic-native-2.log'),'wx'),openSync(join(root,'diagnostic-native-error-2.log'),'wx')]});
try{
 for(let i=0;i<100;i++){try{if((await fetch('http://127.0.0.1:6960/health/live')).ok)break;}catch{}await new Promise(ok=>setTimeout(ok,100));}
 const results=[];
 for(const path of ['/rest/workspaces/missing_table/datastores/pg/featuretypes/points.json','/wfs?service=WFS&version=2.0.0&request=GetFeature&typeNames=missing_table:points&count=10&outputFormat=application/json']){
  const r=await fetch('http://127.0.0.1:6960'+path,{headers:{authorization:'Bearer '+token}});const text=(await r.text()).replace(/postgres(?:ql)?:\/\/[^\s<"']+/g,'[DB_URI]');results.push({path,status:r.status,text});
 }
 writeFileSync(join(root,'diagnostic.json'),JSON.stringify(results,null,2));console.log(JSON.stringify(results));
}finally{if(p.exitCode===null&&p.signalCode===null){p.kill();await new Promise(ok=>p.once('exit',ok));}}
