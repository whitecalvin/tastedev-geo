"""Stop only the isolated GeoServer owned by this verification run."""
from pathlib import Path
import json
import os
import signal
import socket
import time

pid = 211427
owned_root = '/mnt/data/build/tastegeo-catalog-visibility-20261030'
proc = Path(f'/proc/{pid}')
if proc.exists():
    command = (proc / 'cmdline').read_bytes().decode().replace('\0', ' ')
    assert owned_root + '/reference-data' in command, 'PID identity changed; refusing to stop'
    os.kill(pid, signal.SIGTERM)
for _ in range(100):
    if not proc.exists() or (proc / 'stat').read_text().split()[2] == 'Z':
        break
    time.sleep(0.1)
exited = not proc.exists() or (proc / 'stat').read_text().split()[2] == 'Z'
with socket.socket() as sock:
    sock.settimeout(1)
    closed = sock.connect_ex(('127.0.0.1', 52451)) != 0
result = {'ownedPid': pid, 'ownedRoot': owned_root, 'ownedProcessExited': exited,
          'loopbackPortClosed': closed, 'dataAndRuntimePreserved': True}
print(json.dumps(result))
assert exited and closed
