import { execFileSync } from 'node:child_process';
import { mkdirSync, writeFileSync, readFileSync } from 'node:fs';
import { randomBytes, pbkdf2Sync } from 'node:crypto';
const root='/mnt/data/build/geo-service-diagnostics-20261021';
execFileSync('tar',['-xzf',root+'/admin-test-transfer.tar.gz','-C',root]);
const password=randomBytes(24).toString('base64url'),salt=randomBytes(16);
const hash=['pbkdf2-sha256','100000',salt.toString('base64url'),pbkdf2Sync(password,salt,100000,32,'sha256').toString('base64url')].join(':');
const secret=randomBytes(48).toString('base64url'),token=readFileSync(root+'/qa-native-token','utf8');
mkdirSync(root+'/admin-state',{recursive:true});
const stamp=new Date().toISOString();writeFileSync(root+'/admin-state/users.json',JSON.stringify({users:[{id:'qa-viewer',username:'qa-viewer',displayName:'QA viewer',role:'viewer',passwordHash:hash,disabled:false,createdAt:stamp,updatedAt:stamp}]}));
const env={NODE_ENV:'production',HOSTNAME:'0.0.0.0',PORT:'3360',TMPDIR:root,NEXT_TELEMETRY_DISABLED:'1',TASTEGEO_ADMIN_USERNAME:'qa-admin',TASTEGEO_ADMIN_PASSWORD_HASH:hash,TASTEGEO_ADMIN_SESSION_SECRET:secret,TASTEGEO_TRUST_PROXY:'true',TASTEGEO_ADMIN_USERS_FILE:root+'/admin-state/users.json',TASTEGEO_ADMIN_SERVERS_FILE:root+'/admin-state/servers.json',TASTEGEO_ADMIN_CREDENTIALS_FILE:root+'/admin-state/credentials',TASTEGEO_AUDIT_FILE:root+'/admin-state/audit.jsonl',TASTEGEO_BASE_URL:'http://127.0.0.1:18081',TASTEGEO_SERVER_KIND:'tastegeo',TASTEGEO_AUTH_MODE:'bearer',TASTEGEO_BEARER_TOKEN:token,TASTEGEO_SERVICE_CONTROL:'systemd',TASTEGEO_SERVICE_NAME:'tastegeo-server.service',TASTEGEO_ADMIN_ALERTS:'off',TASTEGEO_ANNOUNCEMENTS:'0'};
writeFileSync('/run/systemd/system/tastegeo-admin.service','[Service]\nUser=tastegeo\nWorkingDirectory='+root+'/admin\nExecStart=/usr/local/bin/node24 '+root+'/admin/server.cjs\n'+Object.entries(env).map(([k,v])=>'Environment="'+k+'='+v+'"').join('\n')+'\n');
// Isolated query fixture only. No DEB/RPM is built or installed.
const status=readFileSync('/var/lib/dpkg/status','utf8').split('\n\n').filter((entry)=>!entry.trimStart().startsWith('Package: tastedev-geo\n')).join('\n\n').trimEnd();
writeFileSync('/var/lib/dpkg/status',status+'\n\nPackage: tastedev-geo\nStatus: install ok installed\nPriority: optional\nSection: science\nArchitecture: amd64\nVersion: 0.2.18\nMaintainer: QA fixture <qa@example.invalid>\nDescription: isolated installed-version query fixture\n\n');
execFileSync('chown',['-R','tastegeo:tastegeo',root+'/admin',root+'/admin-state']);
execFileSync('systemctl',['daemon-reload']);execFileSync('systemctl',['restart','tastegeo-admin.service']);
writeFileSync(root+'/browser-auth.json',JSON.stringify({username:'qa-admin',viewer:'qa-viewer',password})+'\n',{mode:0o600});
console.log('isolated Admin started; synthetic credentials remain in fixture file');
