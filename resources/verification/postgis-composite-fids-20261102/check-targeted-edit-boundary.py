"""Bind the narrow production delta and preserve unaffected WFS evidence."""
from pathlib import Path
import hashlib
import json

R = Path.cwd()
E = Path(__file__).resolve().parent
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
source = R / 'crates/tastegeo-server/src/edit_operations.rs'
before = E / 'before-targeted-edit-lookup/edit_operations.rs'
text = source.read_text(encoding='utf-8')
new_comment = ('    // Resolve the same explicit target set for capability checks and the read\n'
               '    // transaction. Unrelated published backends must not make a targeted lookup\n'
               '    // ambiguous; mixed targets still fail closed in the router.\n')
assert text.count(new_comment) == 1
assert text.count('.transaction_capabilities(targets)') == 1
reverted = text.replace(new_comment, '    // Lookup must preserve the original single-backend key namespace too.\n')
reverted = reverted.replace('.transaction_capabilities(targets)', '.transaction_capabilities(&[])')
assert reverted.count('    mod targeted_lookup;\n\n') == 1
reverted = reverted.replace('    mod targeted_lookup;\n\n', '')
assert reverted == before.read_text(encoding='utf-8')
qualification = json.loads((E / 'LEGACY-INSERT-QUALIFICATION-20261106.json').read_text())
assert all(sha(R / name) == digest for name, digest in qualification['sourceBindings'].items())
gate = json.loads((E / 'targeted-edit-clippy-gate.json').read_text())
assert gate['exit'] == 0 and not gate['changedDuringGate']
assert sha(E / 'targeted-edit-clippy.log') == gate['logSha256']
assert all(sha(R / name) == digest for name, digest in gate['inputs'].items())
result = {
    'status': 'SOURCE_DELTA_AND_UNAFFECTED_WFS_SCOPE_VERIFIED',
    'beforeSourceSha256': sha(before), 'currentSourceSha256': sha(source),
    'normalizedReversalEqualsBefore': True,
    'productionDelta': 'lookup passes the explicit target set to transaction_capabilities; no unrelated production function changed in this module',
    'newTests': 'crates/tastegeo-server/src/edit_operations/tests/targeted_lookup.rs',
    'newTestsSha256': sha(R / 'crates/tastegeo-server/src/edit_operations/tests/targeted_lookup.rs'),
    'preservedWfsQualification': {'record': 'LEGACY-INSERT-QUALIFICATION-20261106.json',
                                 'sha256': sha(E / 'LEGACY-INSERT-QUALIFICATION-20261106.json'),
                                 'allWfsProducerInputsUnchanged': True},
    'strictClippy': {'record': 'targeted-edit-clippy-gate.json', 'sha256': sha(E / 'targeted-edit-clippy-gate.json')},
    'wholeCandidateQualified': False, 'wholeProductComplete': False,
}
(E / 'targeted-edit-source-boundary.json').write_text(json.dumps(result, indent=2) + '\n')
p = E / 'checkpoint.json'
d = json.loads(p.read_text(encoding='utf-8'))
d['currentGateRunner'] = {'runner': 47116, 'pipeline': 'targeted-edit-pipeline.json',
                          'previousRunner': 90879, 'previousTerminalExit': 1,
                          'resumeReason': 'Two test assertion lint diagnostics only; first failed Clippy resumed, earlier WFS results preserved'}
d['targetedEditLookup20261106'].update(runner=47116, strictClippy='PASS',
    clippyRecord='targeted-edit-clippy-gate.json', sourceBoundary='targeted-edit-source-boundary.json')
p.write_text(json.dumps(d, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
for p in [E / 'CURRENT.ko.md', R / 'IMPLEMENTATION_STATUS.md', R / 'IMPLEMENTATION_PLAN.md', R / 'RELEASE_READINESS.md']:
    text = p.read_text(encoding='utf-8')
    text = text.replace('Server 검증 pipeline90879 진행 중', 'Server 엄격 Clippy 통과, Debug/관련 Release/개발 빌드 pipeline47116 진행 중', 1)
    p.write_text(text, encoding='utf-8', newline='\n')
print('Narrow production delta, unchanged WFS producer, strict Clippy and current runner bound.')
