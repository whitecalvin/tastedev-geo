from pathlib import Path
import subprocess,os,json
R=Path.cwd();E=R/'resources/verification/ows-exception-profiles-20261031';env=dict(os.environ,CARGO_TARGET_DIR='target/release-gate',CARGO_BUILD_JOBS='2');g=[]
args=['cargo','test','--release','-p','tastegeo-wfs','-p','tastegeo-ogc-common']
with (E/'release-wfs-common.log').open('wb') as f:p=subprocess.run(args,env=env,stdout=f,stderr=subprocess.STDOUT)
g.append({'name':'wfs-common','exit':p.returncode});assert p.returncode==0
for name in ['xml_dispatch','capabilities_negotiation','dispatch_exceptions','workspace_services','wfs_','invalid_common_request','classify::','bootstraps_data_dir_into_composite_http_wms_and_wfs_handler','wms_adapter_renders_store_feature_through_http_dispatch']:
 with (E/('release-server-'+name.replace('::','')+'.log')).open('wb') as f:p=subprocess.run(['cargo','test','--release','-p','tastegeo-server','--lib',name],env=env,stdout=f,stderr=subprocess.STDOUT)
 g.append({'name':name,'exit':p.returncode});(E/'release-gates-progress.json').write_text(json.dumps(g,indent=2)+'\n');print(name,p.returncode,flush=True)
 if p.returncode:break
(E/'release-gates.json').write_text(json.dumps(g,indent=2)+'\n')
