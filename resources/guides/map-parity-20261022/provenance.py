import os,json,hashlib
result=[]
for pid in os.listdir('/proc'):
    if not pid.isdigit():continue
    try:
        comm=open('/proc/'+pid+'/comm').read().strip()
        if not ('java' in comm or 'tastegeo' in comm or 'geoserver' in comm):continue
        args=open('/proc/'+pid+'/cmdline','rb').read().decode().split('\0')
        environment=dict(x.split('=',1) for x in open('/proc/'+pid+'/environ','rb').read().decode().split('\0') if '=' in x)
        roots=[]
        if environment.get('GEOSERVER_DATA_DIR'):roots.append(environment['GEOSERVER_DATA_DIR'])
        for n,arg in enumerate(args):
            if arg in ['--data-dir','--data-directory'] and n+1<len(args):roots.append(args[n+1])
            if arg.startswith('-DGEOSERVER_DATA_DIR='):roots.append(arg.split('=',1)[1])
        if 'tastegeo' in comm:roots.append('/srv/tastegeo/data')
        entries=[]
        for root in dict.fromkeys(roots):
            path='/proc/'+pid+'/root'+root if root.startswith('/') else '/proc/'+pid+'/cwd/'+root
            for current,dirs,files in os.walk(path):
                if current.count(os.sep)-path.count(os.sep)>4:dirs[:]=[];continue
                for f in files:
                    if f.endswith('.gpkg') or f=='boundary_lines.sld':
                        file=os.path.join(current,f)
                        with open(file,'rb') as stream:digest=hashlib.file_digest(stream,'sha256').hexdigest()
                        entries.append({'path':os.path.relpath(file,path),'size':os.path.getsize(file),'sha256':digest})
            if entries:break
        result.append({'process':comm,'dataRoots':roots,'files':entries})
    except (OSError,UnicodeError):pass
print(json.dumps(result))
