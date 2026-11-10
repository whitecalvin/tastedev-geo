from pathlib import Path
import ast, hashlib, json, os, re, subprocess, sys

R = Path.cwd()
E = Path(__file__).resolve().parent
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
read = lambda p: json.loads(p.read_text(encoding='utf-8-sig'))
def save(p, data):
    p.write_text(json.dumps(data, ensure_ascii=False, indent=2)+'\n', encoding='utf-8', newline='\n')

before = read(E/'progress-policy-before.json')
tree = ast.parse((R/'tools/product_roadmap.py').read_text(encoding='utf-8'))
current = {n.name: hashlib.sha256(ast.dump(n, include_attributes=False).encode()).hexdigest()
           for n in tree.body if isinstance(n, ast.FunctionDef) and n.name in before['qualificationFunctionAst']}
assert current == before['qualificationFunctionAst'], 'Qualification semantics changed'
env = dict(os.environ, PYTHONUTF8='1')
command = [sys.executable, '-B', '-m', 'unittest', 'discover', '-s', 'tools', '-p', 'test_product_roadmap.py', '-v']
with (E/'progress-tests.log').open('w', encoding='utf-8', newline='\n') as log:
    result = subprocess.run(command, stdout=log, stderr=subprocess.STDOUT, env=env)
assert result.returncode == 0, (E/'progress-tests.log').read_text(encoding='utf-8')
count = int(re.search(r'Ran (\d+) tests', (E/'progress-tests.log').read_text(encoding='utf-8')).group(1))
assert count == 30
inputs = {n: sha(R/n) for n in ['tools/product_roadmap.py', 'tools/test_product_roadmap.py']}
proof = {'status': 'PASS', 'command': command, 'exit': result.returncode, 'passed': count,
         'inputs': inputs, 'logSha256': sha(E/'progress-tests.log'),
         'qualificationFunctionAstUnchanged': current,
         'scope': 'Reporting separates retained implementation/history from current-candidate attestation; no backend qualification logic changed.'}
save(E/'progress-policy-proof.json', proof)
reuse = read(E/'preservation-reuse.json')
reuse['historicalRoadmapToolTests'] = reuse['roadmapToolTests']
reuse['roadmapToolTests'] = {'inputs': inputs, 'passed': count, 'exit': 0,
                             'evidence': 'progress-policy-proof.json;progress-tests.log'}
save(E/'preservation-reuse.json', reuse)
print(json.dumps(proof), flush=True)
