"""Run only on development host 102 in the named, isolated task directory."""
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import xml.etree.ElementTree as ET

root = Path('/mnt/data/build/tastegeo-map-interaction-20261023')
assert root.is_dir()
os.environ['TMPDIR'] = str(root)
runtime = root / 'runtime'
data = root / 'reference-data'
with socket.socket() as probe:
    probe.bind(('127.0.0.1', 18943))
if not data.exists():
    shutil.copytree(root / 'data', data)
    for name in ('global.xml', 'logging.xml', 'wms.xml', 'wfs.xml', 'wcs.xml',
                 'settings.xml', 'security', 'logs'):
        source = runtime / 'data_dir' / name
        target = data / name
        if source.is_dir():
            shutil.copytree(source, target)
        elif source.is_file():
            shutil.copy2(source, target)
temporary = root / 'java-tmp'

# Match the read-only observed reference language contract. Do not copy its
# global configuration or credentials into this public isolated fixture.
global_file = data / 'global.xml'
global_xml = ET.parse(global_file)
settings = global_xml.getroot().find('settings')
assert settings is not None
locale = settings.find('defaultLocale')
if locale is None:
    locale = ET.SubElement(settings, 'defaultLocale')
locale.text = 'ko_KR'
global_xml.write(global_file, encoding='UTF-8', xml_declaration=True)
temporary.mkdir(exist_ok=True)
command = ['/usr/lib/jvm/java-21-openjdk-amd64/bin/java', '-Xmx1536m',
           '-Djava.awt.headless=true', '-Djava.io.tmpdir=' + str(temporary),
           '-DGEOSERVER_DATA_DIR=' + str(data), '-Djts.overlay=ng',
           '-jar', 'start.jar', 'jetty.http.host=127.0.0.1', 'jetty.http.port=18943']
with (root / 'reference.log').open('ab') as log:
    process = subprocess.Popen(command, cwd=runtime, env=os.environ.copy(),
                               stdin=subprocess.DEVNULL, stdout=log, stderr=log,
                               start_new_session=True)
(root / 'reference-process.json').write_text(json.dumps({'pid': process.pid,
    'command': command, 'cwd': str(runtime), 'data': str(data)}, indent=2) + '\n')
print(json.dumps({'pid': process.pid, 'port': 18943}))
