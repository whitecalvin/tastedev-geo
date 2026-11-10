"""Record observed owned runtime absence; preserve receipts before resuming."""
from pathlib import Path
import hashlib
import json
import socket
import subprocess
import time

E = Path(__file__).resolve().parent
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
shell = 'C:/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
proof = {'status': 'OWNED_RUNTIME_ABSENCE_CONFIRMED',
         'watchdogHandlesMissing': [76087, 24137], 'operatingDataTouched': False,
         'wholeProductComplete': False, 'runtimes': [], 'time': time.time()}
for live_name, shutdown_name in [
        ('native-live.json', 'native-shutdown.json'),
        ('admin-server-restore-final-live.json', 'admin-server-restore-final-shutdown.json')]:
    live = json.loads((E / live_name).read_text())
    assert live['ownedOnly']
    pid = live['pid']
    result = subprocess.check_output([shell, '-NoProfile', '-Command',
        f"$p=Get-CimInstance Win32_Process -Filter 'ProcessId={pid}'; if($p){{throw 'Recorded PID still exists'}}; 'absent'"], text=True)
    assert result.strip() == 'absent'
    port = int(live['baseUrl'].rsplit(':', 1)[1])
    with socket.socket() as probe:
        probe.bind(('127.0.0.1', port))
    shutdown = E / shutdown_name
    if shutdown.exists():
        archive = E / (shutdown.stem + '-before-runtime-loss-' + sha(shutdown)[:16] + '.json')
        if not archive.exists():
            archive.write_bytes(shutdown.read_bytes())
    proof['runtimes'].append({'liveRecord': live_name, 'liveSha256': sha(E / live_name),
                              'pid': pid, 'pidAbsent': True, 'portBindable': True})
    key = 'ownedNativeExited' if live_name == 'native-live.json' else 'ownedAdminExited'
    shutdown.write_text(json.dumps({key: True, 'stateRetained': True,
        'operatingDataTouched': False, 'gracefulShutdownVerified': False,
        'observation': 'Recorded PID absent and exact owned port bindable after watchdog handle loss'}) + '\n')
target = E / ('runtime-loss-absence-' + str(time.time_ns()) + '.json')
target.write_text(json.dumps(proof, indent=2) + '\n')
print('Owned runtime PID absence and free ports recorded; old shutdown receipts preserved.')
