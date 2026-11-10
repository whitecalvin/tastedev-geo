"""Replay failed Native writes with frozen scripts, keys and reference responses.

The original paired probes remain immutable. Only the candidate, output prefix,
random key assignment and product loop are adapted; no oracle HTTP is repeated.
"""
from pathlib import Path
import ast
import copy
import hashlib
import json
import sys

E = Path(__file__).resolve().parent
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
kind = sys.argv[1]
assert kind in ('plain', 'dotted')
binding = json.loads((E / 'LEGACY-INSERT-ID-BASELINE-20261106.json').read_text())
script_name = ('verify-unicode-key-writes.py' if kind == 'plain'
               else 'probe-unicode-dotted-useexisting.py')
record_name = ('unicode-key-writes-0a5445d3.json' if kind == 'plain'
               else 'unicode-key-dotted-useexisting-0a5445d3.json')
assert sha(E / script_name) == binding['scriptInputs'][script_name]
assert sha(E / record_name) == binding['actualEvidence'][record_name]
baseline = json.loads((E / record_name).read_text(encoding='utf-8'))
assert baseline['originalRowsPreserved'] and baseline['status'] == 'FAILED'
reference = [case for case in baseline['cases'] if case['product'] == 'reference']
assert len(reference) == (8 if kind == 'plain' else 1)
raw_bindings = {}
for request in baseline['requests']:
    if request['product'] == 'reference' and 'body' in request:
        assert sha(E / request['body']) == request['sha256']
        raw_bindings[request['body']] = request['sha256']
assert raw_bindings


def seed_state(state):
    state['cases'] = copy.deepcopy(reference)
    state['visibleKeys'] = {'reference': baseline['visibleKeys']['reference']}
    state['reusedReference'] = {
        'record': record_name, 'sha256': sha(E / record_name),
        'originalScript': script_name, 'scriptSha256': sha(E / script_name),
        'probeKey': baseline['probeKey'], 'responseBindings': raw_bindings,
        'requestReconstruction': 'Unchanged original XML constructors and original probeKey',
        'referenceHttpRequestsThisRun': 0,
    }
    return state


class Replay(ast.NodeTransformer):
    def __init__(self):
        self.edits = {'region': 0, 'prefix': 0, 'state': 0, 'products': 0,
                      'requestBodyHash': 0}

    def visit_Assign(self, node):
        self.generic_visit(node)
        names = [target.id for target in node.targets if isinstance(target, ast.Name)]
        if 'region' in names:
            node.value = ast.Constant(baseline['probeKey']['구역'])
            self.edits['region'] += 1
        if names == ['prefix']:
            node.value = ast.parse(
                repr('legacy-insert-replay-' + kind + '-') + "+a['sha256'][:8]",
                mode='eval').body
            self.edits['prefix'] += 1
        if names == ['state']:
            node.value = ast.Call(func=ast.Name(id='seed_state', ctx=ast.Load()),
                                  args=[node.value], keywords=[])
            self.edits['state'] += 1
        if names == ['record'] and isinstance(node.value, ast.Dict):
            node.value.keys.append(ast.Constant('requestBodySha256'))
            node.value.values.append(ast.parse(
                'hashlib.sha256(body).hexdigest() if body is not None else None',
                mode='eval').body)
            self.edits['requestBodyHash'] += 1
        return node

    def visit_For(self, node):
        self.generic_visit(node)
        if (isinstance(node.target, ast.Name) and node.target.id == 'product'
                and isinstance(node.iter, ast.List)
                and [v.value for v in node.iter.elts] == ['reference', 'native']):
            node.iter = ast.List(elts=[ast.Constant('native')], ctx=ast.Load())
            self.edits['products'] += 1
        return node


transform = Replay()
tree = transform.visit(ast.parse((E / script_name).read_text(encoding='utf-8')))
assert transform.edits == dict.fromkeys(transform.edits, 1), transform.edits
ast.fix_missing_locations(tree)
exec(compile(tree, str(E / script_name), 'exec'),
     {'__file__': str(E / script_name), '__name__': '__main__', 'seed_state': seed_state})
