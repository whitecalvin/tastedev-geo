"""Reuse the existing read-only preservation checks after the observed DB loss."""
from pathlib import Path
import hashlib
import json
import os
import subprocess
import uuid

E = Path(__file__).resolve().parent
R = Path.cwd()
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
producer = E / 'qualify-global-layers.py'
source = producer.read_text(encoding='utf-8')
start = source.index("old=json.loads((E/'HANDLE-QUALIFICATION-20261106.json').read_text())")
end = source.index('\nreport=', start)
checks = source[start:end]
assert 'UPDATE ' not in checks and 'DELETE ' not in checks and 'INSERT ' not in checks
scope = {'Path': Path, 'E': E, 'R': R, 'hashlib': hashlib, 'json': json,
         'os': os, 'subprocess': subprocess, 'uuid': uuid, 'sha': sha}
exec(compile(checks, str(producer), 'exec'), scope)
fixture = json.loads((E / 'unicode-admin-fixture.json').read_text(encoding='utf-8'))
original = json.loads((E / 'private/unicode-key-fixture.json').read_text())
assert str(uuid.UUID(scope['d']['generation'])) == scope['d']['generation']
assert fixture['status'] == 'READY_FOR_ACTUAL_BROWSER'
report = {'status': 'ORIGINAL_STATE_PRESERVED_AFTER_OBSERVED_RUNTIME_LOSS',
    'checkProducer': producer.name, 'checkProducerSha256': sha(producer),
    'data': scope['data'], 'otherThreeTablesEmpty': True,
    'originalNativeReceiptsUnchanged': True, 'originalAdminIntentsUnchanged': True,
    'recoveryGenerationAndNormalPhaseUnchanged': True,
    'operatingDataTouched': False,
    'scope': 'Observed tool-runtime/DB termination recovery, not a planned complete fault-injection acceptance claim',
    'wholeProductComplete': False}
path = E / 'targeted-edit-runtime-resume-preservation.json'
assert not path.exists()
path.write_text(json.dumps(report, indent=2) + '\n')
print('Original five tables, three empty tables, prior results/intents and normal recovery generation remain unchanged.')
