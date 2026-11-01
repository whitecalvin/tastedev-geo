from pathlib import Path
import json,os,subprocess,time,re
E=Path(__file__).resolve().parent;env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','POSTGIS','PG'))};env.update(CARGO_TARGET_DIR='target/release-gate',CARGO_BUILD_JOBS='1')
old=(E/'native-release-attempt2-socket.log').read_text(encoding='utf-8');exe=re.findall(r'\((target[/\\]release-gate[/\\]release[^)]*tastegeo_server[^)]*\.exe)\)',old)[0]
names=['tests::disconnected_http_client_is_bounded_by_stream_deadline','tests::graceful_shutdown_completes_server_task','tests::jwt_bearer_tokens_sign_users_in'];records=[];start=time.time()
with (E/'native-release.log').open('wb') as f:
 for name in names:
  cmd=[exe,'--exact',name,'--nocapture'];p=subprocess.run(cmd,env=env,stdout=f,stderr=subprocess.STDOUT);records.append({'command':cmd,'exit':p.returncode});assert p.returncode==0,name
 cmd=['cargo','test','--release','-p','tastegeo-wfs'];p=subprocess.run(cmd,env=env,stdout=f,stderr=subprocess.STDOUT);records.append({'command':cmd,'exit':p.returncode});assert p.returncode==0
(E/'release-resume.json').write_text(json.dumps({'prior':'native-release-attempt2-socket.log','priorPassed':298,'priorIgnored':8,'failedExactRetested':names,'records':records},indent=2)+'\n')
g=json.loads((E/'native-gates-progress.json').read_text());g=[x for x in g if x['name']!='release'];g.append({'name':'release','exit':0,'seconds':round(time.time()-start,2),'command':['scoped resume: release-resume.json; prior pass298 retained']});(E/'native-gates-progress.json').write_text(json.dumps(g,indent=2)+'\n');print('Release resumed PASS',flush=True)
