from pathlib import Path
import subprocess,sys
E=Path(__file__).resolve().parent
text=(E/'run-exposed-declarations.py').read_text(encoding='utf-8').replace('declarations-exposed','declarations-checkpoint').replace('declaration-exposed-bodies','declaration-checkpoint-bodies')
needle="(E/'reference-declarations-checkpoint.py').write_text(text,encoding='utf-8')"
assert needle in text
text=text.replace(needle,"text=text.replace(\"for ws in ['ne','sf','topp','nurc']:\",\"db.execute('PRAGMA wal_checkpoint(TRUNCATE)');db.close()\\nfor ws in ['ne','sf','topp','nurc']:\")\n"+needle)
text=text.replace("save(E/'bounded-runtime-attempt.json',records)","save(E/'exposed-runtime-attempt.json',records)")
text=text.replace('Runtime publication schema availability remains a separate workflow gap.','Generated fixture WAL explicitly checkpointed before copying; both backends receive the same committed bytes.')
(E/'run-checkpoint-declarations.py').write_text(text,encoding='utf-8')
sys.exit(subprocess.call([sys.executable,'-B',str(E/'run-checkpoint-declarations.py')]))
