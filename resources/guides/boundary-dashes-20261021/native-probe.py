import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import time
import urllib.parse
import urllib.request
from PIL import Image

root = Path(__file__).resolve().parents[3]
out = Path(__file__).resolve().parent
label = sys.argv[1]
exe = Path(sys.argv[2]).resolve()
samples = root / 'packaging/sample-data'
def hashes(folder):
    return {str(p.relative_to(folder)): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in sorted(folder.rglob('*')) if p.is_file()}
before = hashes(samples)
data = out / ('data-' + label)
if not data.exists():
    shutil.copytree(samples, data)
assert hashes(data) == before
port = 17861
with socket.socket() as check:
    check.bind(('127.0.0.1', port))
env = {k: v for k, v in os.environ.items()
       if not k.startswith(('GEOSERVER_', 'TASTEGEO_', 'POSTGIS'))}
env.update(GEOSERVER_DATA_DIR=str(data), GEOSERVER_RS_LISTEN_ADDRESS=f'127.0.0.1:{port}',
           GEOSERVER_RS_ALLOW_ANONYMOUS_READ='true', GEOSERVER_RS_WATCH_DATA_DIR='false')
results = {'label': label, 'binary_sha256': hashlib.sha256(exe.read_bytes()).hexdigest(), 'maps': []}
with (out / (label + '-native.log')).open('wb') as log:
    process = subprocess.Popen([str(exe)], env=env, stdout=log, stderr=log,
                               creationflags=subprocess.CREATE_NO_WINDOW)
    try:
        for _ in range(900):
            assert process.poll() is None, 'native stopped; see local log'
            try:
                with urllib.request.urlopen(f'http://127.0.0.1:{port}/health/ready', timeout=1) as response:
                    if response.status == 200:
                        break
            except Exception:
                time.sleep(.2)
        else:
            raise RuntimeError('native readiness timeout')
        for name, bbox in [('world', '-180,-90,180,90'), ('asia', '60,0,150,60'),
                           ('korea', '120,30,135,45')]:
            query = urllib.parse.urlencode(dict(SERVICE='WMS', VERSION='1.1.1', REQUEST='GetMap',
                LAYERS='ne:boundary_lines', STYLES='', SRS='EPSG:4326', BBOX=bbox,
                WIDTH='960', HEIGHT='480', FORMAT='image/png', TRANSPARENT='true'))
            with urllib.request.urlopen(f'http://127.0.0.1:{port}/wms?{query}', timeout=90) as response:
                assert response.status == 200 and response.headers.get_content_type() == 'image/png'
                body = response.read()
            image = Image.open(io.BytesIO(body)).convert('RGBA')
            assert image.size == (960, 480)
            count = sum(p[3] != 0 for p in image.getdata())
            assert count > 0
            (out / f'{label}-{name}.png').write_bytes(body)
            results['maps'].append(dict(name=name, bbox=bbox, painted_pixels=count,
                sha256=hashlib.sha256(body).hexdigest()))
    finally:
        process.terminate()
        process.wait(timeout=20)
assert hashes(samples) == before
assert hashes(data) == before
results['original_and_copy_unchanged'] = len(before)
(out / f'{label}-http.json').write_text(json.dumps(results, indent=2), encoding='utf-8')
print(json.dumps(results, indent=2))
