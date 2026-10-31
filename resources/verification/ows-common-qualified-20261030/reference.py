"""Run only in a new /mnt/data/build sandbox on the development host."""
from pathlib import Path
import base64,hashlib,json,os,shutil,socket,subprocess,time,urllib.request,urllib.error
r=Path('/mnt/data/build/tastegeo-ows-common-20261030');os.environ['TMPDIR']=str(r)
prior=Path('/mnt/data/build/tastegeo-catalog-visibility-20261030')
assert not (r/'process.json').exists(),'Inspect previous owned process before reuse'
for n,source in [('data','reference-data'),('runtime','runtime')]:
    if not (r/n).exists():shutil.copytree(prior/source,r/n,ignore=shutil.ignore_patterns('logs','temp','work','*.log'))
(r/'data/security/layers.properties').write_text('*.*.r=*\n*.*.w=ROLE_ADMINISTRATOR\nmode=HIDE\n')
tmp=r/'java-tmp';tmp.mkdir(exist_ok=True)
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
cmd=['/usr/lib/jvm/java-21-openjdk-amd64/bin/java','-Xmx1024m','-Djava.awt.headless=true','-Djava.io.tmpdir='+str(tmp),'-DGEOSERVER_DATA_DIR='+str(r/'data'),'-jar','start.jar','jetty.http.host=127.0.0.1','jetty.http.port='+str(port)]
child=subprocess.Popen(cmd,cwd=r/'runtime',env=os.environ.copy(),stdin=subprocess.DEVNULL,stdout=(r/'reference.log').open('ab'),stderr=subprocess.STDOUT,start_new_session=True)
(r/'process.json').write_text(json.dumps({'pid':child.pid,'port':port,'command':cmd}))
base=f'http://127.0.0.1:{port}/geoserver'
auth='Basic '+base64.b64encode(b'admin:geoserver').decode()
def call(path):
    req=urllib.request.Request(base+path,headers={'Authorization':auth})
    try:
        with urllib.request.urlopen(req,timeout=30) as v:return v.status,dict(v.headers),v.read()
    except urllib.error.HTTPError as e:return e.code,dict(e.headers),e.read()
try:
    for _ in range(120):
        if child.poll() is not None:raise RuntimeError('Owned reference exited')
        try:
            status,headers,data=call('/rest/about/version.json')
            if status==200:break
        except (OSError,TimeoutError):pass
        time.sleep(1)
    else:raise RuntimeError('Readiness deadline')
    version=json.loads(data);assert '2.27.1' in json.dumps(version)
    (r/'version.json').write_text(json.dumps(version,indent=2))
    queries={}
    for service,path,version in [('WMS','/wms','1.3.0'),('WFS','/wfs','2.0.0'),('WCS','/wcs','2.0.1'),('WMTS','/gwc/service/wmts','1.0.0')]:
        baseq=f'SERVICE={service}&REQUEST=GetCapabilities&VERSION={version}'
        variants={'baseline':baseq,'service-space':baseq.replace('SERVICE='+service,'SERVICE=%20'+service+'%20'),'request-space':baseq.replace('REQUEST=GetCapabilities','REQUEST=%20GetCapabilities%20'),'version-space':baseq.replace('VERSION='+version,'VERSION=%20'+version+'%20'),'short-version':baseq.replace('VERSION='+version,'VERSION='+'.'.join(version.split('.')[:2])),'empty-service':baseq.replace('SERVICE='+service,'SERVICE='),'blank-service':baseq.replace('SERVICE='+service,'SERVICE=%20%09%20'),'case':f'sErViCe={service.lower()}&rEqUeSt=getcapabilities&vErSiOn={version}','duplicate-same':baseq+'&SERVICE='+service,'duplicate-conflict':baseq+'&SERVICE=INVALID','missing-request':f'SERVICE={service}&VERSION={version}','unknown-request':baseq.replace('GetCapabilities','MissingOperation'),'high-version':baseq.replace(version,'9.9.9'),'accept-version':f'SERVICE={service}&REQUEST=GetCapabilities&ACCEPTVERSIONS=9.9.9,{version}','unknown-accept':f'SERVICE={service}&REQUEST=GetCapabilities&ACCEPTVERSIONS=9.9.9'}
        for name,q in variants.items():queries[service+'-'+name]=path+'?'+q
    results=[];out=r/'responses';out.mkdir(exist_ok=True)
    for name,path in queries.items():
        status,h,data=call(path);(out/(name+'.bin')).write_bytes(data)
        results.append({'case':name,'path':path,'status':status,'contentType':h.get('Content-Type'),'sha256':hashlib.sha256(data).hexdigest()})
    binding={str(p.relative_to(r/'runtime')):hashlib.sha256(p.read_bytes()).hexdigest() for p in (r/'runtime').rglob('*') if p.is_file() and (p.name=='start.jar' or p.name.endswith('.war') or (p.name.startswith('gs-') and '2.27.1' in p.name))}
    (r/'reference-results.json').write_text(json.dumps({'cases':results,'version':'2.27.1','artifacts':binding},indent=2)+'\n')
    import zipfile
    with zipfile.ZipFile(r/'reference-responses.zip','w',zipfile.ZIP_DEFLATED) as z:
        for p in out.iterdir():z.write(p,p.name)
    print(json.dumps({'cases':len(results),'version':'2.27.1'}))
finally:
    child.terminate()
    try:child.wait(30)
    except subprocess.TimeoutExpired:child.kill();child.wait()
    (r/'shutdown.json').write_text(json.dumps({'ownedProcessExited':child.poll() is not None,'dataRetained':True})+'\n')
