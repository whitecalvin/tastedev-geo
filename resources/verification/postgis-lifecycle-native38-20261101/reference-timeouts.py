from pathlib import Path
import json,os,socket,subprocess,threading,time,urllib.parse
R=Path.cwd();E=Path(__file__).resolve().parent;java=Path('C:/Users/whitecalvin/.jdks/jdk-21.0.2/bin/java.exe');cp=os.pathsep.join([str(R/'target/lifecycle-java'),str(R/'resources/verification/reference3-runtime-20261030/runtime/WEB-INF/lib/postgresql-42.7.13.jar')]);cases=[]
for tls in [False,True]:
    server=socket.socket();server.bind(('127.0.0.1',0));server.listen();port=server.getsockname()[1];finished=threading.Event()
    def peer():
        with server.accept()[0] as client:
            client.settimeout(3);client.recv(4096)
            if tls:client.sendall(b'S')
            finished.wait(3)
    thread=threading.Thread(target=peer);thread.start()
    try:
        opts={'sslmode':'verify-full' if tls else 'disable','loginTimeout':'1','connectTimeout':'1','socketTimeout':'2','sslrootcert':str(E/'private/tls/ca1.crt')};url=f'jdbc:postgresql://127.0.0.1:{port}/tastegeo_lifecycle_20261031?'+urllib.parse.urlencode(opts);start=time.monotonic();out=subprocess.check_output([str(java),'-cp',cp,'LifeProbe','connect',url],text=True,stderr=subprocess.DEVNULL,timeout=5);record=json.loads(out);record['case']='silent-tls' if tls else 'silent-auth';record['processMs']=round((time.monotonic()-start)*1000);assert not record['connected'] and 750<=record['elapsedMs'] and record['processMs']<4000;cases.append(record)
    finally:finished.set();thread.join(4);server.close();assert not thread.is_alive()
(E/'reference-timeouts.json').write_text(json.dumps({'cases':cases,'scope':'Exact frozen GeoServer pgJDBC with explicit loginTimeout1/connectTimeout1/socketTimeout2. These are driver options, not a claim that GeoTools pool Connection timeout bounds authentication.'},indent=2)+'\n');print('Reference JDBC silent auth/TLS deadlines PASS')
