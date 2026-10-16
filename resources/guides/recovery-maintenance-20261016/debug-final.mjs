import {existsSync,readFileSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {spawnSync} from 'node:child_process';
import assert from 'node:assert/strict';
const repo=resolve(import.meta.dirname,'../../..'),receipt=join(repo,'resources/verification/recovery-maintenance-20261016/rust-debug-final.json');
while(!existsSync(receipt))await new Promise(ok=>setTimeout(ok,1000));
assert.equal(JSON.parse(readFileSync(receipt)).exit,0,'Prior PostGIS and pre-extraction Server gate');
const r=spawnSync(process.execPath,[join(import.meta.dirname,'gate.mjs'),'rust-debug-server-final','cargo','test','-p','tastegeo-server'],{cwd:repo,stdio:'inherit',windowsHide:true});process.exit(r.status??1);
