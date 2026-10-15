import {spawn,spawnSync} from 'node:child_process';
import {readFileSync,writeFileSync,openSync} from 'node:fs';
import {join,resolve} from 'node:path';
import assert from 'node:assert/strict';
const repo=resolve(import.meta.dirname,'../../..'),root=join(repo,'resources/verification/feature-restore-guard-20261016'),pg=join(repo,'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe');
function sql(q){const r=spawnSync(pg,['-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p','5567','-U','geo_edit_recovery','-d','geo_edit_recovery','-c',q],{encoding:'utf8',windowsHide:true});assert.equal(r.status,0,r.stderr);return r.stdout.trim();}
assert(sql('SHOW data_directory').replaceAll('\\','/').includes(root.replaceAll('\\','/')));
let active=true,code=0;
if(process.argv[2]!=='resume') {
sql("CREATE OR REPLACE FUNCTION qa_publish.crash_sleep() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.name='crash_before_commit' THEN PERFORM pg_sleep(60); END IF; RETURN NEW; END $$; CREATE TRIGGER crash_sleep BEFORE INSERT ON qa_publish.points FOR EACH ROW EXECUTE FUNCTION qa_publish.crash_sleep();");
const fd=openSync(join(root,'crash-inflight-browser-reconnect.log'),'wx');
const child=spawn(process.execPath,[join(import.meta.dirname,'browser.mjs'),'crash-before'],{cwd:repo,windowsHide:true,stdio:['ignore',fd,fd]});
const completed=new Promise(ok=>child.once('exit',code=>ok(code)));
const end=Date.now()+45000;active=false;
while(Date.now()<end){if(Number(sql("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND wait_event='PgSleep'"))>0){active=true;break;}await new Promise(ok=>setTimeout(ok,150));}
assert(active,'Actual Native SQL must be in flight before PG termination');
function restore(mode){const r=spawnSync(process.execPath,[join(import.meta.dirname,'restore.mjs'),mode],{encoding:'utf8',windowsHide:true});assert.equal(r.status,0,r.stderr);}
restore('immediate-stop');code=await completed;assert.equal(code,0,'Request should end ambiguously without success');restore('start');
} else {
 const prior=JSON.parse(readFileSync(join(root,'crash-request-ended.json')));assert.notEqual(prior.status,200);
 assert(readFileSync(join(root,'postgis.log'),'utf8').includes('redo done'));
}
sql('DROP TRIGGER crash_sleep ON qa_publish.points');
assert.equal(sql("SELECT count(*) FROM qa_publish.points WHERE name='crash_before_commit'"),'0');
const state=JSON.parse(readFileSync(join(root,'scenario-state.json')));assert.equal(sql("SELECT count(*) FROM tastegeo_edit.operations WHERE key='"+state.crash.operationKey+"'"),'0');
assert.equal(sql("SELECT count(*) FROM pg_locks WHERE locktype='advisory'"),'0');
writeFileSync(join(root,'pg-inflight-crash.json'),JSON.stringify({pass:true,actualSqlActiveBeforeStop:active,requestExit:code,rowsAfterRestart:0,receiptsAfterRestart:0,advisoryLocksAfterRestart:0,at:new Date().toISOString()},null,2));
const retry=spawnSync(process.execPath,[join(import.meta.dirname,'browser.mjs'),'crash-retry'],{encoding:'utf8',windowsHide:true});assert.equal(retry.status,0,retry.stderr);console.log(retry.stdout);
