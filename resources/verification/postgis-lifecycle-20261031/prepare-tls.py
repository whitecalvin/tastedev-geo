from pathlib import Path
import json,os,shutil,subprocess
R=Path.cwd();E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());tls=E/'private/tls';P=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';o='C:/Program Files/Git/usr/bin/openssl.exe'
old=E/'private/initial-tls';old.mkdir()
for p in tls.glob('*'):shutil.copy2(p,old/p.name)
with (E/'signed-certificate-fixture.log').open('wb') as f:
    def run(args):subprocess.run([o,*args],stdout=f,stderr=subprocess.STDOUT,check=True)
    ext=tls/'server.ext';ext.write_text('basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:localhost\n')
    for n,leaf in [('ca1','server'),('ca2','next')]:
        run(['req','-x509','-newkey','rsa:2048','-noenc','-days','2','-subj','/CN=Owned lifecycle '+n,'-addext','basicConstraints=critical,CA:TRUE','-keyout',str(tls/(n+'.key')),'-out',str(tls/(n+'.crt'))])
        run(['req','-new','-newkey','rsa:2048','-noenc','-subj','/CN=localhost','-keyout',str(tls/(leaf+'.key')),'-out',str(tls/(leaf+'.csr'))])
        run(['x509','-req','-in',str(tls/(leaf+'.csr')),'-CA',str(tls/(n+'.crt')),'-CAkey',str(tls/(n+'.key')),'-CAcreateserial','-days','2','-extfile',str(ext),'-out',str(tls/(leaf+'.crt'))])
base=[str(P/'psql.exe'),'-X','-At','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_lifecycle_20261031','-c']
assert subprocess.check_output(base+['SELECT marker FROM public.test_environment'],text=True).strip()==d['marker']
subprocess.run([str(P/'pg_ctl.exe'),'-D',d['data'],'reload'],check=True)
(E/'tls-fixture-correction.json').write_text(json.dumps({'reason':'Initial openssl self-signed server certificate was a CA certificate, rejected by rustls as an end entity. Replaced the owned fixture with two CA issuers and CA:false serverAuth localhost leaf certificates. Product verification was not weakened.','originalFixtureRetained':True,'osTrustChanged':False},indent=2)+'\n')
