from pathlib import Path
import hashlib
import json
import shutil
import subprocess

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[2]
WORK = ROOT / 'target/security-sqli-20261117'
WORK.mkdir(parents=True, exist_ok=True)
manifest = '''[package]
name = "tastegeo-sqli-audit"
version = "0.0.0"
edition = "2024"
[workspace]
[dependencies]
tastegeo-store-postgis = { path = "../../crates/tastegeo-store-postgis" }
tastegeo-filter = { path = "../../crates/tastegeo-filter" }
tastegeo-datastore-api = { path = "../../crates/tastegeo-datastore-api" }
[[bin]]
name = "tastegeo-sqli-audit"
path = "../../resources/verification/sql-injection-audit-20261117/harness.rs"
'''
(WORK / 'Cargo.toml').write_text(manifest, encoding='utf8')
(OUT / 'audit-harness.toml').write_text(manifest, encoding='utf8')
shutil.copy2(ROOT / 'Cargo.lock', WORK / 'Cargo.lock')
paths = ['Cargo.lock', 'crates/tastegeo-store-postgis/src/lib.rs', 'crates/tastegeo-store-postgis/src/view.rs', 'crates/tastegeo-filter/src/lib.rs', 'crates/tastegeo-server/src/lib.rs']
(OUT / 'source-inputs.json').write_text(json.dumps(dict(head=subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT).decode().strip(), files={p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in paths}), indent=2), encoding='utf8')
print(WORK)
