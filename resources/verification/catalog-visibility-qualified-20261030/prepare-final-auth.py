from pathlib import Path
import hashlib
import json
import time

root = Path.cwd()
raw = root / 'resources/verification/catalog-visibility-20261030'
dest = root / 'resources/verification/catalog-visibility-auth-final-20261030'
dest.mkdir(exist_ok=True)
native = root / 'artifacts/build/catalog-visibility-20261030/legend-contract/tastegeo-server.exe'
result = raw / 'native-legend-qualified-results.json'
for _ in range(90):
    if result.is_file():
        break
    time.sleep(2)
assert result.is_file(), 'Final native comparison must finish before rebinding prior contracts'
digest = hashlib.sha256(native.read_bytes()).hexdigest()
assert json.loads(result.read_text(encoding='utf-8'))['binarySha256'] == digest
for name in ['prior-contract-revalidation.mjs', 'prior-auth-store-revalidation.mjs', 'prior-connection-revalidation.mjs']:
    text = (raw / name).read_text(encoding='utf-8')
    text = text.replace('catalog-visibility-20261030/product/tastegeo-server.exe',
                        'catalog-visibility-20261030/legend-contract/tastegeo-server.exe')
    text = text.replace('cc6ccffade0d32c3f6d5dca19155eabd7d5d78fa3cb9307517cb8da4dfa90b74', digest)
    (dest / name).write_bytes(text.encode())
