"""Drain only the recorded immutable owned Native; retain all state and keys."""
from pathlib import Path
import hashlib,json,subprocess,time
R=Path.cwd();E=Path(__file__).resolve().parent
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
live=json.loads((E/'native-live.json').read_text());current=json.loads((E/'artifact.json').read_text())
assert live['ownedOnly'] and live['baseUrl'].startswith('http://127.0.0.1:')
old=current if current['sha256']==live['nativeSha256'] else json.loads((E/('artifact-'+live['nativeSha256']+'.json')).read_text())
expected=(R/old['path']).resolve();assert sha(expected)==live['nativeSha256']
ps='C:/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
def shell(code):return subprocess.check_output([ps,'-NoProfile','-Command',code],text=True).strip()
code=f"$p=Get-CimInstance Win32_Process -Filter 'ProcessId={live['pid']}'; if($p){{$p.ExecutablePath}}"
path=shell(code)
proof={'beforeSha256':live['nativeSha256'],'afterSha256':current['sha256'],'pid':live['pid'],'stateRetained':True,'operatingDataTouched':False,'retainedInputs':{name:sha(E/name) for name in ['private/native/auth.json','private/environment.json']}}
if path:
 assert Path(path).resolve()==expected,'Owned executable changed; do not stop it'
 archive=E/('native-live-before-global-layer-'+str(time.time_ns())+'.json');archive.write_bytes((E/'native-live.json').read_bytes())
 # Acquire a process handle and recheck identity before signaling the owned watchdog.
 escaped=str(expected).replace("'","''");stop=str((E/'private/native/stop').resolve()).replace("'","''")
 code=f"$p=Get-Process -Id {live['pid']} -ErrorAction Stop; if($p.Path -ne '{escaped}'){{throw 'Identity changed'}}; [IO.File]::WriteAllText('{stop}','owned candidate replacement'); if(-not $p.WaitForExit(30000)){{throw 'Owned Native did not exit'}}"
 signaled=time.time();shell(code)
 for _ in range(100):
  p=E/'native-shutdown.json'
  if p.stat().st_mtime>=signaled and json.loads(p.read_text())['ownedNativeExited']:break
  time.sleep(.1)
 else:raise RuntimeError('Fresh owned shutdown receipt missing')
 proof['freshShutdownReceipt']=True
else:
 p=E/'native-shutdown.json';assert p.stat().st_mtime>=(E/'native-live.json').stat().st_mtime
 assert json.loads(p.read_text())['ownedNativeExited'];proof['alreadyExitedWithFreshReceipt']=True
proof_path=E/('native-global-layer-stop-proof-'+str(time.time_ns())+'.json')
proof_path.write_text(json.dumps(proof,indent=2)+'\n')
(E/'native-global-layer-last-stop.json').write_text(json.dumps({'proof':proof_path.name,'sha256':sha(proof_path)},indent=2)+'\n')
print('Owned previous Native exited; immutable executable, auth, state, generation and keys retained.')
