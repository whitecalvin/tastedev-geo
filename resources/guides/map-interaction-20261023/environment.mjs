import { spawn } from 'node:child_process';
import { mkdirSync, cpSync, existsSync, readFileSync, writeFileSync, openSync } from 'node:fs';
import { resolve, join } from 'node:path';
import { randomBytes, pbkdf2Sync, createHash } from 'node:crypto';
import { createServer } from 'node:net';
const repo = resolve(import.meta.dirname, '../../..'), root = join(repo, 'resources/verification/map-interaction-20261023');
mkdirSync(root, {recursive:true});
const clean = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^(TASTEGEO_|GEOSERVER_|POSTGIS)/.test(k)));
const state = join(root, 'state-final'); mkdirSync(state, { recursive: true });
const data = join(root, 'native-data');
if (!existsSync(data)) cpSync(join(repo, 'packaging/sample-data'), data, { recursive: true, force: false });
const fixturePath = join(state, 'fixture.json');
const fixture = existsSync(fixturePath) ? JSON.parse(readFileSync(fixturePath)) : {
  username:'map-admin',password:randomBytes(20).toString('base64url'),nativeToken:randomBytes(32).toString('base64url'),sessionSecret:randomBytes(48).toString('base64url')};
const {password,nativeToken:token,sessionSecret}=fixture, salt = randomBytes(16);
writeFileSync(fixturePath,JSON.stringify(fixture));
const hash = `pbkdf2-sha256:100000:${salt.toString('base64url')}:${pbkdf2Sync(password, salt, 100000, 32, 'sha256').toString('base64url')}`;
const children = [];
function start(binary, args, env, label, cwd = repo) {
  const child = spawn(binary, args, { cwd, env, windowsHide: true,
    stdio: ['ignore', openSync(join(root, label + '.log'), 'a'), openSync(join(root, label + '-error.log'), 'a')] });
  children.push({ child, label }); return child;
}
for (const port of [18942,18943,3338]) await new Promise((yes,no) => {
  const socket = createServer(); socket.once('error',no); socket.listen(port,'127.0.0.1',()=>socket.close(yes));
});
start('C:/Windows/System32/OpenSSH/ssh.exe', ['-N','-T','-o','BatchMode=yes','-o','ExitOnForwardFailure=yes',
  '-i','C:/Users/whitecalvin/.ssh/id_ed25519','-L','127.0.0.1:18943:127.0.0.1:18943','whitecalvin@192.168.0.102'],clean,'tunnel');
const exe = join(repo,'target/release-gate/release/tastegeo-server.exe');
start(exe,[],{...clean, GEOSERVER_DATA_DIR:data, GEOSERVER_RS_STATE_PATH:join(state,'native.json'),
  GEOSERVER_RS_LISTEN_ADDRESS:'127.0.0.1:18942',GEOSERVER_RS_ADMIN_BEARER_TOKEN:token,
  GEOSERVER_RS_BEARER_TOKEN:randomBytes(32).toString('base64url'),GEOSERVER_RS_WATCH_DATA_DIR:'false'},'native');
const app=join(repo,'apps/admin'), dist=join(app,'.runtime/tree-selection-flicker-20261022');
const standalone=join(dist,'standalone');
cpSync(join(dist,'static'),join(standalone,'.runtime/tree-selection-flicker-20261022/static'),{recursive:true});
cpSync(join(app,'public'),join(standalone,'public'),{recursive:true});
cpSync(join(standalone,'server.js'),join(standalone,'server.cjs'));
start(process.execPath,[join(standalone,'server.cjs')],{...clean,__NEXT_PROCESSED_ENV:'true',NODE_ENV:'production',
  HOSTNAME:'127.0.0.1',PORT:'3338',NEXT_TELEMETRY_DISABLED:'1',TASTEGEO_TRUST_PROXY:'false',
  TASTEGEO_ADMIN_USERNAME:'map-admin',TASTEGEO_ADMIN_PASSWORD_HASH:hash,TASTEGEO_ADMIN_SESSION_SECRET:sessionSecret,
  TASTEGEO_ADMIN_CREDENTIALS_FILE:join(state,'credentials'),TASTEGEO_ADMIN_USERS_FILE:join(state,'users.json'),
  TASTEGEO_ADMIN_SERVERS_FILE:join(state,'servers.json'),TASTEGEO_AUDIT_FILE:join(state,'audit.jsonl'),
  TASTEGEO_BASE_URL:'http://127.0.0.1:18942',TASTEGEO_SERVER_NAME:'Isolated TASTEGEO',
  TASTEGEO_AUTH_MODE:'bearer',TASTEGEO_BEARER_TOKEN:token,TASTEGEO_ADMIN_ALERTS:'off',TASTEGEO_ANNOUNCEMENTS:'0'},'admin',standalone);
writeFileSync(join(root,'processes.json'),JSON.stringify({at:new Date().toISOString(),children:children.map(({child,label})=>({pid:child.pid,label})),
  nativeSha256:createHash('sha256').update(readFileSync(exe)).digest('hex'),adminBuild:readFileSync(join(dist,'BUILD_ID'),'utf8').trim()},null,2));
console.log('Owned environment started: Native 18942, GeoServer tunnel 18943, Admin 3338');
try {
  while(!existsSync(join(root,'stop'))) { for(const {child,label} of children) if(child.exitCode!==null) throw Error(label+' exited '+child.exitCode); await new Promise(r=>setTimeout(r,500)); }
} finally { for(const {child} of children.reverse()) child.kill(); }
