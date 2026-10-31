from pathlib import Path
import json,shutil
p=Path('apps/admin/tsconfig.json')
raw=Path(__file__).parent
shutil.copyfile(p,raw/'tsconfig.build.json')
current=json.loads(p.read_text(encoding='utf-8-sig'))
current['include']=[v for v in current['include'] if not v.startswith('.runtime/response-resource-bounds-20261030/')]
before=json.loads((raw/'tsconfig.before.json').read_text(encoding='utf-8-sig'))
assert current==before,'Unexpected concurrent config edit: preserve and review instead of overwriting'
p.write_bytes((raw/'tsconfig.before.json').read_bytes())
