import {spawnSync} from 'node:child_process';
import {resolve} from 'node:path';
const repo=resolve(import.meta.dirname,'../../..');
const steps=[
 ['compat-symlink-file','exec',resolve(repo,'target/debug/deps/tastegeo_compat_tests-39efabb66bb28e4e.exe'),'--exact','bounded_evidence_file::tests::rejects_a_symlink_even_when_its_target_is_a_valid_regular_file'],
 ['compat-symlink-parent','exec',resolve(repo,'target/debug/deps/tastegeo_compat_tests-39efabb66bb28e4e.exe'),'--exact','bounded_evidence_file::tests::rejects_evidence_below_a_symlinked_directory'],
 ['compat-symlink-output','exec',resolve(repo,'target/debug/deps/tastegeo_compat_tests-39efabb66bb28e4e.exe'),'--exact','bounded_evidence_file::tests::verified_writer_rejects_a_symlinked_output_directory'],
 ['compat-bins','cargo','test','-p','tastegeo-compat-tests','--bins'],
 ['catalog-compat-doc','cargo','test','-p','tastegeo-catalog','-p','tastegeo-compat-tests','--doc'],
 ['rust-debug-remainder','cargo','test','--workspace','--exclude','tastegeo-catalog','--exclude','tastegeo-compat-tests'],
 ['rust-release','cargo','test','--workspace','--release'],
 ['postgis-debug-final','cargo','test','-p','tastegeo-store-postgis'],
 ['postgis-release-final','cargo','test','--release','-p','tastegeo-store-postgis'],
 ['rust-clippy-final','cargo','clippy','--workspace','--all-targets','--all-features','--','-D','warnings'],
 ['native-build','cargo','build','--release','-p','tastegeo-server','--bin','tastegeo-server']
];
let admitted=!process.argv[2];
for(const step of steps){if(step[0]===process.argv[2])admitted=true;if(!admitted)continue;const r=spawnSync(process.execPath,[resolve(import.meta.dirname,'gate.mjs'),...step],{cwd:repo,stdio:'inherit',windowsHide:true});if(r.status!==0)process.exit(r.status??1);}
