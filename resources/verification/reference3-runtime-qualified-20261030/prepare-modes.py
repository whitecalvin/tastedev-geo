from pathlib import Path
import hashlib,json,os,subprocess
R=Path.cwd()/'resources/verification/reference3-runtime-20261030'
m2=Path('C:/Users/whitecalvin/.m2/repository')
jars=list((m2/'org/eclipse/jetty').rglob('12.1.12/*.jar'))+[m2/'jakarta/servlet/jakarta.servlet-api/6.1.0/jakarta.servlet-api-6.1.0.jar',m2/'org/slf4j/slf4j-api/2.0.18/slf4j-api-2.0.18.jar']
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
inputs={str(p):sha(p) for p in jars+[R/'ReferenceServer.java']}
dest=R/'launcher';dest.mkdir(exist_ok=True)
receipt=R/'launcher-build.json'
if receipt.exists():
    old=json.loads(receipt.read_text());assert old['inputs']==inputs and sha(dest/'ReferenceServer.class')==old['classSha256']
else:
    cmd=['C:/Users/whitecalvin/.jdks/jdk-21.0.2/bin/javac.exe','-cp',os.pathsep.join(map(str,jars)),'-d',str(dest),str(R/'ReferenceServer.java')]
    result=subprocess.run(cmd,stdout=subprocess.PIPE,stderr=subprocess.STDOUT);(R/'launcher-build.log').write_bytes(result.stdout);assert result.returncode==0
    receipt.write_text(json.dumps({'command':cmd,'inputs':inputs,'classSha256':sha(dest/'ReferenceServer.class'),'reason':'Previous source-file launch had no reusable class output; compile the fixture host once for subsequent isolated runs'},indent=2)+'\n')
source=(R/'run-reference.py').read_text()
prefix=source[:source.index('try:\n    for _ in range(180):')]
prefix=prefix.replace("os.pathsep.join(map(str,jars)),str(R/'ReferenceServer.java')","os.pathsep.join(map(str,jars+[R/'launcher'])),'ReferenceServer'")
prefix=prefix.replace("(R/'process.json')","(R/'modes-process.json')")
tail='''try:
    for _ in range(180):
        if child.poll() is not None:raise RuntimeError('Owned reference exited before ready')
        try:
            if (state/'port').exists():
                base='http://127.0.0.1:'+(state/'port').read_text().strip()+'/geoserver'
                status,h,body=call('/rest/about/version.json')
                if status==200:break
        except (OSError,TimeoutError):pass
        time.sleep(1)
    else:raise RuntimeError('Readiness timeout')
    assert '3.1.0-SNAPSHOT' in body.decode()
    probes={}
    for version,wmtver in [('1.1.1','1.3.0'),('1.3.0','9.9.9'),('9.9.9','1.1.1'),('bad','1.1.1'),('1.3.0','bad')]:
        probes['WMS-alias-'+version+'-'+wmtver]='/wms?SERVICE=WMS&REQUEST=GetCapabilities&VERSION='+version+'&WMTVER='+wmtver
    for version,accepted in [('2.0.0','1.1.0'),('1.1.0','2.0.0'),('2.0.0','bad'),('1.1.0','bad'),('1.1.0','0.1.0'),('1.1.0',''),('2.0.0','1.1.0,2.0.0')]:
        probes['WFS-stage-'+version+'-'+accepted]='/wfs?SERVICE=WFS&REQUEST=GetCapabilities&VERSION='+version+'&ACCEPTVERSIONS='+accepted
    extras=[];probe_dir=R/'probe-responses';probe_dir.mkdir()
    for name,path in probes.items():
        status,h,body=call(path);(probe_dir/(name+'.bin')).write_bytes(body)
        extras.append({'case':name,'path':path,'status':status,'contentType':h.get('Content-Type'),'sha256':hashlib.sha256(body).hexdigest()})
    (R/'reference-probes.json').write_text(json.dumps({'cases':extras},indent=2)+'\\n')
    with zipfile.ZipFile(R/'reference-probes.zip','w',zipfile.ZIP_DEFLATED) as z:
        for p in probe_dir.iterdir():z.write(p,p.name)
    reader_name='reference3_reader';password='isolated-reference3-reader'
    status,_,_=call('/rest/security/usergroup/users','POST',{'user':{'userName':reader_name,'password':password,'enabled':True}});assert status==201,status
    reader='Basic '+base64.b64encode((reader_name+':'+password).encode()).decode()
    reference=json.loads((ROOT/'resources/verification/ows-common-20261030/reference-normalized.json').read_text());queries=reference['queries'];results=[];captures=R/'mode-responses';captures.mkdir()
    for mode in ['HIDE','CHALLENGE','MIXED']:
        status,_,_=call('/rest/security/acl/catalog.json','PUT',{'mode':mode});assert status==200,(mode,status)
        for actor,authorization in [('anonymous',None),('reader',reader),('admin',auth)]:
            for name,path in queries.items():
                status,h,body=call(path,authorization=authorization);text=body.decode(errors='replace');out=captures/mode/actor;out.mkdir(parents=True,exist_ok=True);(out/(name+'.bin')).write_bytes(body)
                import re
                results.append({'mode':mode,'actor':actor,'case':name,'status':status,'challenge':h.get('WWW-Authenticate',h.get('Www-Authenticate')),'privateListed':('nurc__Img_Sample' in text if name=='wcsCapabilities' else 'ne:countries' in text),'exceptionCodes':re.findall(r'<(?:\\w+:)?(?:ServiceException|Exception)\\b[^>]*\\b(?:exceptionCode|code)="([^"]+)"',text),'sha256':hashlib.sha256(body).hexdigest()})
    (R/'reference-modes.json').write_text(json.dumps({'version':'3.1.0-SNAPSHOT','queries':queries,'cases':results,'requestCorpusOnlyReused':True},indent=2)+'\\n')
    with zipfile.ZipFile(R/'reference-modes.zip','w',zipfile.ZIP_DEFLATED) as z:
        for p in captures.rglob('*.bin'):z.write(p,p.relative_to(captures).as_posix())
    print(json.dumps({'modes':len(results),'probes':len(extras),'version':'3.1.0-SNAPSHOT'}))
finally:
    child.terminate()
    try:child.wait(30)
    except subprocess.TimeoutExpired:child.kill();child.wait()
    (R/'modes-shutdown.json').write_text(json.dumps({'ownedReferenceExited':child.poll() is not None,'stateRetained':True})+'\\n')
'''
(R/'run-modes.py').write_bytes((prefix+tail).encode())
