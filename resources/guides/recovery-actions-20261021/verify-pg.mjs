import {spawnSync} from 'node:child_process';
import {writeFileSync} from 'node:fs';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
const root=import.meta.dirname,repo=resolve(root,'../../..');
function query(sql){const r=spawnSync(join(repo,'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'),['-X','-At','-h','127.0.0.1','-p','5584','-U','wizard_admin','-d','wizard','-c',sql],{encoding:'utf8',windowsHide:true});assert.equal(r.status,0);return r.stdout.trim();}
const cluster=query('SHOW data_directory');assert.equal(cluster.replaceAll('\\','/').toLowerCase(),join(root,'postgis').replaceAll('\\','/').toLowerCase());
const role=query("SELECT rolname,rolsuper,rolcreatedb,rolcreaterole FROM pg_roles WHERE rolname='recovery_app'");
const rights=query("SELECT has_table_privilege('recovery_app','qa_publish.points','SELECT,INSERT,UPDATE,DELETE'),has_schema_privilege('recovery_app','qa_publish','CREATE')");
assert.equal(role,'recovery_app|f|f|f');assert.equal(rights,'t|f');
writeFileSync(join(root,'postgis-verified.json'),JSON.stringify({port:5584,cluster,role,rights,originalChecksum:query('SELECT md5(row_to_json(t)::text) FROM qa_publish.original t'),productionTouched:false},null,2));
console.log('Owned cluster verified: port5584; recovery_app has feature DML and no schema CREATE/superuser/database or role creation.');
