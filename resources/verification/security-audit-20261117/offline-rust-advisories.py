import hashlib
import json
from pathlib import Path
import re
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[3]
OUT = Path(__file__).resolve().parent
DB = Path('C:/Users/whitecalvin/.cargo/advisory-db')
packages = tomllib.loads((ROOT / 'Cargo.lock').read_text(encoding='utf8'))['package']
matches = []
errors = []
scanned = 0
for package in packages:
    if not package.get('source', '').startswith('registry+'):
        continue
    for path in (DB / 'crates' / package['name']).glob('*.md'):
        scanned += 1
        try:
            raw = path.read_text(encoding='utf8')
            advisory = tomllib.loads(raw.split('```toml', 1)[1].split('```', 1)[0])
            if advisory['advisory'].get('withdrawn'):
                continue
            matches.append(dict(package=package['name'], version=package['version'], advisory=advisory,
                                path=str(path), sha256=hashlib.sha256(path.read_bytes()).hexdigest()))
        except Exception as error:
            errors.append(dict(path=str(path), error=str(error)))
(OUT / 'rust-advisory-candidates.json').write_text(json.dumps(dict(scanned=scanned, matches=matches, errors=errors), default=str, indent=2), encoding='utf8')
print(json.dumps(dict(scanned=scanned, candidates=len(matches), errors=len(errors))))
