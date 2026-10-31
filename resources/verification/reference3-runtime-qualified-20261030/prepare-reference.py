from pathlib import Path
import hashlib,io,json,subprocess,zipfile
ROOT=Path.cwd();R=ROOT/'resources/verification/reference3-runtime-20261030'
SRC=Path('D:/works/projects/GXSOFT/TASTEGEO/sources/v1.0/tastegeo-server/geoserver/geoserver')
OLD='fbf8bbc9e2c82271c1129fc77effbb09b1f20ae3';NEW='43aad8a81dec0d5376ad58f7929b3cac60a7dbbb'
def git(*a):return subprocess.check_output(['git','-C',str(SRC),*a])
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
war=SRC/'src/web/app/target/geoserver.war'
assert sha(war)=='41089c579ca92049e196dd3595192137d9801784a9e2dd86d25879d41c72dcf8'
changes=git('diff','--name-only',OLD,NEW,'--','src').decode().splitlines()
expected={'src/pom.xml','src/community/gsr/pom.xml','src/community/monitor-kafka/pom.xml','src/community/ncwms/pom.xml','src/community/ogcapi/dggs/web-dggs/pom.xml','src/community/pom.xml','src/extension/monitor/core/pom.xml','src/extension/monitor/core/src/main/java/org/geoserver/monitor/web/ActivityChartBasePanel.java'}
assert set(changes)==expected
pom=git('show',OLD+':src/pom.xml')
for a,b in [(b'<poi.version>5.4.0</poi.version>',b'<poi.version>5.5.1</poi.version>'),(b'<groupId>jfree</groupId>',b'<groupId>org.jfree</groupId>'),(b'<version>1.0.10</version>',b'<version>1.0.19</version>'),(b'<version>1.18.3</version>',b'<version>1.23.1</version>'),(b'<version>3.11.0</version>',b'<version>3.13.2</version>')]:
    assert pom.count(a)==1,a
    pom=pom.replace(a,b)
assert pom==git('show',NEW+':src/pom.xml')
trees={}
for name in ['src/platform','src/main','src/ows','src/security','src/rest','src/restconfig','src/wfs','src/wfs-core','src/wfs1_x','src/wfs2_x','src/wms','src/wms1_1','src/wms1_3','src/wcs','src/wcs2_0','src/gwc','src/web']:
    a=git('ls-tree',OLD,'--',name).decode();b=git('ls-tree',NEW,'--',name).decode()
    if not a:continue
    assert a==b,name
    trees[name]=a.split()[2]
libhash={};builds={}
runtime=R/'runtime'
assert not runtime.exists(),'Keep existing runtime immutable; use recorded binding'
runtime.mkdir()
with zipfile.ZipFile(war) as z:
    libraries=[n for n in z.namelist() if n.startswith('WEB-INF/lib/') and n.endswith('.jar')]
    absent=['poi','jfree','jsoup','wiremock','monitor','gsr','dggs','ncwms','kafka']
    assert not [n for n in libraries if any(k in n.lower() for k in absent)]
    for name in libraries:
        data=z.read(name);libhash[name]=hashlib.sha256(data).hexdigest()
        if name.startswith('WEB-INF/lib/gs-'):
            with zipfile.ZipFile(io.BytesIO(data)) as j:
                manifest=j.read('META-INF/MANIFEST.MF').decode(errors='replace')
                fields=dict(line.split(': ',1) for line in manifest.splitlines() if ': ' in line)
                assert fields.get('Project-Version')=='3.1.0-SNAPSHOT',name
                assert fields.get('Git-Revision')==OLD,name
                builds[name]={'version':fields['Project-Version'],'revision':fields['Git-Revision']}
    # Extract only a pre-existing public WAR; no package generation.
    for entry in z.infolist():
        dest=(runtime/entry.filename).resolve()
        assert dest.is_relative_to(runtime.resolve())
    z.extractall(runtime)
record={'schemaVersion':1,'version':'3.1.0-SNAPSHOT','activeSourceCommit':NEW,'artifactRevision':OLD,'artifactSha256':sha(war),'status':'CORE_SOURCE_EQUIVALENCE_VERIFIED','scope':['CAT-001','SEC-001','OWS-001','stock-WMS-WFS-WCS-WMTS'],
 'excluded':'Changed extension/community modules and whole-product acceptance; no equivalence claim for omitted modules.',
 'changedSourcePaths':changes,'coreTreeObjects':trees,'absentChangedDependencies':absent,'libraries':libhash,'moduleBuildMetadata':builds,
 'policy':'Keep runtime Git-Revision intact. Current source core trees are byte-identical; all dependencyManagement changes name artifacts absent from this WAR. Frozen dependency bytes define this reference environment.'}
(R/'core-equivalence.json').write_text(json.dumps(record,indent=2)+'\n')
print(json.dumps({'coreTrees':len(trees),'libraries':len(libhash),'modules':len(builds),'warPreserved':True}))
