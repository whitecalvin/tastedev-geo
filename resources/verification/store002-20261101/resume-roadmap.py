"""Resume only failed roadmap metadata gate with path-error diagnostics."""
import importlib.util, sys
from pathlib import Path
p=Path.cwd()/'tools/product_roadmap.py'
spec=importlib.util.spec_from_file_location('roadmap',p)
m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
original=m.local_input
def checked(root,name):
    try:return original(root,name)
    except ValueError:
        print('Rejected evidence path:',repr(name),'root:',root,'resolved:',(root/name).resolve(),flush=True)
        raise
m.local_input=checked
sys.argv=[str(p),'--source','D:/works/projects/GXSOFT/TASTEGEO/sources/v1.0/tastegeo-server/geoserver/geoserver']
m.main()
